//! Test mode: runs a list of steps against the app and saves pictures of the
//! screen, without opening any window. Used for checks and screenshots.
//!
//! nour-sketch --snapshot --data-dir DIR --size 1440x900 --scale 2 \
//!   --script "sample; tool:marker; knob:30; shot:a.png; up; save:out.png"

use std::path::{Path, PathBuf};

use tiny_skia::Pixmap;

use crate::app::{App, Hit, Key, TouchPhase, FMTS};
use crate::doc::{Paper, SheetSize};
use crate::stroke::{Stroke, Tool};
use crate::theme::Look;

fn xy(arg: &str) -> (f32, f32) {
    let mut it = arg.split(',').map(|v| v.trim().parse::<f32>().unwrap_or(0.0));
    (it.next().unwrap_or(0.0), it.next().unwrap_or(0.0))
}

pub fn run(data_dir: PathBuf, w: f32, h: f32, scale: f32, script: &str) -> Result<(), String> {
    let mut app = App::new(data_dir, w, h, scale);
    app.test = true;
    let (dw, dh) = ((w * scale).round() as u32, (h * scale).round() as u32);
    for raw in script.split(';') {
        let cmd = raw.trim();
        if cmd.is_empty() {
            continue;
        }
        let (name, arg) = cmd.split_once(':').map(|(a, b)| (a.trim(), b.trim())).unwrap_or((cmd, ""));
        if matches!(name, "down" | "rdown" | "hover") {
            app.layout_pass();
        }
        match name {
            "look" => app.click(Hit::Look(if arg == "ps" { Look::Ps } else { Look::Light })),
            "tool" => {
                let t = Tool::from_name(arg).ok_or(format!("no tool {arg}"))?;
                app.select(t.index());
            }
            "step" => app.step(arg.parse().unwrap_or(1)),
            "knob" => app.test_knob_drag(arg.parse().unwrap_or(0.0)),
            "query" => app.set_query(arg),
            "pick" => app.click(Hit::Chip(arg.parse().unwrap_or(0))),
            "ink" => {
                let v = u32::from_str_radix(arg.trim_start_matches('#'), 16).map_err(|e| e.to_string())?;
                app.set_ink(v, arg);
            }
            "export" => app.click(Hit::Export),
            "fmt" => app.click(Hit::Fmt(FMTS.iter().position(|f| *f == arg).unwrap_or(1))),
            "dpi" => app.click(Hit::Dpi(arg.parse().unwrap_or(300))),
            "paper" => {
                let i = Paper::ALL.iter().position(|p| p.name().to_lowercase().contains(&arg.to_lowercase())).unwrap_or(0);
                app.click(Hit::Paper(i));
            }
            "sheet" => app.click(Hit::Size(if arg == "a4" { SheetSize::A4 } else { SheetSize::A3 })),
            "portrait" => app.click(Hit::Portrait(arg == "yes" || arg == "true")),
            "sample" => app.add_sample(),
            "stroke" => {
                // stroke:pencil:0.1,0.2 0.3,0.4 … (fractions of the sheet)
                let (tool, pts) = arg.split_once(':').ok_or("stroke needs tool:points")?;
                let t = Tool::from_name(tool).ok_or(format!("no tool {tool}"))?;
                let (sw, sh) = app.doc.wh();
                let s = app.sets[t.index()];
                let pts: Vec<[f32; 3]> = pts.split_whitespace().map(|p| {
                    let (x, y) = xy(p);
                    [x * sw, y * sh, 0.6]
                }).collect();
                app.doc.push(Stroke { tool: t, color: app.ink, size: s.size, opacity: s.opacity as f32 / 100.0, pts, pen: false, angle: app.qalam_angle, nib_h: app.qalam_nib_h, fx: app.qalam_fx, relief: app.qalam_relief, shape: app.qalam_shape });
            }
            "down" => {
                let (x, y) = xy(arg);
                app.pointer_down(x, y);
            }
            "rdown" => {
                let (x, y) = xy(arg);
                app.pointer_down_right(x, y);
            }
            "move" => {
                let (x, y) = xy(arg);
                app.pointer_move(x, y);
            }
            "drag" => {
                // drag:x1,y1 x2,y2 — moves in small steps without letting go
                let mut it = arg.split_whitespace().map(xy);
                let a = it.next().unwrap_or((0.0, 0.0));
                let b = it.next().unwrap_or(a);
                for i in 1..=24 {
                    let t = i as f32 / 24.0;
                    app.pointer_move(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                }
            }
            "up" => app.pointer_up(),
            "hover" => {
                let (x, y) = xy(arg);
                app.test_hover(x, y);
            }
            "key" => {
                let k = match arg {
                    "left" => Key::Left,
                    "right" => Key::Right,
                    "up" => Key::Up,
                    "down" => Key::Down,
                    "backspace" => Key::Backspace,
                    "delete" => Key::Delete,
                    "escape" => Key::Escape,
                    "enter" => Key::Enter,
                    other => Key::Char(other.chars().next().unwrap_or(' ')),
                };
                app.key(k, true);
            }
            "cmdkey" => {
                app.cmd = true;
                app.key(Key::Char(arg.chars().next().unwrap_or(' ')), true);
                app.cmd = false;
            }
            "text" => app.text(arg),
            "bench" => {
                // bench:N — draw a stroke N steps long, rendering a full frame after each step
                let n: usize = arg.parse().unwrap_or(60);
                let mut pm = Pixmap::new(dw, dh).ok_or("bad size")?;
                app.render(&mut pm.as_mut());
                let (x0, y0) = (app.ox + 200.0, app.oy + 200.0);
                app.pointer_down(x0, y0);
                let t0 = std::time::Instant::now();
                for i in 0..n {
                    app.pointer_move(x0 + i as f32 * 4.0, y0 + (i as f32 * 0.3).sin() * 30.0);
                    app.render(&mut pm.as_mut());
                }
                let ms = t0.elapsed().as_secs_f32() * 1000.0 / n as f32;
                app.pointer_up();
                println!("bench {}x{} px: {:.1} ms per frame ({:.0} frames/s)", dw, dh, ms, 1000.0 / ms);
            }
            "benchlive" => {
                // benchlive:N — keep extending the stroke already being drawn (down/move
                // steps before this), rendering a full frame after each step
                let n: usize = arg.parse().unwrap_or(30);
                let mut pm = Pixmap::new(dw, dh).ok_or("bad size")?;
                app.render(&mut pm.as_mut());
                let (x0, y0) = app.ptr_pos();
                let t0 = std::time::Instant::now();
                for i in 1..=n {
                    app.pointer_move(x0 - i as f32 * 3.0, y0 + (i as f32 * 0.2).sin() * 6.0);
                    app.render(&mut pm.as_mut());
                }
                let ms = t0.elapsed().as_secs_f32() * 1000.0 / n as f32;
                println!("benchlive {}x{} px: {:.1} ms per frame ({:.0} frames/s)", dw, dh, ms, 1000.0 / ms);
            }
            "pinch" => app.pinch(arg.parse().unwrap_or(0.0)),
            "ctrlwheel" => {
                app.zoom_key = true;
                app.wheel(0.0, arg.parse().unwrap_or(0.0), true);
                app.zoom_key = false;
            }
            "wheel" => {
                let (dx, dy) = xy(arg);
                app.wheel(dx, dy, true);
            }
            "size" => app.adjust(0, arg.parse().unwrap_or(1)),
            "opacity" => app.adjust(1, arg.parse().unwrap_or(1)),
            "undo" => app.undo(),
            "redo" => app.redo(),
            "fit" => app.fit(),
            "zoom" => {
                let f: f32 = arg.parse().unwrap_or(1.0);
                let (x, y) = (app.ox + 200.0, app.oy + 200.0);
                app.zoom_at(x, y, f);
            }
            "status" => app.status = arg.to_string(),
            "paste" => {
                // paste:PATH or paste:PATH@X,Y (as if dropped there)
                let (path, at) = match arg.split_once('@') {
                    Some((p, xy_)) => (p, Some(xy(xy_))),
                    None => (arg, None),
                };
                app.paste_file(Path::new(path), at)?;
            }
            "done" => app.click(Hit::PicDone),
            "pen" => {
                // pen:down:X,Y,P  pen:move:X,Y,P  pen:up — a pen with pressure P (0..1)
                let (what, rest) = arg.split_once(':').unwrap_or((arg, ""));
                let v: Vec<f32> = rest.split(',').map(|n| n.trim().parse().unwrap_or(0.0)).collect();
                let (x, y, pr) = (v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0), v.get(2).copied().unwrap_or(0.5));
                app.layout_pass();
                match what {
                    "down" => app.pen_down(x, y, Some(pr), false),
                    "erase" => app.pen_down(x, y, Some(pr), true),
                    "move" => app.pen_move(x, y, Some(pr)),
                    _ => app.pen_up(),
                }
            }
            "newpaper" => app.new_paper(),
            "page" => app.go_page(arg.parse::<usize>().unwrap_or(1).saturating_sub(1)),
            "savenow" => {
                app.save_now();
                println!("{}", app.status);
            }
            "arm" => app.arm(match arg {
                "size" => 0,
                "opacity" => 1,
                "picture" => 2,
                "effect" => 4,
                "preset" => 8,
                "rotate" => 9,
                "end" => 10,
                "lines" => 11,
                "bump" => 5,
                "light" => 6,
                "shadow" => 7,
                _ => 3,
            }),
            "touch" => {
                // touch:ID:start|move|end:X,Y — a finger on a touchscreen
                let mut it = arg.splitn(3, ':');
                let id: u64 = it.next().unwrap_or("0").parse().unwrap_or(0);
                let ph = match it.next().unwrap_or("") {
                    "start" => TouchPhase::Start,
                    "move" => TouchPhase::Move,
                    "end" => TouchPhase::End,
                    _ => TouchPhase::Cancel,
                };
                let (x, y) = xy(it.next().unwrap_or("0,0"));
                app.layout_pass();
                app.touch(id, ph, x, y);
            }
            "zoomknob" => {
                app.zoom_style = match arg {
                    "twin" => 1,
                    "small" => 2,
                    _ => 0,
                };
                app.fit();
            }
            "zoomturn" => {
                // turn the zoom knob by DEG through real pointer events and let go
                app.layout_pass();
                if let Some(((cx, cy), r, _)) = app.zoom_geom() {
                    let deg: f32 = arg.parse().unwrap_or(0.0);
                    let a0 = 0.0f32;
                    let rr = r * 0.7;
                    let pt = |a: f32| (cx + rr * a.to_radians().sin(), cy - rr * a.to_radians().cos());
                    let (x, y) = pt(a0);
                    app.pointer_down(x, y);
                    let n = (deg.abs() / 4.0).ceil().max(1.0) as i32;
                    for i in 1..=n {
                        let (x, y) = pt(a0 + deg * i as f32 / n as f32);
                        app.pointer_move(x, y);
                    }
                }
            }
            "close" => {
                let now = app.begin_close();
                println!("close: {}", if now { "closes straight away" } else { "asks to save" });
            }
            "folder" => app.set_save_dir(PathBuf::from(arg)),
            "rtap" => {
                // a two-finger tap (right click) at X,Y
                app.layout_pass();
                let (x, y) = xy(arg);
                app.pointer_down_right(x, y);
            }
            "save" => {
                app.export_to(Path::new(arg))?;
                println!("{}", app.status);
            }
            "pointer" => app.test_pointer = true,
            "nibw" => app.sets[Tool::Qalam.index()].size = arg.parse().unwrap_or(18.0),
            "nibh" => app.qalam_nib_h = arg.parse().unwrap_or(2.5),
            "angle" => app.qalam_angle = arg.parse().unwrap_or(80.0),
            "bump" => app.qalam_relief.bump = arg.parse().unwrap_or(0.0),
            "light" => app.qalam_relief.light = arg.parse().unwrap_or(0.0),
            "shadow" => app.qalam_relief.shadow = arg.parse().unwrap_or(0.0),
            "lightfrom" => app.qalam_relief.light_from = arg.parse().unwrap_or(135.0),
            "twist" => app.qalam_shape.twist = arg.parse().unwrap_or(0.0),
            "taperin" => app.qalam_shape.taper_in = arg.parse().unwrap_or(0.0),
            "taperout" => app.qalam_shape.taper_out = arg.parse().unwrap_or(0.0),
            "splatter" => app.qalam_shape.splatter = arg.parse().unwrap_or(0.0),
            "preset" => {
                let i = arg.parse::<usize>().ok().or_else(|| crate::inkfx::PRESETS.iter().position(|p| p.name.eq_ignore_ascii_case(arg))).ok_or(format!("no preset {arg}"))?;
                app.apply_preset(i);
            }
            "rows" => app.rows = arg.parse().unwrap_or(0.0),
            "smoothslide" => {
                // smoothslide:DX — press the Smooth button and slide DX points (0 = a plain press)
                app.layout_pass();
                let dx: f32 = arg.parse().unwrap_or(0.0);
                let (x, y) = app.hit_centre(Hit::SmoothQalam).ok_or("no Smooth button")?;
                app.pointer_down(x, y);
                for i in 1..=12 {
                    app.pointer_move(x + dx * i as f32 / 12.0, y);
                }
                app.pointer_up();
            }
            "pin" => app.pinned = matches!(arg, "on" | "yes" | "true" | "1"),
            "wait" => std::thread::sleep(std::time::Duration::from_millis(arg.parse().unwrap_or(100))),
            "linewheel" => {
                // linewheel:N:MS — N mouse-wheel notches, MS apart (positive = zoom in)
                let mut it = arg.split(':');
                let n: i32 = it.next().and_then(|v| v.parse().ok()).unwrap_or(1);
                let ms: u64 = it.next().and_then(|v| v.parse().ok()).unwrap_or(100);
                for i in 0..n.abs() {
                    if i > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(ms));
                    }
                    app.wheel(0.0, n.signum() as f32, false);
                }
            }
            "fx" => app.qalam_fx = crate::inkfx::InkFx::from_key(arg).ok_or(format!("no effect {arg}"))?,
            "smooth" => app.click(Hit::SmoothQalam),
            "shot" => {
                app.finish_anims();
                let mut pm = Pixmap::new(dw, dh).ok_or("bad size")?;
                app.render(&mut pm.as_mut());
                pm.save_png(arg).map_err(|e| e.to_string())?;
                println!("shot {arg}");
            }
            "print" => println!(
                "fx={} bump={:.2} light={:.2} shadow={:.2} nibh={} angle={} papers={} paper={} knob={:?} tool={} ink=#{:06X} size={} opacity={} strokes={} pictures={} placing={} unsaved={} quit={} next={} zoom={:.2} origin={:.0},{:.0} query='{}'",
                app.qalam_fx.key(),
                app.qalam_relief.bump,
                app.qalam_relief.light,
                app.qalam_relief.shadow,
                app.qalam_nib_h,
                app.qalam_angle,
                app.doc.page_count(),
                app.doc.cur + 1,
                app.knob_mode,
                app.tool().name(),
                app.ink,
                app.sets[app.tool_idx].size,
                app.sets[app.tool_idx].opacity,
                app.doc.strokes.len(),
                app.doc.pictures.len(),
                app.placing.is_some(),
                app.unsaved,
                app.quit_now,
                app.next_name(),
                app.zoom,
                app.ox,
                app.oy,
                app.query
            ),
            other => return Err(format!("unknown step '{other}'")),
        }
    }
    app.flush_save();
    Ok(())
}

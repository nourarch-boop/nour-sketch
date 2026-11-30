//! The two looks of the Nour Standard: soft grey (default) and Photoshop Style.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Look {
    #[default]
    Light,
    Ps,
}

/// Interface colours as 0xRRGGBB. Colour is kept for status and ink; the rest is grey.
#[derive(Clone, Copy)]
pub struct Pal {
    pub work: u32,
    pub bar: u32,
    pub panel: u32,
    pub inset: u32,
    pub text: u32,
    pub muted: u32,
    pub border: u32,
    pub sel: u32,
    pub sel_fg: u32,
    pub sat: u32,
    pub icon: u32,
    pub card_a: u32,
    pub card_b: u32,
    pub shadow: f32,
}

impl Pal {
    pub fn of(look: Look) -> Pal {
        match look {
            Look::Light => Pal {
                work: 0xe4e6e8,
                bar: 0xffffff,
                panel: 0xffffff,
                inset: 0xe8ebee,
                text: 0x2a2f35,
                muted: 0x6b727a,
                border: 0xd3d8dd,
                sel: 0x8f959b,
                sel_fg: 0xffffff,
                sat: 0xffffff,
                icon: 0x3a4047,
                card_a: 0x999fa5,
                card_b: 0x8f959b,
                shadow: 0.10,
            },
            Look::Ps => Pal {
                work: 0x262626,
                bar: 0x323232,
                panel: 0x323232,
                inset: 0x3d3d3d,
                text: 0xe1e1e1,
                muted: 0xa0a0a0,
                border: 0x474747,
                sel: 0x378ef0,
                sel_fg: 0xffffff,
                sat: 0x3a3a3a,
                icon: 0xd6d6d6,
                card_a: 0x4a9af2,
                card_b: 0x378ef0,
                shadow: 0.40,
            },
        }
    }
}

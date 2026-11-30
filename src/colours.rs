//! Colour by words, ported from Color Studio in Nour Studio V6.0:
//! materials, nature, seasons, main colour ramps, web colour names and #codes.

pub const MAIN: &[(&str, u32)] = &[
    ("Red", 0xe5252a), ("Orange", 0xf26a1b), ("Amber", 0xf7a416), ("Yellow", 0xfbd616), ("Lime", 0x9ccc2e),
    ("Green", 0x2fa84f), ("Teal", 0x0fa58c), ("Cyan", 0x12a9d6), ("Blue", 0x2470e8), ("Indigo", 0x4f52d8),
    ("Purple", 0x8f3fd0), ("Pink", 0xe0409a), ("Brown", 0x8a5a36), ("Black", 0x000000), ("Grey", 0x8c8c8c),
    ("White", 0xffffff),
];

const THEMES: &[(&str, &str)] = &[
    ("sky", "Sky blue:#87ceeb Clear noon:#4aa3e8 Pale horizon:#cfe8f7 Deep sky:#1f6fc4 Dusk blue:#3b4f7d Cloud grey:#c9d1d9 Overcast:#9aa7b4 Night sky:#1b2a4a"),
    ("cloud", "Cloud white:#f4f6f8 Soft cloud:#e3e8ee Cloud grey:#c9d1d9 Rain cloud:#8e99a6 Storm:#5b6672 Thunder:#3a424d"),
    ("sea", "Sea blue:#1f7a9c Shallow water:#6fc7d8 Lagoon:#2bb3b1 Deep ocean:#0b3c5d Sea foam:#c7ece4 Wave crest:#e8f6f8 Navy depth:#12263f Teal current:#17807e"),
    ("water", "Water:#5cb6d6 Clear pool:#9fe0ea Stream:#3f93b8 Deep water:#14506e Mist:#d9eef2 Reflection:#7fa9c4 Still pond:#3c6e71"),
    ("sand", "Sand:#e2c9a0 Dune:#d4b483 Wet sand:#b89868 Desert rose:#d8a48f Sandstone:#c9a27a Pale beach:#f1e4c8 Clay dust:#b4825a Dry earth:#8f6a48"),
    ("forest", "Forest green:#1f5c3a Pine:#284e3f Moss:#6b8e4e Fern:#4f9d69 Leaf:#7fb069 Canopy shade:#173b2a Bark:#5a4636 Lichen:#b7c9a3"),
    ("grass", "Grass:#5bb85f Lawn:#7ccf6b Meadow:#9bd27a Dry grass:#c2b96a Deep turf:#2f7d3b Clover:#3f9a52 Spring shoot:#b5e48c"),
    ("sunset", "Sunset orange:#f2793b Golden hour:#f7b24a Coral sky:#f08a7b Rose dusk:#d9627a Violet horizon:#7d5ba6 Ember:#c8452f Peach glow:#fbd0a5 Twilight blue:#34467d"),
    ("fire", "Flame:#f2581f Ember:#c8452f Blaze yellow:#fbb81f Hot core:#fff0b3 Lava:#a8261b Char:#3a2a25 Smoke:#7a7572"),
    ("earth", "Soil:#5c4033 Clay:#b0704a Terracotta:#c8643c Ochre:#c98a2b Umber:#6b4a2f Sienna:#9c5a34 Loam:#3f2e25 Dust:#c9b299"),
    ("stone", "Stone grey:#8c8c84 Limestone:#d6d0bf Granite:#6e6f70 Slate:#4d5a63 Basalt:#3a3d40 Pebble:#b7b2a6 Travertine:#e3d9c3 Flint:#55595c"),
    ("concrete", "Concrete:#b9b7b0 Fresh concrete:#d2d1cd Wet concrete:#7d7f7e Polished concrete:#9e9a94 Board formed:#a8a39a Cement:#8f8f8a Charcoal concrete:#4b4d4e Sealed slab:#c8c6bf"),
    ("wood", "Oak:#c19a6b Walnut:#5c4033 Maple:#e0c097 Teak:#9b6a3c Cherry:#8e4a35 Ash:#d9cbb0 Ebony:#2c2420 Pine board:#e3c58f"),
    ("brick", "Brick red:#a8432e Old brick:#8a4a3a Terracotta:#c8643c Buff brick:#d2b48c Clinker:#5e3a30 Mortar:#c9c2b4 Engineering blue:#4a5568"),
    ("steel", "Steel:#7b8794 Brushed steel:#aab2bb Gunmetal:#4a545e Stainless:#cfd4d9 Blued steel:#3e5368 Weathering steel:#8a4b2d Iron:#434b53 Zinc:#b8bfc4"),
    ("glass", "Glass tint:#cfe7e6 Float glass:#a9d3cf Blue glazing:#8fbcd4 Smoked glass:#5f6b70 Reflective sky:#9cc3e0 Frosted:#e6f0f0 Bronze glass:#8a715a"),
    ("gold", "Gold:#d4af37 Pale gold:#e6c97a Antique gold:#b08d2c Champagne:#f0dfb4 Brass:#b59a48 Honey:#e0a526 Deep gold:#8f6f12"),
    ("silver", "Silver:#c0c0c0 Bright silver:#e2e4e6 Pewter:#8e9499 Platinum:#dcdfe2 Tarnish:#7a7d7f Chrome:#b4bcc4"),
    ("copper", "Copper:#b87333 Polished copper:#d98a4e Bronze:#8c6239 Patina:#4f9f8f Verdigris:#7bc0ac Rose copper:#c98f7a Dark bronze:#4f3a26"),
    ("marble", "Carrara:#f1f1ee Veining:#b9bcbd Calacatta gold:#e8dcc0 Nero marquina:#1f2022 Emperador:#6b4a35 Verde:#3f6b57 Rosso:#8a3b34"),
    ("asphalt", "Asphalt:#3b3d40 Road grey:#55585b Tarmac:#2b2d2f Line white:#f2f2ee Line yellow:#f2c230 Kerb:#a3a39d"),
    ("paper", "Paper white:#fbfaf5 Ivory:#f6f0df Cream:#f1e6c8 Kraft:#c9a777 Newsprint:#dcd8cc Tracing:#eef1ee Blueprint:#274b8f"),
    ("night", "Midnight:#12182b Night blue:#1b2a4a Indigo night:#2b2f6b Moonlight:#c9d2e3 Starlight:#f1efe3 Deep violet:#2c1f47 City glow:#d99a4e Black sky:#0a0c14"),
    ("snow", "Snow:#fafcff Ice:#e3f1f8 Glacier:#bfdff0 Frost:#d7e6ee Blue shadow:#9fb8cf Winter grey:#b9c2cb Polar night:#27405e"),
    ("rose", "Rose:#e0527a Blush:#f4c4cf Dusty rose:#c98a94 Rosewood:#7a3145 Petal:#f9dfe5 Wild rose:#d1416b Leaf green:#5f8f5a"),
    ("lavender", "Lavender:#b497d6 Pale lilac:#e2d6f2 Violet field:#7d5ba6 Plum:#5b3a73 Lilac grey:#b7aec4 Sage stem:#8fa07e"),
    ("mint", "Mint:#98d9b6 Fresh mint:#5fc59b Pale mint:#d8f2e4 Spearmint:#3fa77c Mint cream:#f0faf4 Deep mint:#1f7a5c"),
    ("coffee", "Espresso:#3b2a22 Coffee:#6f4e37 Mocha:#8b6347 Latte:#c8a27c Cream:#f1e3cc Caramel:#b9772f Cocoa:#4e342e"),
    ("wine", "Wine:#722f37 Burgundy:#5a1a2b Merlot:#7f2a3c Rose wine:#e8a5ae Grape:#5b2c6f Cork:#b88e5e"),
    ("autumn", "Maple red:#b23a2a Pumpkin:#e07a2f Amber leaf:#e0a526 Russet:#8a4b2d Olive drab:#7a7a3a Chestnut:#5c3a26 Wheat:#e6cf9a Fog:#c7c5bd"),
    ("spring", "Fresh leaf:#8fd16a Blossom:#f6b8cc Tulip:#e9516b Daffodil:#f7d84a Spring sky:#9fd3ee Lilac:#c5a8e0 New grass:#5bb85f Cream:#fbf3da"),
    ("summer", "Sun yellow:#ffd23f Pool blue:#35c1e0 Watermelon:#f25a6b Lime:#a4d43a Sand:#ecd3a2 Coral:#ff7f5e Ocean:#1787b5 White linen:#fbf8f0"),
    ("winter", "Ice blue:#cfe6f2 Pine:#284e3f Berry:#9c2542 Charcoal:#3a3f45 Snow:#fafcff Steel sky:#8fa3b8 Wool:#d8cfc0 Midnight:#16233b"),
    ("pastel", "Pastel pink:#f8c8d8 Pastel peach:#fbd5b5 Pastel yellow:#fbf0b4 Pastel green:#c8ecc6 Pastel mint:#bfeee0 Pastel blue:#c3defa Pastel lilac:#dccdf5 Pastel grey:#e3e5ea"),
    ("neon", "Neon pink:#ff2e93 Neon orange:#ff6b1a Neon yellow:#f5ff3b Neon green:#39ff14 Neon cyan:#18f0ff Neon blue:#2f6bff Neon violet:#b026ff Black light:#14062b"),
    ("royal", "Royal blue:#2a4fb5 Royal purple:#5b2d8e Crimson:#b0122b Gold:#d4af37 Ermine:#f5f1e6 Emerald:#1f7a4f Navy:#14214a"),
    ("vintage", "Faded teal:#6f9a96 Mustard:#c9a227 Brick:#a8503c Cream:#f0e4c8 Olive:#7c7a45 Dusty pink:#cf9a98 Denim:#4e6a8a Sepia:#7a5a3c"),
];

const ALIASES: &[(&str, &str)] = &[
    ("ocean", "sea"), ("marine", "sea"), ("beach", "sand"), ("desert", "sand"), ("dune", "sand"), ("leaf", "forest"),
    ("tree", "forest"), ("trees", "forest"), ("jungle", "forest"), ("nature", "forest"), ("lawn", "grass"), ("garden", "grass"),
    ("sunrise", "sunset"), ("dawn", "sunset"), ("dusk", "sunset"), ("flame", "fire"), ("soil", "earth"), ("clay", "earth"),
    ("terracotta", "brick"), ("rock", "stone"), ("granite", "stone"), ("cement", "concrete"), ("timber", "wood"), ("oak", "wood"),
    ("walnut", "wood"), ("metal", "steel"), ("iron", "steel"), ("aluminium", "steel"), ("aluminum", "steel"), ("glazing", "glass"),
    ("window", "glass"), ("bronze", "copper"), ("brass", "gold"), ("road", "asphalt"), ("tarmac", "asphalt"), ("midnight", "night"),
    ("ice", "snow"), ("flower", "rose"), ("lilac", "lavender"), ("chocolate", "coffee"), ("fall", "autumn"), ("retro", "vintage"),
    ("clouds", "cloud"), ("rain", "cloud"), ("storm", "cloud"), ("pool", "water"), ("lake", "water"), ("river", "water"),
];

const CSS: &[(&str, u32)] = &[
    ("aliceblue", 0xf0f8ff), ("antiquewhite", 0xfaebd7), ("aqua", 0x00ffff), ("aquamarine", 0x7fffd4), ("azure", 0xf0ffff),
    ("beige", 0xf5f5dc), ("bisque", 0xffe4c4), ("black", 0x000000), ("blanchedalmond", 0xffebcd), ("blue", 0x0000ff),
    ("blueviolet", 0x8a2be2), ("brown", 0xa52a2a), ("burlywood", 0xdeb887), ("cadetblue", 0x5f9ea0), ("chartreuse", 0x7fff00),
    ("chocolate", 0xd2691e), ("coral", 0xff7f50), ("cornflowerblue", 0x6495ed), ("cornsilk", 0xfff8dc), ("crimson", 0xdc143c),
    ("cyan", 0x00ffff), ("darkblue", 0x00008b), ("darkcyan", 0x008b8b), ("darkgoldenrod", 0xb8860b), ("darkgray", 0xa9a9a9),
    ("darkgreen", 0x006400), ("darkkhaki", 0xbdb76b), ("darkmagenta", 0x8b008b), ("darkolivegreen", 0x556b2f), ("darkorange", 0xff8c00),
    ("darkorchid", 0x9932cc), ("darkred", 0x8b0000), ("darksalmon", 0xe9967a), ("darkseagreen", 0x8fbc8f), ("darkslateblue", 0x483d8b),
    ("darkslategray", 0x2f4f4f), ("darkturquoise", 0x00ced1), ("darkviolet", 0x9400d3), ("deeppink", 0xff1493), ("deepskyblue", 0x00bfff),
    ("dimgray", 0x696969), ("dodgerblue", 0x1e90ff), ("firebrick", 0xb22222), ("floralwhite", 0xfffaf0), ("forestgreen", 0x228b22),
    ("fuchsia", 0xff00ff), ("gainsboro", 0xdcdcdc), ("ghostwhite", 0xf8f8ff), ("gold", 0xffd700), ("goldenrod", 0xdaa520),
    ("gray", 0x808080), ("green", 0x008000), ("greenyellow", 0xadff2f), ("honeydew", 0xf0fff0), ("hotpink", 0xff69b4),
    ("indianred", 0xcd5c5c), ("indigo", 0x4b0082), ("ivory", 0xfffff0), ("khaki", 0xf0e68c), ("lavender", 0xe6e6fa),
    ("lavenderblush", 0xfff0f5), ("lawngreen", 0x7cfc00), ("lemonchiffon", 0xfffacd), ("lightblue", 0xadd8e6), ("lightcoral", 0xf08080),
    ("lightcyan", 0xe0ffff), ("lightgoldenrodyellow", 0xfafad2), ("lightgray", 0xd3d3d3), ("lightgreen", 0x90ee90), ("lightpink", 0xffb6c1),
    ("lightsalmon", 0xffa07a), ("lightseagreen", 0x20b2aa), ("lightskyblue", 0x87cefa), ("lightslategray", 0x778899), ("lightsteelblue", 0xb0c4de),
    ("lightyellow", 0xffffe0), ("lime", 0x00ff00), ("limegreen", 0x32cd32), ("linen", 0xfaf0e6), ("magenta", 0xff00ff),
    ("maroon", 0x800000), ("mediumaquamarine", 0x66cdaa), ("mediumblue", 0x0000cd), ("mediumorchid", 0xba55d3), ("mediumpurple", 0x9370db),
    ("mediumseagreen", 0x3cb371), ("mediumslateblue", 0x7b68ee), ("mediumspringgreen", 0x00fa9a), ("mediumturquoise", 0x48d1cc), ("mediumvioletred", 0xc71585),
    ("midnightblue", 0x191970), ("mintcream", 0xf5fffa), ("mistyrose", 0xffe4e1), ("moccasin", 0xffe4b5), ("navajowhite", 0xffdead),
    ("navy", 0x000080), ("oldlace", 0xfdf5e6), ("olive", 0x808000), ("olivedrab", 0x6b8e23), ("orange", 0xffa500),
    ("orangered", 0xff4500), ("orchid", 0xda70d6), ("palegoldenrod", 0xeee8aa), ("palegreen", 0x98fb98), ("paleturquoise", 0xafeeee),
    ("palevioletred", 0xdb7093), ("papayawhip", 0xffefd5), ("peachpuff", 0xffdab9), ("peru", 0xcd853f), ("pink", 0xffc0cb),
    ("plum", 0xdda0dd), ("powderblue", 0xb0e0e6), ("purple", 0x800080), ("rebeccapurple", 0x663399), ("red", 0xff0000),
    ("rosybrown", 0xbc8f8f), ("royalblue", 0x4169e1), ("saddlebrown", 0x8b4513), ("salmon", 0xfa8072), ("sandybrown", 0xf4a460),
    ("seagreen", 0x2e8b57), ("seashell", 0xfff5ee), ("sienna", 0xa0522d), ("silver", 0xc0c0c0), ("skyblue", 0x87ceeb),
    ("slateblue", 0x6a5acd), ("slategray", 0x708090), ("snow", 0xfffafa), ("springgreen", 0x00ff7f), ("steelblue", 0x4682b4),
    ("tan", 0xd2b48c), ("teal", 0x008080), ("thistle", 0xd8bfd8), ("tomato", 0xff6347), ("turquoise", 0x40e0d0),
    ("violet", 0xee82ee), ("wheat", 0xf5deb3), ("white", 0xffffff), ("whitesmoke", 0xf5f5f5), ("yellow", 0xffff00),
    ("yellowgreen", 0x9acd32),
];

const CSS_PARTS: &[&str] = &[
    "lightgoldenrod", "cornflower", "chartreuse", "aquamarine", "chocolate", "gainsboro", "goldenrod", "turquoise", "lavender",
    "moccasin", "cornsilk", "blanched", "chiffon", "fuchsia", "magenta", "midnight", "rebecca", "antique", "crimson", "thistle",
    "dodger", "floral", "indian", "maroon", "medium", "navajo", "orchid", "papaya", "powder", "saddle", "salmon", "sienna",
    "silver", "spring", "almond", "bisque", "violet", "yellow", "orange", "purple", "tomato", "golden", "burly", "cadet",
    "coral", "green", "ghost", "honey", "ivory", "khaki", "light", "linen", "misty", "olive", "slate", "sandy", "steel",
    "smoke", "white", "wheat", "black", "brown", "beige", "azure", "alice", "blush", "brick", "cream", "lemon", "indigo",
    "plum", "pink", "peru", "puff", "rosy", "rose", "royal", "sea", "sky", "snow", "teal", "dark", "deep", "drab", "fire",
    "gray", "blue", "aqua", "cyan", "lime", "mint", "navy", "pale", "peach", "lawn", "lace", "shell", "forest", "hot",
    "dim", "dew", "old", "whip", "red", "tan", "gold", "wood", "rod",
];

fn parse_theme(data: &str) -> Vec<(String, u32)> {
    let mut out = vec![];
    let mut words: Vec<&str> = vec![];
    for tok in data.split_whitespace() {
        if let Some((w, hex)) = tok.split_once(":#") {
            words.push(w);
            if let Ok(v) = u32::from_str_radix(hex, 16) {
                out.push((words.join(" "), v));
            }
            words.clear();
        } else {
            words.push(tok);
        }
    }
    out
}

fn css_title(raw: &str) -> String {
    let mut parts: Vec<&str> = vec![];
    let mut s = raw;
    while !s.is_empty() {
        match CSS_PARTS.iter().filter(|p| s.starts_with(*p)).max_by_key(|p| p.len()) {
            Some(p) => {
                parts.push(p);
                s = &s[p.len()..];
            }
            None => {
                parts.push(s);
                break;
            }
        }
    }
    let t = parts.join(" ");
    let mut c = t.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => t,
    }
}

pub fn to_hsl(rgb: u32) -> (f32, f32, f32) {
    let r = ((rgb >> 16) & 255) as f32 / 255.0;
    let g = ((rgb >> 8) & 255) as f32 / 255.0;
    let b = (rgb & 255) as f32 / 255.0;
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let l = (mx + mn) / 2.0;
    if (mx - mn).abs() < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = mx - mn;
    let s = if l > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) };
    let h = if mx == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

pub fn from_hsl(h: f32, s: f32, l: f32) -> u32 {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    let f = |n: f32| {
        let k = (n + h / 30.0) % 12.0;
        let a = s * l.min(1.0 - l);
        let c = l - a * (k - 3.0).min(9.0 - k).min(1.0).max(-1.0);
        (c * 255.0).round().clamp(0.0, 255.0) as u32
    };
    (f(0.0) << 16) | (f(8.0) << 8) | f(4.0)
}

fn ramp(rgb: u32) -> Vec<u32> {
    let (h, s, _) = to_hsl(rgb);
    [0.93, 0.85, 0.76, 0.66, 0.55, 0.45, 0.35, 0.24].iter().map(|l| from_hsl(h, s, *l)).collect()
}

fn variants(rgb: u32) -> Vec<(String, u32)> {
    let (h, s, l) = to_hsl(rgb);
    [
        ("Lighter", h, s, l + 0.13),
        ("Darker", h, s, l - 0.15),
        ("Muted", h, s * 0.45, l),
        ("Pale", h, s * 0.8, l + 0.25),
        ("Deep", h, s, l - 0.28),
        ("Neighbour", h - 16.0, s, l),
        ("Neighbour", h + 16.0, s, l),
        ("Vivid", h, s * 1.7, l),
    ]
    .iter()
    .map(|(n, a, b, c)| (n.to_string(), from_hsl(*a, *b, *c)))
    .collect()
}

pub fn parse_hex(t: &str) -> Option<u32> {
    let has_hash = t.starts_with('#');
    let body = t.trim_start_matches('#');
    if body.len() == 6 && body.chars().all(|c| c.is_ascii_hexdigit()) && (has_hash || body.chars().any(|c| c.is_ascii_digit())) {
        return u32::from_str_radix(body, 16).ok();
    }
    if has_hash && body.len() == 3 && body.chars().all(|c| c.is_ascii_hexdigit()) {
        let full: String = body.chars().flat_map(|c| [c, c]).collect();
        return u32::from_str_radix(&full, 16).ok();
    }
    None
}

/// Colours for a typed word or code, best matches first, no repeats.
pub fn suggestions(q: &str) -> Vec<(String, u32)> {
    let text = q.trim();
    if text.is_empty() {
        return vec![];
    }
    let mut found: Vec<(String, u32)> = vec![];
    if let Some(h) = parse_hex(text) {
        found.push((format!("#{:06X}", h), h));
        found.extend(variants(h));
        return dedup(found);
    }
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if words.is_empty() {
        return vec![];
    }
    let joined: String = words.concat();
    let mut keys: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    if !keys.contains(&joined) {
        keys.push(joined.clone());
    }
    for w in &keys {
        let key: &str = ALIASES.iter().find(|(a, _)| a == w).map(|(_, b)| *b).unwrap_or(w.as_str());
        if let Some((_, data)) = THEMES.iter().find(|(n, _)| *n == key) {
            found.extend(parse_theme(data));
        } else if w.len() >= 3 {
            for (name, data) in THEMES {
                if name.starts_with(w.as_str()) {
                    found.extend(parse_theme(data));
                }
            }
        }
    }
    for (name, hex) in MAIN {
        let n = name.to_lowercase();
        if words.contains(&n.as_str()) || (n == "grey" && words.contains(&"gray")) {
            let mut r = ramp(*hex);
            if words.iter().any(|w| ["light", "pale", "soft"].contains(w)) {
                r.truncate(4);
            } else if words.iter().any(|w| ["dark", "deep"].contains(w)) {
                r = r[4..].to_vec();
            }
            found.extend(r.into_iter().map(|h| (name.to_string(), h)));
        }
    }
    if joined.len() >= 3 {
        for (n, h) in CSS {
            if n.contains(joined.as_str()) {
                found.push((css_title(n), *h));
            }
        }
    }
    dedup(found)
}

fn dedup(v: Vec<(String, u32)>) -> Vec<(String, u32)> {
    let mut seen = std::collections::HashSet::new();
    v.into_iter().filter(|(_, h)| seen.insert(*h)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_find_colours() {
        assert_eq!(suggestions("concrete").len(), 8);
        assert!(suggestions("cement").iter().any(|(n, _)| n == "Polished concrete"));
        assert_eq!(suggestions("#2470E8")[0].1, 0x2470e8);
        assert!(suggestions("facade").is_empty());
        assert!(suggestions("dark blue").len() >= 4);
        assert_eq!(css_title("lightskyblue"), "Light sky blue");
    }
}

//! Built-in palette presets and utilities.

use crate::types::{Palette, PaletteColor};

/// Create a palette from a preset name
pub fn from_preset(name: &str) -> Option<Palette> {
    match name {
        "pico8" => Some(pico8()),
        "gameboy" => Some(gameboy()),
        "nes" => Some(nes()),
        "snes" => Some(snes()),
        "endesga32" => Some(endesga32()),
        _ => None,
    }
}

/// List available preset names
pub fn preset_names() -> Vec<&'static str> {
    vec!["pico8", "gameboy", "nes", "snes", "endesga32"]
}

fn make_palette(name: &str, colors: &[(&str, [u8; 4])]) -> Palette {
    Palette {
        name: name.to_string(),
        colors: colors
            .iter()
            .enumerate()
            .map(|(i, (cname, rgba))| PaletteColor {
                index: i as u8,
                name: cname.to_string(),
                rgba: *rgba,
            })
            .collect(),
        enforce: true,
    }
}

/// PICO-8 16-color palette
pub fn pico8() -> Palette {
    make_palette(
        "pico8",
        &[
            ("black", [0, 0, 0, 255]),
            ("dark_blue", [29, 43, 83, 255]),
            ("dark_purple", [126, 37, 83, 255]),
            ("dark_green", [0, 135, 81, 255]),
            ("brown", [171, 82, 54, 255]),
            ("dark_grey", [95, 87, 79, 255]),
            ("light_grey", [194, 195, 199, 255]),
            ("white", [255, 241, 232, 255]),
            ("red", [255, 0, 77, 255]),
            ("orange", [255, 163, 0, 255]),
            ("yellow", [255, 236, 39, 255]),
            ("green", [0, 228, 54, 255]),
            ("blue", [41, 173, 255, 255]),
            ("lavender", [131, 118, 156, 255]),
            ("pink", [255, 119, 168, 255]),
            ("peach", [255, 204, 170, 255]),
        ],
    )
}

/// Game Boy 4-color palette
pub fn gameboy() -> Palette {
    make_palette(
        "gameboy",
        &[
            ("darkest", [15, 56, 15, 255]),
            ("dark", [48, 98, 48, 255]),
            ("light", [139, 172, 15, 255]),
            ("lightest", [155, 188, 15, 255]),
        ],
    )
}

/// NES-inspired 24-color subset
pub fn nes() -> Palette {
    make_palette(
        "nes",
        &[
            ("black", [0, 0, 0, 255]),
            ("dark_grey", [88, 88, 88, 255]),
            ("medium_grey", [160, 160, 160, 255]),
            ("light_grey", [192, 192, 192, 255]),
            ("white", [255, 255, 255, 255]),
            ("dark_red", [168, 16, 0, 255]),
            ("red", [228, 0, 0, 255]),
            ("bright_red", [248, 56, 0, 255]),
            ("dark_orange", [196, 80, 0, 255]),
            ("orange", [228, 92, 16, 255]),
            ("dark_yellow", [172, 124, 0, 255]),
            ("yellow", [248, 184, 0, 255]),
            ("dark_green", [0, 120, 0, 255]),
            ("green", [0, 168, 0, 255]),
            ("bright_green", [0, 228, 0, 255]),
            ("dark_blue", [0, 0, 168, 255]),
            ("blue", [0, 120, 248, 255]),
            ("bright_blue", [60, 188, 252, 255]),
            ("dark_purple", [104, 68, 168, 255]),
            ("purple", [148, 120, 248, 255]),
            ("dark_pink", [168, 0, 116, 255]),
            ("pink", [248, 120, 248, 255]),
            ("dark_cyan", [0, 148, 136, 255]),
            ("cyan", [0, 232, 216, 255]),
        ],
    )
}

/// SNES-inspired 32-color palette
pub fn snes() -> Palette {
    make_palette(
        "snes",
        &[
            ("black", [0, 0, 0, 255]),
            ("dark_grey", [49, 49, 49, 255]),
            ("grey", [99, 99, 99, 255]),
            ("light_grey", [173, 173, 173, 255]),
            ("white", [255, 255, 255, 255]),
            ("dark_red", [132, 0, 0, 255]),
            ("red", [214, 40, 40, 255]),
            ("dark_orange", [181, 99, 0, 255]),
            ("orange", [247, 127, 0, 255]),
            ("dark_yellow", [181, 166, 66, 255]),
            ("yellow", [252, 211, 77, 255]),
            ("dark_green", [0, 100, 0, 255]),
            ("green", [46, 139, 87, 255]),
            ("bright_green", [119, 221, 119, 255]),
            ("dark_blue", [0, 0, 139, 255]),
            ("blue", [65, 105, 225, 255]),
            ("sky_blue", [100, 149, 237, 255]),
            ("light_blue", [173, 216, 230, 255]),
            ("dark_purple", [72, 0, 120, 255]),
            ("purple", [138, 43, 226, 255]),
            ("dark_pink", [199, 21, 133, 255]),
            ("pink", [255, 182, 193, 255]),
            ("dark_cyan", [0, 128, 128, 255]),
            ("cyan", [0, 206, 209, 255]),
            ("dark_brown", [101, 67, 33, 255]),
            ("brown", [160, 82, 45, 255]),
            ("tan", [210, 180, 140, 255]),
            ("skin_light", [255, 218, 185, 255]),
            ("skin_dark", [205, 133, 63, 255]),
            ("gold", [255, 215, 0, 255]),
            ("silver", [192, 192, 192, 255]),
            ("transparent", [0, 0, 0, 0]),
        ],
    )
}

/// ENDESGA 32 by ENDESGA, in the order published at
/// <https://lospec.com/palette-list/endesga-32> (the names are ours).
pub fn endesga32() -> Palette {
    make_palette(
        "endesga32",
        &[
            ("rust", [190, 74, 47, 255]),
            ("copper", [215, 118, 67, 255]),
            ("sand", [234, 212, 170, 255]),
            ("tan", [228, 166, 114, 255]),
            ("clay", [184, 111, 80, 255]),
            ("umber", [115, 62, 57, 255]),
            ("dark_brown", [62, 39, 49, 255]),
            ("dark_red", [162, 38, 51, 255]),
            ("red", [228, 59, 68, 255]),
            ("orange", [247, 118, 34, 255]),
            ("amber", [254, 174, 52, 255]),
            ("yellow", [254, 231, 97, 255]),
            ("green", [99, 199, 77, 255]),
            ("dark_green", [62, 137, 72, 255]),
            ("forest", [38, 92, 66, 255]),
            ("deep_teal", [25, 60, 62, 255]),
            ("navy", [18, 78, 137, 255]),
            ("blue", [0, 153, 219, 255]),
            ("cyan", [44, 232, 245, 255]),
            ("white", [255, 255, 255, 255]),
            ("silver", [192, 203, 220, 255]),
            ("blue_grey", [139, 155, 180, 255]),
            ("slate", [90, 105, 136, 255]),
            ("dark_slate", [58, 68, 102, 255]),
            ("midnight", [38, 43, 68, 255]),
            ("void", [24, 20, 37, 255]),
            ("crimson", [255, 0, 68, 255]),
            ("purple", [104, 56, 108, 255]),
            ("magenta", [181, 80, 136, 255]),
            ("salmon", [246, 117, 122, 255]),
            ("skin_light", [232, 183, 150, 255]),
            ("skin_dark", [194, 133, 105, 255]),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_preset_lookup() {
        for name in preset_names() {
            let palette = from_preset(name).unwrap();
            assert!(
                !palette.colors.is_empty(),
                "Palette {name} should have colors"
            );
            assert!(palette.enforce);
        }
    }

    #[test]
    fn test_unknown_preset() {
        assert!(from_preset("nonexistent").is_none());
    }

    #[test]
    fn test_pico8_has_16_colors() {
        let p = pico8();
        assert_eq!(p.colors.len(), 16);
    }

    #[test]
    fn endesga32_matches_the_published_palette() {
        let p = endesga32();
        assert_eq!(p.colors.len(), 32);
        assert_eq!(p.get_color(0), Some([0xbe, 0x4a, 0x2f, 255]));
        assert_eq!(p.get_color(17), Some([0x00, 0x99, 0xdb, 255]));
        assert_eq!(p.get_color(31), Some([0xc2, 0x85, 0x69, 255]));
    }

    #[test]
    fn test_palette_get_color() {
        let p = pico8();
        assert_eq!(p.get_color(0), Some([0, 0, 0, 255]));
        assert!(p.get_color(200).is_none());
    }
}

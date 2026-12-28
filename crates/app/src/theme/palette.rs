use gpui_kit::{App, Global, Rgba, WindowAppearance};

#[derive(Clone, Copy)]
pub struct Palette {
    pub primary: Rgba,
    pub on_primary: Rgba,
    pub primary_surface: Rgba,
    pub surface: Rgba,
    pub surface_sidebar: Rgba,
    pub surface_raised: Rgba,
    pub surface_selected: Rgba,
    pub line: Rgba,
    pub border: Rgba,
    pub on_surface: Rgba,
    pub on_surface_secondary: Rgba,
    pub on_surface_muted: Rgba,
    pub failed: Rgba,
    pub added: Rgba,
    pub removed: Rgba,
}

impl Global for Palette {}

pub const DARK: Palette = Palette {
    primary: colour("d9a0ea"),
    on_primary: colour("2b1433"),
    primary_surface: colour("464353"),
    surface: colour("282c34"),
    surface_sidebar: colour("21252b"),
    surface_raised: colour("343a45"),
    surface_selected: colour("3d4450"),
    line: colour("3a404b"),
    border: colour("5a6270"),
    on_surface: colour("e3e6eb"),
    on_surface_secondary: colour("bcc2cd"),
    on_surface_muted: colour("a0a7b4"),
    failed: colour("f59aa1"),
    added: colour("a5d08a"),
    removed: colour("f7a9af"),
};

pub const LIGHT: Palette = Palette {
    primary: colour("8f2490"),
    on_primary: colour("ffffff"),
    primary_surface: colour("f2e6f3"),
    surface: colour("fafafa"),
    surface_sidebar: colour("e3e4e8"),
    surface_raised: colour("ffffff"),
    surface_selected: colour("d5d8df"),
    line: colour("cfd1d8"),
    border: colour("b0b4be"),
    on_surface: colour("343843"),
    on_surface_secondary: colour("464a56"),
    on_surface_muted: colour("5a5e6a"),
    failed: colour("b3261e"),
    added: colour("2f6b2e"),
    removed: colour("a83025"),
};

pub fn palette(cx: &App) -> Palette {
    *cx.global()
}

pub fn is_dark(appearance: WindowAppearance) -> bool {
    match appearance {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => true,
        WindowAppearance::Light | WindowAppearance::VibrantLight => false,
    }
}

const fn colour(hex: &str) -> Rgba {
    assert!(hex.len() == 6, "a colour has six digits");
    let Ok(value) = u32::from_str_radix(hex, 16) else {
        panic!("a colour is hexadecimal");
    };
    let [_, red, green, blue] = value.to_be_bytes();
    Rgba {
        r: red as f32 / 255.,
        g: green as f32 / 255.,
        b: blue as f32 / 255.,
        a: 1.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EASY_TO_READ: f32 = 4.5;

    #[test]
    fn text_is_easy_to_read_on_everything_it_sits_on() {
        for (theme, palette) in [("dark", DARK), ("light", LIGHT)] {
            let Palette {
                primary,
                on_primary,
                primary_surface,
                surface,
                surface_sidebar,
                surface_raised,
                surface_selected,
                line: _,
                border: _,
                on_surface,
                on_surface_secondary,
                on_surface_muted,
                failed,
                added,
                removed,
            } = palette;
            let anywhere = [
                primary_surface,
                surface,
                surface_sidebar,
                surface_raised,
                surface_selected,
            ];
            for (name, text, behind) in [
                ("on_primary", on_primary, &[primary][..]),
                ("on_surface", on_surface, &anywhere),
                ("on_surface_secondary", on_surface_secondary, &anywhere),
                (
                    "on_surface_muted",
                    on_surface_muted,
                    &[surface, surface_sidebar, surface_raised],
                ),
                (
                    "failed",
                    failed,
                    &[surface, surface_sidebar, surface_selected],
                ),
                ("added", added, &[surface]),
                ("removed", removed, &[surface]),
            ] {
                for behind in behind {
                    let contrast = contrast(text, *behind);
                    assert!(contrast >= EASY_TO_READ, "{theme} {name}: {contrast}");
                }
            }
        }
    }

    fn contrast(one: Rgba, other: Rgba) -> f32 {
        let (one, other) = (luminance(one), luminance(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    fn luminance(colour: Rgba) -> f32 {
        let linear = |channel: f32| {
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(colour.r) + 0.7152 * linear(colour.g) + 0.0722 * linear(colour.b)
    }
}

use gpui_kit::{
    App, FontWeight, Pixels, Rgba, Styled,
    base::{ColorTokens, Theme, input::CursorBlink},
    px,
};

pub const BORDER: Rgba = colour("3a3a3a");
pub const LINE: Rgba = colour("272727");
pub const ON_SURFACE: Rgba = colour("f4f4f4");
pub const ON_SURFACE_MUTED: Rgba = colour("8f8f8f");
pub const ON_SURFACE_SECONDARY: Rgba = colour("b9b9b9");
pub const SURFACE: Rgba = colour("101010");
pub const SURFACE_RAISED: Rgba = colour("191919");
pub const SURFACE_SELECTED: Rgba = colour("222222");

pub const SPACING_SM: Pixels = px(8.);
pub const SPACING_MD: Pixels = px(16.);
pub const SPACING_LG: Pixels = px(28.);

pub const ROUNDED_SM: Pixels = px(4.);
pub const ROUNDED_MD: Pixels = px(6.);

pub const MESSAGE: Typography = Typography::new(16., 24., FontWeight::SEMIBOLD);
pub const BODY: Typography = Typography::new(15.5, 24., FontWeight::NORMAL);
pub const UI: Typography = Typography::new(14.5, 20., FontWeight::NORMAL);
pub const UI_STRONG: Typography = Typography::new(14.5, 20., FontWeight::SEMIBOLD);

#[derive(Clone, Copy)]
pub struct Typography {
    size: Pixels,
    line_height: Pixels,
    weight: FontWeight,
}

impl Typography {
    const fn new(size: f32, line_height: f32, weight: FontWeight) -> Self {
        Self {
            size: px(size),
            line_height: px(line_height),
            weight,
        }
    }
}

pub trait TypographyExt: Styled {
    fn typography(self, typography: Typography) -> Self {
        self.text_size(typography.size)
            .line_height(typography.line_height)
            .font_weight(typography.weight)
    }
}

impl<E: Styled> TypographyExt for E {}

pub fn install(cx: &mut App) {
    let shared = Theme::global_mut(cx);
    shared.cursor_blink = CursorBlink::steady();
    shared.tokens.colors = ColorTokens::dark();
    shared.tokens.colors.foreground = ON_SURFACE.into();
    shared.tokens.colors.muted_foreground = ON_SURFACE_MUTED.into();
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

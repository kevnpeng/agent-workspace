use gpui_kit::{
    App, FontWeight, Pixels, Rgba, StyleRefinement, Styled,
    base::{
        ColorTokens, Theme, ThemeAppearance,
        input::CursorBlink,
        text::{TextViewDefaults, TextViewStyle},
    },
    px, transparent_black,
};
use std::borrow::Cow;

const FONTS: [&[u8]; 3] = [
    include_bytes!("../fonts/special-gothic/SpecialGothic-Regular.otf"),
    include_bytes!("../fonts/special-gothic/SpecialGothic-SemiBold.otf"),
    include_bytes!("../fonts/m-plus-1-code/MPLUS1Code-Regular.otf"),
];
const INTERFACE: &str = "Special Gothic";
const CODE_FONT: &str = "M PLUS 1 Code";
const CODE_IN_TEXT: f32 = 0.92;

pub const ADDED: Rgba = colour("86cf9b");
pub const BORDER: Rgba = colour("3a3a3a");
pub const LINE: Rgba = colour("272727");
pub const ON_SURFACE: Rgba = colour("f4f4f4");
pub const ON_SURFACE_MUTED: Rgba = colour("8f8f8f");
pub const ON_SURFACE_SECONDARY: Rgba = colour("b9b9b9");
pub const ON_PRIMARY: Rgba = colour("0c1316");
pub const PRIMARY: Rgba = colour("6ccdea");
pub const REMOVED: Rgba = colour("f7958b");
pub const SURFACE: Rgba = colour("101010");
pub const SURFACE_RAISED: Rgba = colour("191919");
pub const SURFACE_SELECTED: Rgba = colour("222222");

pub const SPACING_SM: Pixels = px(8.);
pub const SPACING_MD: Pixels = px(16.);
pub const SPACING_LG: Pixels = px(28.);

pub const ROUNDED_SM: Pixels = px(4.);
pub const ROUNDED_MD: Pixels = px(6.);

pub const MESSAGE: Typography = Typography::new(INTERFACE, 16., 24., FontWeight::SEMIBOLD);
pub const BODY: Typography = Typography::new(INTERFACE, 15.5, 24., FontWeight::NORMAL);
pub const UI: Typography = Typography::new(INTERFACE, 14.5, 20., FontWeight::NORMAL);
pub const UI_STRONG: Typography = Typography::new(INTERFACE, 14.5, 20., FontWeight::SEMIBOLD);
pub const CODE: Typography = Typography::new(CODE_FONT, 13., 20., FontWeight::NORMAL);

#[derive(Clone, Copy)]
pub struct Typography {
    family: &'static str,
    size: Pixels,
    line_height: Pixels,
    weight: FontWeight,
}

impl Typography {
    const fn new(family: &'static str, size: f32, line_height: f32, weight: FontWeight) -> Self {
        Self {
            family,
            size: px(size),
            line_height: px(line_height),
            weight,
        }
    }
}

pub trait TypographyExt: Styled {
    fn typography(self, typography: Typography) -> Self {
        self.font_family(typography.family)
            .text_size(typography.size)
            .line_height(typography.line_height)
            .font_weight(typography.weight)
    }
}

impl<E: Styled> TypographyExt for E {}

pub fn install(cx: &mut App) {
    cx.text_system()
        .add_fonts(FONTS.map(Cow::Borrowed).into())
        .expect("the bundled fonts are readable");
    let shared = Theme::global_mut(cx);
    shared.cursor_blink = CursorBlink::steady();
    shared.appearance = ThemeAppearance::Dark;
    shared.tokens.colors = ColorTokens::dark();
    shared.tokens.colors.foreground = ON_SURFACE.into();
    shared.tokens.colors.muted_foreground = ON_SURFACE_MUTED.into();
    shared.tokens.typography.sans = INTERFACE.into();
    TextViewDefaults::new()
        .with_style(formatted_text(shared))
        .install(cx);
}

fn formatted_text(theme: &Theme) -> TextViewStyle {
    TextViewStyle::from_theme(theme)
        .with_foreground(ON_SURFACE_SECONDARY.into())
        .with_link(ON_SURFACE.into())
        .with_border(BORDER.into())
        .with_code_background(SURFACE_RAISED.into())
        .with_table(StyleRefinement::default().bg(transparent_black()))
        .with_heading(|_| {
            StyleRefinement::default()
                .typography(MESSAGE)
                .text_color(ON_SURFACE)
        })
        .with_inline_code_style(
            StyleRefinement::default()
                .font_family(CODE_FONT)
                .text_size(BODY.size * CODE_IN_TEXT)
                .bg(transparent_black())
                .p_0(),
        )
        .with_code_block(
            StyleRefinement::default()
                .typography(CODE)
                .rounded(ROUNDED_SM),
        )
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

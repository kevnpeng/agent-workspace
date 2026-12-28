mod palette;

use gpui_kit::{
    App, FontWeight, Pixels, StyleRefinement, Styled, Window, WindowAppearance,
    base::{
        ColorTokens, Theme, ThemeAppearance,
        input::CursorBlink,
        text::{TextViewDefaults, TextViewStyle},
    },
    px, transparent_black,
};
use palette::{DARK, LIGHT, is_dark};
use std::borrow::Cow;

pub use palette::{Palette, palette};

const FONTS: [&[u8]; 3] = [
    include_bytes!("../fonts/special-gothic/SpecialGothic-Regular.otf"),
    include_bytes!("../fonts/special-gothic/SpecialGothic-SemiBold.otf"),
    include_bytes!("../fonts/m-plus-1-code/MPLUS1Code-Regular.otf"),
];
const INTERFACE: &str = "Special Gothic";
const CODE_FONT: &str = "M PLUS 1 Code";
const CODE_IN_TEXT: f32 = 0.9;

pub const SPACING_SM: Pixels = px(8.);
pub const SPACING_MD: Pixels = px(16.);
pub const SPACING_LG: Pixels = px(24.);

pub const ROUNDED_SM: Pixels = px(5.);
pub const ROUNDED_MD: Pixels = px(8.);

pub const BODY: Typography = Typography::new(INTERFACE, 15., 24., FontWeight::NORMAL);
pub const BODY_STRONG: Typography = Typography::new(INTERFACE, 15., 24., FontWeight::SEMIBOLD);
pub const UI: Typography = Typography::new(INTERFACE, 14.5, 20., FontWeight::NORMAL);
pub const UI_STRONG: Typography = Typography::new(INTERFACE, 14.5, 20., FontWeight::SEMIBOLD);
pub const LABEL: Typography = Typography::new(INTERFACE, 13., 20., FontWeight::NORMAL);
pub const LABEL_STRONG: Typography = Typography::new(INTERFACE, 13., 20., FontWeight::SEMIBOLD);
pub const CODE: Typography = Typography::new(CODE_FONT, 13., 21., FontWeight::NORMAL);

#[derive(Clone, Copy)]
pub struct Typography {
    family: &'static str,
    size: Pixels,
    pub line_height: Pixels,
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
    use_colours_for(cx.window_appearance(), cx);
}

pub fn follow_macos(window: &Window) {
    window
        .observe_window_appearance(|window, cx| {
            use_colours_for(window.appearance(), cx);
            cx.refresh_windows();
        })
        .detach();
}

fn use_colours_for(appearance: WindowAppearance, cx: &mut App) {
    let (palette, appearance, colours) = if is_dark(appearance) {
        (DARK, ThemeAppearance::Dark, ColorTokens::dark())
    } else {
        (LIGHT, ThemeAppearance::Light, ColorTokens::light())
    };
    cx.set_global(palette);
    let shared = Theme::global_mut(cx);
    shared.cursor_blink = CursorBlink::steady();
    shared.appearance = appearance;
    shared.tokens.colors = colours;
    shared.tokens.colors.foreground = palette.on_surface.into();
    shared.tokens.colors.muted_foreground = palette.on_surface_muted.into();
    shared.tokens.typography.sans = INTERFACE.into();
    TextViewDefaults::new()
        .with_style(formatted_text(shared, palette))
        .install(cx);
}

fn formatted_text(theme: &Theme, palette: Palette) -> TextViewStyle {
    TextViewStyle::from_theme(theme)
        .with_foreground(palette.on_surface_secondary.into())
        .with_link(palette.on_surface.into())
        .with_border(palette.border.into())
        .with_code_background(palette.surface_raised.into())
        .with_table(StyleRefinement::default().bg(transparent_black()))
        .with_heading(move |_| {
            StyleRefinement::default()
                .typography(BODY_STRONG)
                .text_color(palette.on_surface)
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

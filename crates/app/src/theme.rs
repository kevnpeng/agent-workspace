use gpui_kit::{Pixels, Rgba, px};

pub const LINE: Rgba = colour(0x272727);
pub const SURFACE: Rgba = colour(0x101010);

pub const SPACING_MD: Pixels = px(16.);

const fn colour(hex: u32) -> Rgba {
    let [_, red, green, blue] = hex.to_be_bytes();
    Rgba {
        r: red as f32 / 255.,
        g: green as f32 / 255.,
        b: blue as f32 / 255.,
        a: 1.,
    }
}

use gpui_kit::{Pixels, Rgba, px};

pub const LINE: Rgba = colour("272727");
pub const SURFACE: Rgba = colour("101010");

pub const SPACING_MD: Pixels = px(16.);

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

use crate::theme;
use gpui_kit::{
    InteractiveElement, IntoElement, MouseButton, Pixels, Styled, TitlebarOptions, WindowOptions,
    div, point, px,
};

const HEIGHT: Pixels = px(46.);

pub fn window_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("Marimba".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(theme::SPACING_MD, theme::SPACING_MD)),
        }),
        app_owns_titlebar_drag: true,
        ..WindowOptions::default()
    }
}

pub fn title_bar() -> impl IntoElement {
    div()
        .h(HEIGHT)
        .w_full()
        .border_b_1()
        .border_color(theme::LINE)
        .on_mouse_down(MouseButton::Left, |click, window, _| {
            if click.click_count == 2 {
                window.titlebar_double_click();
            } else {
                window.start_window_move();
            }
        })
}

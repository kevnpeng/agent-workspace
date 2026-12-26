use crate::theme;
use gpui_kit::{
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, Styled, TitlebarOptions, Window,
    div, point,
};

pub fn options() -> TitlebarOptions {
    TitlebarOptions {
        title: Some("Marimba".into()),
        appears_transparent: true,
        traffic_light_position: Some(point(theme::SPACING_MD, theme::SPACING_MD)),
    }
}

pub fn title_bar() -> impl IntoElement {
    div()
        .h(theme::COMPONENTS_TITLE_BAR_HEIGHT)
        .w_full()
        .border_b_1()
        .border_color(theme::COLORS_LINE)
        .on_mouse_down(
            MouseButton::Left,
            |click: &MouseDownEvent, window: &mut Window, _| {
                if click.click_count == 2 {
                    window.titlebar_double_click();
                } else {
                    window.start_window_move();
                }
            },
        )
}

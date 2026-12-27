use crate::theme::{self, TypographyExt};
use gpui_kit::{
    InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, SharedString, Styled,
    TitlebarOptions, WindowOptions, div, point, px,
};

const HEIGHT: Pixels = px(46.);
const WINDOW_BUTTONS_WIDTH: Pixels = px(86.);

pub fn window_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("Marimba".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(theme::SPACING_MD, theme::SPACING_MD)),
        }),
        app_owns_titlebar_drag: true,
        show: !cfg!(feature = "driver"),
        ..WindowOptions::default()
    }
}

pub fn title_bar(title: Option<SharedString>) -> impl IntoElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(HEIGHT)
        .w_full()
        .pl(WINDOW_BUTTONS_WIDTH)
        .pr(theme::SPACING_MD)
        .border_b_1()
        .border_color(theme::LINE)
        .typography(theme::UI_STRONG)
        .text_color(theme::ON_SURFACE)
        .on_mouse_down(MouseButton::Left, |click, window, _| {
            if click.click_count == 2 {
                window.titlebar_double_click();
            } else {
                window.start_window_move();
            }
        })
        .children(title.map(|title| div().truncate().child(title)))
}

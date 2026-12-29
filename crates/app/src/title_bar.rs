use crate::{
    button,
    menu::ToggleSessions,
    theme::{self, TypographyExt},
};
use gpui_kit::{
    App, Div, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, SharedString,
    Size, Stateful, Styled, TitlebarOptions, WindowOptions, base::TestTextExt, div, point,
    prelude::FluentBuilder, px, size,
};

const HEIGHT: Pixels = px(46.);
const WINDOW_BUTTONS_WIDTH: Pixels = px(86.);
const SMALLEST_WINDOW: Size<Pixels> = size(px(640.), px(400.));
const PROJECT_WIDTH: Pixels = px(240.);
const PICTURE_WIDTH: Pixels = px(15.);
const PICTURE_HEIGHT: Pixels = px(13.);
const PICTURE_CORNER: Pixels = px(2.);
const DOT: Pixels = px(7.);

pub fn window_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("Marimba".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(theme::SPACING_MD, theme::SPACING_MD)),
        }),
        app_owns_titlebar_drag: true,
        window_min_size: Some(SMALLEST_WINDOW),
        show: !cfg!(feature = "driver"),
        ..WindowOptions::default()
    }
}

pub fn title_bar(cx: &App) -> Stateful<Div> {
    let palette = theme::palette(cx);
    div()
        .id("title-bar")
        .flex()
        .flex_none()
        .items_center()
        .gap(theme::SPACING_MD)
        .h(HEIGHT)
        .w_full()
        .pl(WINDOW_BUTTONS_WIDTH)
        .pr(theme::SPACING_MD)
        .bg(palette.surface_sidebar)
        .border_b_1()
        .border_color(palette.line)
        .on_mouse_down(MouseButton::Left, |click, window, _| {
            if click.click_count == 2 {
                window.titlebar_double_click();
            } else {
                window.start_window_move();
            }
        })
}

pub fn title(name: SharedString, project: SharedString, cx: &App) -> Div {
    let palette = theme::palette(cx);
    div()
        .flex()
        .min_w_0()
        .gap_3()
        .child(
            div()
                .truncate()
                .typography(theme::UI_STRONG)
                .text_color(palette.on_surface)
                .child(name.clone())
                .test_text(name),
        )
        .child(
            div()
                .flex_none()
                .max_w(PROJECT_WIDTH)
                .truncate()
                .typography(theme::UI)
                .text_color(palette.on_surface_muted)
                .child(project.clone())
                .test_text(project),
        )
}

pub fn sessions_button(is_open: bool, needs_user: bool, cx: &App) -> impl IntoElement {
    let palette = theme::palette(cx);
    let label = match (is_open, needs_user) {
        (true, _) => "Hide sessions",
        (false, false) => "Show sessions",
        (false, true) => "Show sessions, waiting for you",
    };
    let picture = div()
        .w(PICTURE_WIDTH)
        .h(PICTURE_HEIGHT)
        .rounded(PICTURE_CORNER)
        .border_1()
        .border_color(palette.on_surface_secondary)
        .child(
            div()
                .h_full()
                .w(PICTURE_WIDTH / 3.)
                .border_r_1()
                .border_color(palette.on_surface_secondary),
        );
    let dot = div()
        .absolute()
        .top_1()
        .right_1()
        .size(DOT)
        .rounded_full()
        .bg(palette.primary);
    let button = button::icon("sessions", label, cx)
        .relative()
        .when(is_open, |button| button.bg(palette.surface_selected))
        .child(picture)
        .when(needs_user, |button| button.child(dot))
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSessions), cx));
    div()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(button)
}

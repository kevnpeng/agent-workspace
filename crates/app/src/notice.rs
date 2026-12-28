use crate::{
    column::text,
    theme::{self, TypographyExt},
};
use agent_core::Notice;
use gpui_kit::{App, Div, ParentElement, Pixels, SharedString, Styled, base::Button, div, px};

const LEVEL_WITH_THE_REPLIES: Pixels = px(34.);

pub fn notice(
    id: &str,
    Notice { headline, details }: &Notice,
    dismiss: Option<Button>,
    cx: &App,
) -> Div {
    let palette = theme::palette(cx);
    let details = details.iter().enumerate().map(|(line, detail)| {
        let id = SharedString::from(format!("{id} {line}"));
        div().child(text(id, detail))
    });
    div()
        .flex()
        .items_start()
        .gap(theme::SPACING_MD)
        .pl(LEVEL_WITH_THE_REPLIES)
        .py_3()
        .border_t_1()
        .border_color(palette.line)
        .typography(theme::UI)
        .text_color(palette.on_surface_secondary)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .typography(theme::UI_STRONG)
                        .text_color(palette.on_surface)
                        .child(text(SharedString::from(format!("{id} headline")), headline)),
                )
                .children(details),
        )
        .children(dismiss)
}

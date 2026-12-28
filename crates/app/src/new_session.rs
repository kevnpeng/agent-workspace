use crate::{
    message_box::{self, MessageBox},
    storage_writer::StorageWriter,
};
use agent_core::Project;
use gpui_kit::{Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div};

pub struct NewSession {
    pub project: Project,
    message: Entity<MessageBox>,
    writer: Entity<StorageWriter>,
}

impl NewSession {
    pub fn new(
        project: Project,
        message: Entity<MessageBox>,
        writer: Entity<StorageWriter>,
    ) -> Self {
        Self {
            project,
            message,
            writer,
        }
    }

    pub fn focus_message(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.message
            .update(cx, |message, cx| message.focus(window, cx));
    }
}

impl Render for NewSession {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let send = message_box::send_button(&self.message, cx);
        let problems = self.writer.read(cx).problem();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .justify_end()
            .child(message_box::footer(problems, &self.message, None, send, cx))
    }
}

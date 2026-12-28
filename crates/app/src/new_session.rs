use crate::{
    message_box::{self, MessageBox},
    notice::notice,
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
        let unsaved = self.writer.read(cx).problem();
        let unsaved = unsaved.map(|unsaved| notice("unsaved", unsaved, None, cx));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .justify_end()
            .child(message_box::footer(unsaved, &self.message, None, send, cx))
    }
}

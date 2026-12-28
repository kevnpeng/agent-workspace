use super::Conversation;
use gpui_kit::{App, Context};

impl Conversation {
    pub fn enter_screen(&mut self, cx: &mut Context<Self>) {
        self.is_on_screen = true;
        self.session.mark_reviewed();
        self.save(cx);
        cx.notify();
    }

    pub fn leave_screen(&mut self) {
        self.is_on_screen = false;
    }

    pub fn can_be_dropped(&self, cx: &App) -> bool {
        !self.is_on_screen
            && self.agent.is_none()
            && self.session.allowed().is_empty()
            && self.storage.has_written(self.id)
            && self.message.read(cx).value().trim().is_empty()
    }
}

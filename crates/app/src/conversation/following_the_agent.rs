use super::Conversation;
use gpui_kit::{Context, Task, Window};
use providers::Events;

#[derive(Default)]
pub struct FollowingTheAgent {
    listening: Option<Task<()>>,
    resting: Option<Task<()>>,
}

impl Conversation {
    pub(super) fn listen(
        &mut self,
        mut events: Events,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.following.listening = Some(cx.spawn_in(window, async move |conversation, cx| {
            if let Some(process) = events.process().await {
                conversation
                    .update(cx, |conversation, cx| {
                        conversation.session.agent_started(process);
                        conversation.save(cx);
                    })
                    .ok();
            }
            while let Some(news) = events.next().await {
                conversation
                    .update_in(cx, |conversation, window, cx| {
                        conversation.show(news, window, cx);
                    })
                    .ok();
            }
        }));
    }

    pub(super) fn rest_once_idle(&mut self, cx: &mut Context<Self>) {
        if !self.session.has_an_agent() {
            self.following = FollowingTheAgent::default();
        }
        self.following.resting = self.session.rests_after().map(|time| {
            cx.spawn(async move |conversation, cx| {
                cx.background_executor().timer(time).await;
                conversation
                    .update(cx, |conversation, cx| {
                        conversation.session.rest();
                        conversation.following = FollowingTheAgent::default();
                        if conversation.can_be_dropped(cx) {
                            cx.notify();
                        }
                    })
                    .ok();
            })
        });
    }
}

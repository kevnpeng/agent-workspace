use super::Conversation;
use gpui_kit::{Context, Task, Window};
use providers::Events;

pub struct FollowingTheAgent {
    _listening: Task<()>,
    resting: Option<Task<()>>,
}

impl Conversation {
    pub(super) fn follow_the_agent(
        &mut self,
        mut events: Events,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let listening = cx.spawn_in(window, async move |conversation, cx| {
            while let Some(news) = events.next().await {
                conversation
                    .update_in(cx, |conversation, window, cx| {
                        conversation.show(news, window, cx);
                    })
                    .ok();
            }
        });
        self.following = Some(FollowingTheAgent {
            _listening: listening,
            resting: None,
        });
    }

    pub(super) fn rest_once_idle(&mut self, cx: &mut Context<Self>) {
        if !self.session.has_an_agent() {
            self.following = None;
        }
        let Some(following) = &mut self.following else {
            return;
        };
        following.resting = self.session.rests_after().map(|time| {
            cx.spawn(async move |conversation, cx| {
                cx.background_executor().timer(time).await;
                conversation
                    .update(cx, |conversation, cx| {
                        conversation.session.rest();
                        conversation.rest_once_idle(cx);
                        if conversation.can_be_dropped(cx) {
                            cx.notify();
                        }
                    })
                    .ok();
            })
        });
    }
}

use super::Conversation;
use gpui_kit::{Context, Task, Window};
use providers::{Agent, Launch};
use std::{sync::Arc, time::Duration};

const RESTS_AFTER: Duration = Duration::from_secs(2 * 60);

pub struct RunningAgent {
    pub agent: Agent,
    _listening: Task<()>,
    resting: Option<Task<()>>,
}

impl Conversation {
    pub(super) fn start_agent(
        &self,
        request: Arc<str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> RunningAgent {
        let launch = Launch {
            folder: self.folder.to_path_buf(),
            resume_from: self.session.resume_from().cloned(),
            allowed: self.session.allowed().to_vec(),
        };
        let (agent, mut events) = self.provider.start(launch, request);
        RunningAgent {
            agent,
            _listening: cx.spawn_in(window, async move |conversation, cx| {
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
            }),
            resting: None,
        }
    }

    pub(super) fn rest_once_idle(&mut self, cx: &mut Context<Self>) {
        let Some(running) = &mut self.agent else {
            return;
        };
        running.resting = self.session.is_idle().then(|| {
            cx.spawn(async move |conversation, cx| {
                cx.background_executor().timer(RESTS_AFTER).await;
                conversation
                    .update(cx, |conversation, cx| {
                        conversation.agent = None;
                        if conversation.can_be_dropped(cx) {
                            cx.notify();
                        }
                    })
                    .ok();
            })
        });
    }
}

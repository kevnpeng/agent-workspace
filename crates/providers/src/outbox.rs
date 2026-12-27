use session_model::Event;
use std::mem;
use tokio::sync::mpsc;

const MOST_WAITING: usize = 64;

pub struct Outbox {
    waiting: Vec<Event>,
    collected: mpsc::Sender<Vec<Event>>,
}

impl Outbox {
    pub fn new() -> (Self, mpsc::Receiver<Vec<Event>>) {
        let (collected, batches) = mpsc::channel(1);
        let outbox = Self {
            waiting: Vec::new(),
            collected,
        };
        (outbox, batches)
    }

    pub fn has_room(&self) -> bool {
        self.waiting.len() < MOST_WAITING
    }

    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    pub fn put(&mut self, event: Event) {
        if let Event::Writing(text) = &event
            && let Some(Event::Writing(earlier_text)) = self.waiting.last_mut()
        {
            earlier_text.push_str(text);
        } else {
            self.waiting.push(event);
        }
    }

    pub async fn deliver(&mut self) {
        match self.collected.reserve().await {
            Ok(place) => place.send(mem::take(&mut self.waiting)),
            Err(_) => self.waiting.clear(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use session_model::{Outcome, StartedBy};

    const FINISHED: Event = Event::TurnEnded {
        started_by: StartedBy::User,
        outcome: Outcome::Finished,
    };

    #[tokio::test]
    async fn text_merges_while_it_waits_and_nothing_else_is_lost() {
        let (mut outbox, mut batches) = Outbox::new();
        outbox.put(Event::TurnStarted);
        outbox.deliver().await;
        for _ in 0..10_000 {
            assert!(outbox.has_room());
            outbox.put(Event::Writing("a".into()));
        }
        outbox.put(Event::Replied("done".into()));
        outbox.put(Event::Writing("b".into()));
        outbox.put(FINISHED);

        assert_eq!(batches.recv().await, Some(vec![Event::TurnStarted]));
        outbox.deliver().await;
        assert!(outbox.is_empty());
        assert_eq!(
            batches.recv().await,
            Some(vec![
                Event::Writing("a".repeat(10_000)),
                Event::Replied("done".into()),
                Event::Writing("b".into()),
                FINISHED,
            ])
        );
    }

    #[test]
    fn a_full_outbox_asks_the_agent_to_wait() {
        let (mut outbox, _batches) = Outbox::new();
        for _ in 0..MOST_WAITING {
            assert!(outbox.has_room());
            outbox.put(Event::TurnStarted);
        }
        assert!(!outbox.has_room());
    }

    #[tokio::test]
    async fn delivering_to_nobody_does_not_wait() {
        let (mut outbox, batches) = Outbox::new();
        drop(batches);
        outbox.put(Event::TurnStarted);
        outbox.deliver().await;
        assert!(outbox.is_empty());
    }
}

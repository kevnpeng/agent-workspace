use session_model::{Entry, Event, Outcome, Session, StartedBy};

#[test]
fn each_message_gets_the_next_number() {
    let mut session = Session::start("one".into());
    session.apply(Event::TurnEnded {
        started_by: StartedBy::User,
        outcome: Outcome::Finished,
    });
    assert_eq!(session.send("two".into()), Ok(()));
    assert_eq!(
        session.entries(),
        [
            Entry::Request {
                number: 1,
                text: "one".into(),
            },
            Entry::Request {
                number: 2,
                text: "two".into(),
            },
        ]
    );
}

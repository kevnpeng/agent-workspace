use super::rows;
use crate::{
    button,
    theme::{self, TypographyExt},
};
use gpui_kit::{
    App, Div, InteractiveElement, IntoElement, ParentElement, Pixels, SharedString,
    StatefulInteractiveElement, Styled, Window, base::TestTextExt, div, prelude::FluentBuilder, px,
};
use session_model::{Action, Answer, Approval, Grant, Target, Work};
use std::{rc::Rc, sync::Arc};

const LONGEST_NAMED_IN_THE_QUESTION: usize = 80;
const MOST_LINES_OF_DETAIL: usize = 200;
const TALLEST_BLOCK: Pixels = px(240.);

pub fn approval(
    approval: &Approval,
    others_waiting: usize,
    answer: impl Fn(Answer, &mut Window, &mut App) + 'static,
) -> Div {
    let (verb, subject) = question(&approval.action);
    let fits_in_the_question =
        subject.lines().count() == 1 && subject.chars().count() <= LONGEST_NAMED_IN_THE_QUESTION;
    let subject = visible(subject);
    let question = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_wrap()
        .typography(theme::UI)
        .text_color(theme::ON_SURFACE);
    let question = if fits_in_the_question {
        question
            .child(words(format!("{verb}\u{a0}")))
            .child(
                div()
                    .min_w_0()
                    .typography(theme::CODE)
                    .child(words(subject.clone())),
            )
            .child(words("?"))
    } else {
        question.child(words(format!("{verb} this?")))
    };
    let blocks = [
        (!fits_in_the_question).then_some(subject),
        approval.details.as_deref().map(shortened),
    ];
    div()
        .flex()
        .flex_col()
        .gap(theme::SPACING_SM)
        .p_3()
        .border_b_1()
        .border_color(theme::LINE)
        .child(
            div()
                .flex()
                .items_center()
                .gap(theme::SPACING_SM)
                .child(question)
                .child(answers(approval, answer)),
        )
        .children(
            blocks
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(index, text)| block(approval, index, text)),
        )
        .children(session_scope(approval).map(|scope| note(format!("For this session: {scope}"))))
        .when(others_waiting > 0, |bar| {
            bar.child(note(format!("{others_waiting} more waiting")))
        })
}

fn answers(approval: &Approval, answer: impl Fn(Answer, &mut Window, &mut App) + 'static) -> Div {
    let answer = Rc::new(answer);
    let on_first_click = |given: Answer| {
        let answer = answer.clone();
        button::first_click(move |window, cx| answer(given.clone(), window, cx))
    };
    let id = |name: &str| SharedString::from(format!("{name} {}", approval.id));
    let for_session = (!approval.for_session.is_empty()).then(|| {
        button::secondary(id("allow-for-session"), "Allow for this session").on_click(
            on_first_click(Answer::AllowForSession(approval.for_session.clone())),
        )
    });
    div()
        .flex()
        .flex_none()
        .gap(theme::SPACING_SM)
        .child(button::quiet(id("deny"), "Deny").on_click(on_first_click(Answer::Deny)))
        .children(for_session)
        .child(
            button::primary(id("allow-once"), "Allow once")
                .on_click(on_first_click(Answer::AllowOnce)),
        )
}

fn question(action: &Action) -> (&'static str, &str) {
    match action {
        Action::Look(Target::File(file)) => ("Read", file),
        Action::Look(Target::Pattern(pattern)) => ("Search for", pattern),
        Action::Work(Work::Edit(file)) => ("Edit", file),
        Action::Work(Work::Write(file)) => ("Write", file),
        Action::Work(Work::Run(command)) => ("Run", command),
        Action::Work(Work::Delegate(task)) => ("Start a subagent to", task),
        Action::Work(Work::Fetch(address)) => ("Fetch", address),
        Action::Work(Work::UseTool(tool)) => ("Use", tool),
    }
}

fn session_scope(approval: &Approval) -> Option<String> {
    if let (Action::Work(Work::Run(command)), [Grant::Run(allowed)]) =
        (&approval.action, &approval.for_session[..])
        && command == allowed
        && !allowed.contains('*')
    {
        return None;
    }
    let grants: Vec<_> = approval.for_session.iter().map(described).collect();
    (!grants.is_empty()).then(|| visible(&grants.join(", ")))
}

fn described(grant: &Grant) -> String {
    match grant {
        Grant::Run(pattern) => format!("run {pattern}"),
        Grant::Read(pattern) => format!("read {pattern}"),
        Grant::Use {
            tool,
            pattern: Some(pattern),
        } => format!("use {tool} for {pattern}"),
        Grant::Use {
            tool,
            pattern: None,
        } => format!("any use of {tool}"),
        Grant::ChangeFiles => "all file changes".into(),
        Grant::WorkIn(folder) => format!("work in {folder}"),
    }
}

fn shortened(details: &str) -> String {
    let mut lines = details.lines();
    let shown: Vec<_> = lines.by_ref().take(MOST_LINES_OF_DETAIL).collect();
    let shown = visible(&shown.join("\n"));
    match lines.count() {
        0 => shown,
        hidden => format!("{shown}\n… and {hidden} more lines"),
    }
}

fn visible(text: &str) -> String {
    text.chars()
        .flat_map(|character| {
            let is_shown = character == '\n' || character == '\t' || !is_hidden(character);
            let escaped = (!is_shown).then(|| character.escape_unicode());
            let plain = is_shown.then_some(character);
            escaped.into_iter().flatten().chain(plain)
        })
        .collect()
}

fn is_hidden(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{2069}'
                | '\u{feff}'
                | '\u{e0000}'..='\u{e007f}'
        )
}

fn block(approval: &Approval, index: usize, text: String) -> impl IntoElement + use<> {
    let id = SharedString::from(format!("asked {index} {}", approval.id));
    let text: Arc<str> = text.into();
    div()
        .id(id)
        .max_h(TALLEST_BLOCK)
        .overflow_y_scroll()
        .p_2()
        .rounded(theme::ROUNDED_SM)
        .bg(theme::SURFACE)
        .typography(theme::CODE)
        .text_color(theme::ON_SURFACE)
        .child(rows::text("text", &text))
}

fn note(text: String) -> Div {
    div()
        .typography(theme::UI)
        .text_color(theme::ON_SURFACE_MUTED)
        .child(words(text))
}

fn words(text: impl Into<SharedString>) -> impl IntoElement {
    let text = text.into();
    div().min_w_0().child(text.clone()).test_text(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_that_could_hide_a_command_are_spelled_out() {
        for (text, shown) in [
            ("ls -la\n\tcd é 日本", "ls -la\n\tcd é 日本"),
            ("ls\r rm", "ls\\u{d} rm"),
            (
                "a\u{202e}b\u{200b}c\u{1b}[8m",
                "a\\u{202e}b\\u{200b}c\\u{1b}[8m",
            ),
        ] {
            assert_eq!(visible(text), shown);
        }
    }

    #[test]
    fn long_details_say_how_much_is_missing() {
        assert_eq!(shortened("one\ntwo"), "one\ntwo");
        let shown = shortened(&"line\n".repeat(MOST_LINES_OF_DETAIL + 3));
        assert!(shown.ends_with("line\n… and 3 more lines"));
    }

    #[test]
    fn the_session_scope_shows_whenever_it_is_wider_than_the_question() {
        for (command, grants, shown) in [
            ("npm test", vec![Grant::Run("npm test".into())], None),
            ("npm test", vec![], None),
            ("rm *", vec![Grant::Run("rm *".into())], Some("run rm *")),
            (
                "mkdir a",
                vec![Grant::Run("mkdir a *".into())],
                Some("run mkdir a *"),
            ),
            (
                "touch /b/c",
                vec![Grant::ChangeFiles, Grant::WorkIn("/b".into())],
                Some("all file changes, work in /b"),
            ),
        ] {
            let approval = Approval {
                id: "approval".into(),
                step: "step".into(),
                action: Action::Work(Work::Run(command.into())),
                details: None,
                for_session: grants,
            };
            assert_eq!(session_scope(&approval).as_deref(), shown, "{command}");
        }
    }
}

// https://www.unicode.org/Public/UCD/latest/ucd/DerivedCoreProperties.txt
const UNICODE_DEFAULT_IGNORABLE: [(char, char); 17] = [
    ('\u{ad}', '\u{ad}'),
    ('\u{34f}', '\u{34f}'),
    ('\u{61c}', '\u{61c}'),
    ('\u{115f}', '\u{1160}'),
    ('\u{17b4}', '\u{17b5}'),
    ('\u{180b}', '\u{180f}'),
    ('\u{200b}', '\u{200f}'),
    ('\u{202a}', '\u{202e}'),
    ('\u{2060}', '\u{206f}'),
    ('\u{3164}', '\u{3164}'),
    ('\u{fe00}', '\u{fe0f}'),
    ('\u{feff}', '\u{feff}'),
    ('\u{ffa0}', '\u{ffa0}'),
    ('\u{fff0}', '\u{fff8}'),
    ('\u{1bca0}', '\u{1bca3}'),
    ('\u{1d173}', '\u{1d17a}'),
    ('\u{e0000}', '\u{e0fff}'),
];
const INTERLINEAR_MARKS: (char, char) = ('\u{fff9}', '\u{fffb}');
const EMPTY_BRAILLE: char = '\u{2800}';

pub struct VisibleText {
    pub text: String,
    pub left_out: usize,
}

pub fn visible(text: &str, limit: usize) -> VisibleText {
    let mut shown = String::new();
    let mut length = 0;
    let mut rest = text.chars();
    while length < limit
        && let Some(character) = rest.next()
    {
        if is_hidden(character) {
            for part in character.escape_unicode() {
                shown.push(part);
                length += 1;
            }
        } else {
            shown.push(character);
            length += 1;
        }
    }
    VisibleText {
        text: shown,
        left_out: rest.count(),
    }
}

fn is_hidden(character: char) -> bool {
    if matches!(character, ' ' | '\n' | '\t') {
        return false;
    }
    character.is_control()
        || character.is_whitespace()
        || character == EMPTY_BRAILLE
        || UNICODE_DEFAULT_IGNORABLE
            .iter()
            .chain([&INTERLINEAR_MARKS])
            .any(|(first, last)| (*first..=*last).contains(&character))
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
            assert_eq!(visible(text, 100).text, shown);
        }
        for hidden in [
            '\u{85}',
            '\u{a0}',
            '\u{ad}',
            '\u{34f}',
            '\u{61c}',
            '\u{115f}',
            '\u{1160}',
            '\u{180e}',
            '\u{2003}',
            '\u{2028}',
            '\u{2066}',
            '\u{2800}',
            '\u{3000}',
            '\u{3164}',
            '\u{fe00}',
            '\u{fe0f}',
            '\u{feff}',
            '\u{ffa0}',
            '\u{fff9}',
            '\u{e0001}',
            '\u{e0100}',
            '\u{e01ef}',
        ] {
            let spelled_out = format!("\\u{{{:x}}}", u32::from(hidden));
            assert_eq!(visible(&hidden.to_string(), 100).text, spelled_out);
        }
    }

    #[test]
    fn long_text_says_how_much_is_left_out() {
        for (text, limit, shown, left_out) in [
            ("日本語", 3, "日本語", 0),
            ("日本語", 2, "日本", 1),
            ("\u{feff}ab", 2, "\\u{feff}", 2),
            ("", 2, "", 0),
        ] {
            let visible = visible(text, limit);
            assert_eq!((visible.text.as_str(), visible.left_out), (shown, left_out));
        }
    }
}

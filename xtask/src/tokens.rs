use crate::project_files::Syntax;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Comment,
    Literal,
    Code,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token<'a> {
    pub kind: Kind,
    pub text: &'a str,
    pub line: usize,
}

pub fn tokens(syntax: Syntax, source: &str) -> Vec<Token<'_>> {
    let first_token = match syntax {
        Syntax::Rust => first_rust_token,
        Syntax::Toml => first_toml_token,
        Syntax::Yaml => first_yaml_token,
        Syntax::Gitignore => first_gitignore_token,
    };
    let mut tokens = Vec::new();
    let mut rest = source;
    let mut line = 1;
    while !rest.is_empty() {
        let (kind, length) = first_token(rest);
        let (text, after) = rest.split_at(length);
        if !text.trim().is_empty() {
            tokens.push(Token { kind, text, line });
        }
        line += text.matches('\n').count();
        rest = after;
    }
    tokens
}

fn first_rust_token(source: &str) -> (Kind, usize) {
    if source.starts_with("//") {
        (Kind::Comment, line_length(source))
    } else if source.starts_with("/*") {
        (Kind::Comment, block_comment_length(source))
    } else if let Some(length) = raw_string_length(source)
        .or_else(|| string_length(source))
        .or_else(|| character_length(source))
    {
        (Kind::Literal, length)
    } else {
        (Kind::Code, word_length(source))
    }
}

fn first_toml_token(source: &str) -> (Kind, usize) {
    if source.starts_with('#') {
        (Kind::Comment, line_length(source))
    } else if let Some(length) = multiline_toml_string_length(source, "\"\"\"", true)
        .or_else(|| multiline_toml_string_length(source, "'''", false))
        .or_else(|| quoted_length(source, "\"", "\"", true))
        .or_else(|| quoted_length(source, "'", "'", false))
    {
        (Kind::Literal, length)
    } else {
        let end = source.find(['#', '"', '\'']).unwrap_or(source.len());
        (Kind::Code, end.max(1))
    }
}

fn first_yaml_token(source: &str) -> (Kind, usize) {
    let line = &source[..line_length(source)];
    if line.starts_with('#') {
        (Kind::Comment, line.len())
    } else if let Some(length) =
        quoted_length(line, "\"", "\"", true).or_else(|| quoted_length(line, "'", "'", false))
    {
        (Kind::Literal, length)
    } else if source.starts_with(['[', '{', ',']) {
        (Kind::Code, 1)
    } else {
        let end = source
            .find([' ', '\t', '\n'])
            .map_or(source.len(), |separator| separator + 1);
        (Kind::Code, end)
    }
}

fn first_gitignore_token(source: &str) -> (Kind, usize) {
    if source.starts_with('#') {
        (Kind::Comment, line_length(source))
    } else {
        let end = source
            .find('\n')
            .map_or(source.len(), |newline| newline + 1);
        (Kind::Code, end)
    }
}

fn line_length(source: &str) -> usize {
    source.find('\n').unwrap_or(source.len())
}

fn quoted_length(source: &str, opening: &str, closing: &str, escapes: bool) -> Option<usize> {
    let body = source.strip_prefix(opening)?;
    let mut position = 0;
    while position < body.len() {
        let rest = &body[position..];
        if rest.starts_with(closing) {
            return Some(opening.len() + position + closing.len());
        }
        let characters = if escapes && rest.starts_with('\\') {
            2
        } else {
            1
        };
        position += rest
            .chars()
            .take(characters)
            .map(char::len_utf8)
            .sum::<usize>();
    }
    None
}

fn multiline_toml_string_length(source: &str, quotes: &str, escapes: bool) -> Option<usize> {
    let length = quoted_length(source, quotes, quotes, escapes)?;
    let quotes_before_the_closing_ones = source[length..]
        .chars()
        .take(2)
        .take_while(|character| quotes.starts_with(*character))
        .count();
    Some(length + quotes_before_the_closing_ones)
}

fn block_comment_length(source: &str) -> usize {
    let mut depth = 0;
    let mut position = 0;
    while position < source.len() {
        let rest = &source[position..];
        if rest.starts_with("/*") {
            depth += 1;
            position += 2;
        } else if rest.starts_with("*/") {
            depth -= 1;
            position += 2;
            if depth == 0 {
                return position;
            }
        } else {
            position += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    source.len()
}

fn raw_string_length(source: &str) -> Option<usize> {
    let opening = &source[..=source.find('"')?];
    let hashes = ["br", "cr", "r"]
        .iter()
        .find_map(|prefix| opening.strip_prefix(prefix))?
        .strip_suffix('"')?;
    let closing = format!("\"{hashes}");
    hashes
        .chars()
        .all(|character| character == '#')
        .then(|| quoted_length(source, opening, &closing, false))?
}

fn string_length(source: &str) -> Option<usize> {
    ["b\"", "c\"", "\""]
        .iter()
        .find_map(|opening| quoted_length(source, opening, "\"", true))
}

fn character_length(source: &str) -> Option<usize> {
    let opening = ["b'", "'"]
        .into_iter()
        .find(|opening| source.starts_with(opening))?;
    let body = &source[opening.len()..];
    let first = body.chars().next()?;
    let is_literal = first == '\\' || body[first.len_utf8()..].starts_with('\'');
    is_literal.then(|| quoted_length(source, opening, "'", true))?
}

fn word_length(source: &str) -> usize {
    let word = source
        .find(|character: char| !character.is_alphanumeric() && character != '_')
        .unwrap_or(source.len());
    word.max(source.chars().next().map_or(0, char::len_utf8))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of_kind(source: &str, kind: Kind) -> Vec<&str> {
        tokens(Syntax::Rust, source)
            .into_iter()
            .filter(|token| token.kind == kind)
            .map(|token| token.text)
            .collect()
    }

    #[test]
    fn tokens_cover_everything_but_blank_space() {
        for source in [
            "",
            "'",
            "\"open",
            "r#\"open",
            "/* open /* nested */",
            "é 'é' \"é\" /*é*/ //é",
            "a\u{a0}b",
        ] {
            for syntax in [Syntax::Rust, Syntax::Toml, Syntax::Yaml, Syntax::Gitignore] {
                let joined: String = tokens(syntax, source)
                    .iter()
                    .map(|token| token.text)
                    .collect();
                let without_spaces = |text: &str| text.replace(char::is_whitespace, "");
                assert_eq!(without_spaces(&joined), without_spaces(source));
            }
        }
    }

    #[test]
    fn finds_every_kind_of_comment() {
        let source = "//! a\n/// b\nlet x = 1; // c\n/* d /* e */ f */ y";
        assert_eq!(
            of_kind(source, Kind::Comment),
            ["//! a", "/// b", "// c", "/* d /* e */ f */"]
        );
    }

    #[test]
    fn literals_can_hold_comment_markers() {
        for literal in [
            r#""// a""#,
            r#""\" // a""#,
            r##"r"// \""##,
            r###"r#"" // "#"###,
            r##"br"//""##,
            r#"b"//""#,
            r#"c"//""#,
            r"'\''",
            r"'\u{1F600}'",
            "'/'",
            "b'/'",
        ] {
            let source = format!("f({literal}) // z");
            assert_eq!(of_kind(&source, Kind::Literal), [literal]);
            assert_eq!(of_kind(&source, Kind::Comment), ["// z"]);
        }
    }

    #[test]
    fn lifetimes_and_raw_names_are_code() {
        let source = "fn r#in<'a, 'b>(x: &'a str, for_r: &'b str) {}";
        assert!(of_kind(source, Kind::Literal).is_empty());
    }

    #[test]
    fn lines_count_from_one() {
        let lines: Vec<usize> = tokens(Syntax::Rust, "a\n\"b\n\"\n// c")
            .into_iter()
            .filter(|token| token.kind == Kind::Comment)
            .map(|token| token.line)
            .collect();
        assert_eq!(lines, [4]);
    }
}

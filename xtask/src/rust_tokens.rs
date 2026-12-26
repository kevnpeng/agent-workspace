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

pub fn tokens(source: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut rest = source;
    let mut line = 1;
    while !rest.is_empty() {
        let (kind, length) = first_token(rest);
        let (text, after) = rest.split_at(length);
        tokens.push(Token { kind, text, line });
        line += text.matches('\n').count();
        rest = after;
    }
    tokens
}

fn first_token(source: &str) -> (Kind, usize) {
    if source.starts_with("//") {
        (Kind::Comment, source.find('\n').unwrap_or(source.len()))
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
    let prefixed = ["br", "cr", "r"]
        .iter()
        .find_map(|prefix| source.strip_prefix(prefix))?;
    let unhashed = prefixed.trim_start_matches('#');
    let body = unhashed.strip_prefix('"')?;
    let hashes = &prefixed[..prefixed.len() - unhashed.len()];
    let end = format!("\"{hashes}");
    let after = body
        .find(&end)
        .map_or("", |position| &body[position + end.len()..]);
    Some(source.len() - after.len())
}

fn string_length(source: &str) -> Option<usize> {
    let body = ["b\"", "c\"", "\""]
        .iter()
        .find_map(|start| source.strip_prefix(start))?;
    Some(source.len() - body.len() + escaped_length(body, '"'))
}

fn character_length(source: &str) -> Option<usize> {
    let body = ["b'", "'"]
        .iter()
        .find_map(|start| source.strip_prefix(start))?;
    let first = body.chars().next()?;
    let is_literal = first == '\\' || body[first.len_utf8()..].starts_with('\'');
    is_literal.then(|| source.len() - body.len() + escaped_length(body, '\''))
}

fn escaped_length(body: &str, end: char) -> usize {
    let mut characters = body.char_indices();
    while let Some((position, character)) = characters.next() {
        if character == '\\' {
            characters.next();
        } else if character == end {
            return position + end.len_utf8();
        }
    }
    body.len()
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
        tokens(source)
            .into_iter()
            .filter(|token| token.kind == kind)
            .map(|token| token.text)
            .collect()
    }

    #[test]
    fn tokens_cover_the_whole_source() {
        for source in [
            "",
            "'",
            "\"open",
            "r#\"open",
            "/* open /* nested */",
            "é 'é' \"é\" /*é*/ //é",
        ] {
            let joined: String = tokens(source).iter().map(|token| token.text).collect();
            assert_eq!(joined, source);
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
        let lines: Vec<usize> = tokens("a\n\"b\n\"\n// c")
            .into_iter()
            .filter(|token| token.kind == Kind::Comment)
            .map(|token| token.line)
            .collect();
        assert_eq!(lines, [4]);
    }
}

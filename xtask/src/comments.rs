use crate::{
    project_files::Syntax,
    rust_tokens::{self, Kind},
};

pub fn lines_with_comments(syntax: Syntax, source: &str) -> Vec<usize> {
    comments(syntax, source)
        .into_iter()
        .filter(|(_, comment)| !is_external_link(comment))
        .map(|(line, _)| line)
        .collect()
}

fn comments(syntax: Syntax, source: &str) -> Vec<(usize, &str)> {
    match syntax {
        Syntax::Rust => rust_tokens::tokens(source)
            .into_iter()
            .filter(|token| token.kind == Kind::Comment)
            .map(|token| (token.line, token.text))
            .collect(),
        Syntax::Toml => toml_comments(source),
        Syntax::Yaml => by_line(source, yaml_comment),
        Syntax::Gitignore => by_line(source, |line| line.starts_with('#').then_some(line)),
    }
}

fn is_external_link(comment: &str) -> bool {
    let body = comment
        .trim_start_matches(['/', '*', '!', '#'])
        .trim_end_matches(['*', '/'])
        .trim();
    ["https://", "http://"]
        .iter()
        .find_map(|scheme| body.strip_prefix(scheme))
        .is_some_and(|address| !address.is_empty() && !address.contains(char::is_whitespace))
}

fn by_line(source: &str, find: fn(&str) -> Option<&str>) -> Vec<(usize, &str)> {
    source
        .lines()
        .enumerate()
        .filter_map(|(index, line)| find(line).map(|comment| (index + 1, comment)))
        .collect()
}

fn yaml_comment(line: &str) -> Option<&str> {
    let mut quote = None;
    let mut previous = ' ';
    for (position, character) in line.char_indices() {
        match quote {
            Some(open) if character == open => quote = None,
            Some(_) => {}
            None if character == '#' && previous.is_whitespace() => return Some(&line[position..]),
            None if matches!(character, '"' | '\'') && !previous.is_alphanumeric() => {
                quote = Some(character);
            }
            None => {}
        }
        previous = character;
    }
    None
}

fn toml_comments(source: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let mut rest = source;
    while let Some(start) = rest.find(['#', '"', '\'']) {
        rest = &rest[start..];
        let length = if rest.starts_with('#') {
            let end = rest.find('\n').unwrap_or(rest.len());
            let line = source[..source.len() - rest.len()].matches('\n').count() + 1;
            found.push((line, &rest[..end]));
            end
        } else {
            toml_string_length(rest)
        };
        rest = &rest[length..];
    }
    found
}

fn toml_string_length(source: &str) -> usize {
    let (quotes, escapes) = [("\"\"\"", true), ("'''", false), ("\"", true), ("'", false)]
        .into_iter()
        .find(|(quotes, _)| source.starts_with(quotes))
        .expect("called at a quote");
    let mut position = quotes.len();
    while position < source.len() {
        let rest = &source[position..];
        if rest.starts_with(quotes) {
            return position + quotes.len();
        }
        let mut characters = rest.chars();
        let first = characters.next().map_or(0, char::len_utf8);
        let escaped = if escapes && rest.starts_with('\\') {
            characters.next().map_or(0, char::len_utf8)
        } else {
            0
        };
        position += first + escaped;
    }
    source.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_bare_link_is_allowed() {
        for (comment, allowed) in [
            ("// https://example.com/a#b", true),
            ("/// https://example.com", true),
            ("/* https://example.com/ */", true),
            ("# http://example.com", true),
            ("// See https://example.com", false),
            ("// https://example.com explains this", false),
            ("// https://", false),
            ("// TODO", false),
            ("//", false),
        ] {
            assert_eq!(is_external_link(comment), allowed, "{comment}");
        }
    }

    #[test]
    fn finds_comments_in_each_syntax() {
        for (syntax, source, expected) in [
            (Syntax::Rust, "a\n// b\n\"// c\"", vec![2]),
            (Syntax::Toml, "a = 1#b\n# c\nd = \"#\"", vec![1, 2]),
            (
                Syntax::Toml,
                "a = '\\' # b\nc = \"\"\"\n# d \\\"\"\"\" # e",
                vec![1, 3],
            ),
            (Syntax::Toml, "a = '''\n# b\n'''\n", vec![]),
            (
                Syntax::Yaml,
                "a: b # c\nd: 'e # f'\ng: h#i\n# j",
                vec![1, 4],
            ),
            (Syntax::Yaml, "a: don't # b", vec![1]),
            (Syntax::Gitignore, "# a\nb # c\n", vec![1]),
        ] {
            assert_eq!(lines_with_comments(syntax, source), expected, "{source}");
        }
    }
}

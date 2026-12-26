use crate::{
    project_files::Syntax,
    tokens::{self, Kind, Token},
};

pub fn lines_with_comments(syntax: Syntax, source: &str) -> Vec<usize> {
    let tokens = tokens::tokens(syntax, source);
    let comments = tokens
        .iter()
        .filter(|token| token.kind == Kind::Comment && !is_external_link(token.text))
        .map(|token| token.line);
    let doc_attributes = tokens
        .windows(4)
        .filter(|words| starts_doc_attribute(words))
        .map(|words| words[0].line);
    comments.chain(doc_attributes).collect()
}

fn starts_doc_attribute(words: &[Token<'_>]) -> bool {
    matches!(words, [bracket, name, equals, text]
        if bracket.text == "[" && name.text == "doc" && equals.text == "=" && text.kind == Kind::Literal)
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
            (
                Syntax::Rust,
                "a\n#[doc = \"b\"]\n#![doc=r#\"c\"#]",
                vec![2, 3],
            ),
            (
                Syntax::Rust,
                "#[doc(hidden)]\nlet doc = \"a\";\n[doc == \"a\"]",
                vec![],
            ),
            (Syntax::Toml, "a = 1#b\n# c\nd = \"#\"", vec![1, 2]),
            (
                Syntax::Toml,
                "a = '\\' # b\nc = \"\"\"\n# d \\\"\"\"\" # e",
                vec![1, 3],
            ),
            (Syntax::Toml, "a = '''\n# b\n'''\n", vec![]),
            (
                Syntax::Toml,
                "a = \"\"\"b \"c\"\"\"\"\n# d\ne = \"# f\"",
                vec![2],
            ),
            (Syntax::Toml, "a = \"\" # b", vec![1]),
            (
                Syntax::Yaml,
                "a: b # c\nd: 'e # f'\ng: h#i\n# j",
                vec![1, 4],
            ),
            (Syntax::Yaml, "a: don't # b", vec![1]),
            (Syntax::Yaml, "a: \"\\\"\" # b", vec![1]),
            (Syntax::Yaml, "a: 'b''s # c' # d", vec![1]),
            (Syntax::Yaml, "a: [\"b # c\"]", vec![]),
            (Syntax::Yaml, "a: b 'n c # d\ne: 'f' # g", vec![1, 2]),
            (Syntax::Yaml, "a: b \"c # d", vec![1]),
            (Syntax::Gitignore, "# a\nb # c\n", vec![1]),
        ] {
            assert_eq!(lines_with_comments(syntax, source), expected, "{source}");
        }
    }
}

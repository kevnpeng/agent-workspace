use crate::{project_files::Syntax, tokens};
use std::path::Path;

const PROVIDER_NAMES: [&str; 8] = [
    "agy",
    "anthropic",
    "antigravity",
    "chatgpt",
    "claude",
    "codex",
    "gemini",
    "openai",
];

pub fn applies_to(path: &Path) -> bool {
    let folders: Vec<_> = path.iter().filter_map(|folder| folder.to_str()).collect();
    matches!(folders[..], ["crates", name, "src", ..] if name != "providers")
}

pub fn lines_naming_a_provider(rust_source: &str) -> Vec<(usize, &'static str)> {
    tokens::tokens(Syntax::Rust, rust_source)
        .into_iter()
        .flat_map(|token| {
            let text = token.text.to_ascii_lowercase();
            PROVIDER_NAMES
                .into_iter()
                .filter(move |name| text.contains(name))
                .map(move |name| (token.line, name))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_to_the_app_but_not_to_its_tests_or_the_adapters() {
        for (path, expected) in [
            ("crates/app/src/main.rs", true),
            ("crates/agent-core/src/git/status.rs", true),
            ("crates/providers/src/claude/mod.rs", false),
            ("crates/app/tests/end_to_end/driver.rs", false),
            ("xtask/src/provider_names.rs", false),
        ] {
            assert_eq!(applies_to(Path::new(path)), expected, "{path}");
        }
    }

    #[test]
    fn finds_names_in_code_and_text() {
        let source = "match provider {\n  Provider::ClaudeCode => \"Reply to Gemini\",\n}\nlet agent = \"agent\";";
        assert_eq!(
            lines_naming_a_provider(source),
            [(2, "claude"), (2, "gemini")]
        );
    }
}

use crate::{
    project_files::Syntax,
    tokens::{self, Kind},
};
use std::path::Path;

const VAGUE_NAMES: [&str; 4] = ["utils", "helpers", "common", "misc"];

pub fn vague_path_name(path: &Path) -> Option<&str> {
    path.iter()
        .filter_map(|component| component.to_str())
        .find(|component| component.split('.').next().is_some_and(is_vague))
}

pub fn vague_modules(rust_source: &str) -> Vec<(usize, &str)> {
    let words: Vec<_> = tokens::tokens(Syntax::Rust, rust_source)
        .into_iter()
        .filter(|token| token.kind == Kind::Code && !token.text.trim().is_empty())
        .collect();
    words
        .windows(2)
        .filter(|pair| pair[0].text == "mod" && is_vague(pair[1].text))
        .map(|pair| (pair[1].line, pair[1].text))
        .collect()
}

fn is_vague(name: &str) -> bool {
    VAGUE_NAMES
        .iter()
        .any(|vague| name.eq_ignore_ascii_case(vague))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_vague_files_and_folders() {
        for (path, expected) in [
            ("crates/app/src/utils.rs", Some("utils.rs")),
            ("crates/app/src/Common/list.rs", Some("Common")),
            ("tests/helpers.test.rs", Some("helpers.test.rs")),
            ("crates/app/src/common_prefix.rs", None),
        ] {
            assert_eq!(vague_path_name(Path::new(path)), expected, "{path}");
        }
    }

    #[test]
    fn finds_vague_modules() {
        let source = "pub(crate) mod\n  misc { }\nmod list;\nlet x = \"mod utils\"; // mod common";
        assert_eq!(vague_modules(source), [(2, "misc")]);
    }
}

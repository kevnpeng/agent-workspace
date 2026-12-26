use crate::{
    project_files::Syntax,
    tokens::{self, Kind},
};
use std::path::Path;

const VAGUE_NAMES: [&str; 6] = ["util", "utils", "helper", "helpers", "common", "misc"];

pub fn vague_path_name(path: &Path) -> Option<&str> {
    path.iter()
        .filter_map(|component| component.to_str())
        .find(|component| component.split('.').next().is_some_and(is_vague))
}

pub fn vague_modules(rust_source: &str) -> Vec<(usize, &str)> {
    let words: Vec<_> = tokens::tokens(Syntax::Rust, rust_source)
        .into_iter()
        .filter(|token| token.kind == Kind::Code)
        .collect();
    words
        .windows(2)
        .filter(|pair| pair[0].text == "mod" && is_vague(pair[1].text))
        .map(|pair| (pair[1].line, pair[1].text))
        .collect()
}

fn is_vague(name: &str) -> bool {
    let last_word = name.rsplit(['_', '-']).next().unwrap_or(name);
    VAGUE_NAMES
        .iter()
        .any(|vague| last_word.eq_ignore_ascii_case(vague))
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
            ("crates/app/src/helper.rs", Some("helper.rs")),
            ("crates/app/src/string_utils.rs", Some("string_utils.rs")),
            ("crates/test-util/src/lib.rs", Some("test-util")),
            ("crates/app/src/common_prefix.rs", None),
            ("crates/app/src/utilities.rs", None),
        ] {
            assert_eq!(vague_path_name(Path::new(path)), expected, "{path}");
        }
    }

    #[test]
    fn finds_vague_modules() {
        let source = "pub(crate) mod\n  misc { }\nmod list;\nmod test_util;\nlet x = \"mod utils\"; // mod common";
        assert_eq!(vague_modules(source), [(2, "misc"), (4, "test_util")]);
    }
}

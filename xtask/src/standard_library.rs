use crate::{project_files::Syntax, tokens, tokens::Kind};
use std::path::Path;

const SESSION_MODEL: &str = "crates/session-model/src";
const BAN: &str = "#![no_std]";

pub fn is_banned_in(path: &Path) -> bool {
    path.starts_with(SESSION_MODEL)
}

pub fn ways_in(path: &Path, rust_source: &str) -> Vec<(usize, String)> {
    let is_crate_root = path == Path::new(SESSION_MODEL).join("lib.rs");
    let missing_ban = (is_crate_root && rust_source.lines().next() != Some(BAN)).then(|| {
        (
            1,
            format!("start with `{BAN}`, so files, the network and processes are out of reach"),
        )
    });
    let uses = tokens::tokens(Syntax::Rust, rust_source)
        .into_iter()
        .filter(|token| token.kind == Kind::Code && token.text == "std")
        .map(|token| {
            (
                token.line,
                "use `alloc` or `core`. This crate can't use `std`".into(),
            )
        });
    missing_ban.into_iter().chain(uses).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(path: &str, source: &str) -> Vec<usize> {
        let path = Path::new(path);
        assert!(is_banned_in(path), "{path:?}");
        ways_in(path, source)
            .into_iter()
            .map(|(line, _)| line)
            .collect()
    }

    #[test]
    fn the_crate_root_has_to_ban_it() {
        let root = "crates/session-model/src/lib.rs";
        assert_eq!(lines(root, "#![no_std]\n\nextern crate alloc;\n"), []);
        assert_eq!(lines(root, "mod session;\n"), [1]);
        assert_eq!(lines(root, "#![cfg_attr(test, no_std)]\n"), [1]);
    }

    #[test]
    fn no_file_can_bring_it_back() {
        for (source, expected) in [
            ("use core::mem;\nconst NAME: &str = \"std\";\n", &[][..]),
            ("\nextern crate std;\n", &[2]),
            ("extern crate r#std;\n", &[1]),
            ("bring_in!(std);\n", &[1]),
            ("fn main() {\n    std::fs::read(\"a\");\n}\n", &[2]),
        ] {
            for file in ["session.rs", "bin/other.rs"] {
                let path = format!("crates/session-model/src/{file}");
                assert_eq!(lines(&path, source), expected, "{source}");
            }
        }
    }

    #[test]
    fn other_code_can_use_it() {
        for path in [
            "crates/providers/src/lib.rs",
            "crates/session-model/tests/entries_show_what_happened_in_order.rs",
        ] {
            assert!(!is_banned_in(Path::new(path)), "{path}");
        }
    }
}

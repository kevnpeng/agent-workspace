use std::{ffi::OsStr, path::Path};

const INHERITED_LINTS: &str = "\n[lints]\nworkspace = true\n";

pub fn missing_text<'a>(path: &Path, contents: &str, shared_limits: &'a str) -> Option<&'a str> {
    let required = match path.file_name().and_then(OsStr::to_str) {
        Some("Cargo.toml") if path != Path::new("Cargo.toml") => INHERITED_LINTS,
        Some("clippy.toml" | ".clippy.toml") => shared_limits,
        Some(_) | None => return None,
    };
    let ends_with_newline = format!("{contents}\n");
    (!ends_with_newline.contains(required)).then_some(required)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crates_cannot_loosen_the_shared_lints() {
        for (path, contents, applies) in [
            (
                "crates/app/Cargo.toml",
                "[package]\n\n[lints]\nworkspace = true\n",
                true,
            ),
            ("crates/app/Cargo.toml", "[package]\n", false),
            ("crates/app/Cargo.toml", "[package]\n\n[lints]\n", false),
            (
                "crates/app/Cargo.toml",
                "[package]\n\n[lints.clippy]\nall = \"warn\"\n",
                false,
            ),
            (
                "crates/app/Cargo.toml",
                "[lints]\n\n[dependencies.a]\nworkspace = true\n",
                false,
            ),
            (
                "crates/app/Cargo.toml",
                "[package]\n\n[lints]\nworkspace = true",
                true,
            ),
            ("Cargo.toml", "[workspace]\n", true),
            (
                "crates/app/clippy.toml",
                "max-struct-bools = 1\nmsrv = \"1.90\"\n",
                true,
            ),
            ("crates/app/clippy.toml", "max-struct-bools = 10\n", false),
            ("crates/app/.clippy.toml", "", false),
            ("crates/app/src/lib.rs", "", true),
        ] {
            let missing = missing_text(Path::new(path), contents, "max-struct-bools = 1\n");
            assert_eq!(missing.is_none(), applies, "{path}: {contents}");
        }
    }
}

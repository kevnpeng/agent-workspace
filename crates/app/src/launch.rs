use std::{ffi::OsString, path::PathBuf};

pub fn folder(arguments: impl IntoIterator<Item = OsString>) -> Result<Option<PathBuf>, String> {
    let mut arguments = arguments.into_iter();
    let Some(folder) = arguments.next().map(PathBuf::from) else {
        return Ok(None);
    };
    if arguments.next().is_some() {
        return Err("Open one folder at a time.".into());
    }
    let full_path = folder
        .canonicalize()
        .map_err(|error| format!("Couldn't open {}: {error}", folder.display()))?;
    if full_path.is_dir() {
        Ok(Some(full_path))
    } else {
        Err(format!("{} isn't a folder.", folder.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    fn opened(arguments: &[&str]) -> Result<Option<PathBuf>, String> {
        folder(arguments.iter().map(OsString::from))
    }

    #[test]
    fn no_folder_is_needed() {
        assert_eq!(opened(&[]), Ok(None));
    }

    #[test]
    fn a_relative_folder_keeps_its_own_name() {
        let current = env::current_dir().and_then(|folder| folder.canonicalize());
        assert_eq!(opened(&["."]), Ok(current.ok()));
    }

    #[test]
    fn anything_but_one_folder_is_refused() {
        for arguments in [&["missing"][..], &["Cargo.toml"], &["src", "tests"], &[""]] {
            assert!(opened(arguments).is_err(), "{arguments:?}");
        }
    }
}

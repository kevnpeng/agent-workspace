use crate::git::GitError;
use platform::folder;
use std::{fs, io, path::Path, process::Command};

const NAMES_WHAT_TO_COPY: &str = ".worktreeinclude";
const WITHOUT_ONE: &[u8] = b".env\n.env.*\n!.env/\n!.env.*/\n";
const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";

pub struct Patterns {
    pub contents: Vec<u8>,
    pub all: Vec<Pattern>,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pattern(Vec<u8>);

impl Patterns {
    pub fn of(project: &Path) -> Result<Self, GitError> {
        let contents = match read(&project.join(NAMES_WHAT_TO_COPY)) {
            Ok(contents) => contents,
            Err(error) if error.kind() == io::ErrorKind::NotFound => WITHOUT_ONE.to_vec(),
            Err(error) => return Err(GitError::WorktreeInclude(error)),
        };
        let all = contents
            .strip_prefix(BYTE_ORDER_MARK)
            .unwrap_or(&contents)
            .split(|byte| *byte == b'\n')
            .map(|line| without_trailing_spaces(line.strip_suffix(b"\r").unwrap_or(line)))
            .filter(|line| !line.is_empty() && !line.starts_with(b"#"))
            .map(|line| Pattern(line.to_vec()))
            .collect();
        Ok(Self { contents, all })
    }

    pub fn reaching_into(&self, ignored: &Path) -> Vec<Pattern> {
        let is_kept = |pattern: &&Pattern| pattern.is_negated() || pattern.reaches_into(ignored);
        let kept: Vec<Pattern> = self.all.iter().filter(is_kept).cloned().collect();
        if kept.iter().all(Pattern::is_negated) {
            return Vec::new();
        }
        kept
    }
}

impl Pattern {
    pub fn give(&self, git: &mut Command) {
        git.arg("--exclude").arg(folder::from_bytes(self.0.clone()));
    }

    fn is_negated(&self) -> bool {
        self.0.starts_with(b"!")
    }

    fn reaches_into(&self, ignored: &Path) -> bool {
        let pattern = self.0.strip_suffix(b"/").unwrap_or(&self.0);
        let pattern = pattern.strip_prefix(b"/").unwrap_or(pattern);
        let folders: Vec<&[u8]> = names(folder::to_bytes(ignored)).collect();
        match pattern.strip_prefix(b"**/") {
            Some(anywhere) => names(anywhere)
                .next()
                .is_some_and(|first| folders.iter().any(|folder| is_exactly(first, folder))),
            None => leads_into(pattern, &folders),
        }
    }
}

fn leads_into(pattern: &[u8], folders: &[&[u8]]) -> bool {
    let has_several_names = pattern.contains(&b'/');
    let starts_with_a_name = !names(pattern).next().is_some_and(has_wildcard);
    has_several_names
        && starts_with_a_name
        && names(pattern)
            .take_while(|name| *name != b"**")
            .zip(folders)
            .all(|(name, folder)| has_wildcard(name) || is_exactly(name, folder))
}

fn is_exactly(name: &[u8], folder: &[u8]) -> bool {
    let name: Vec<u8> = name.iter().copied().filter(|byte| *byte != b'\\').collect();
    name.eq_ignore_ascii_case(folder)
}

fn has_wildcard(name: &[u8]) -> bool {
    name.iter().any(|byte| b"*?[".contains(byte))
}

fn names(path: &[u8]) -> impl Iterator<Item = &[u8]> {
    path.split(|byte| *byte == b'/')
}

fn read(file: &Path) -> io::Result<Vec<u8>> {
    if !fs::metadata(file)?.is_file() {
        return Err(io::Error::other("it isn't a file"));
    }
    fs::read(file)
}

fn without_trailing_spaces(mut line: &[u8]) -> &[u8] {
    while let Some(shorter) = line.strip_suffix(b" ")
        && !shorter.ends_with(b"\\")
    {
        line = shorter;
    }
    line
}

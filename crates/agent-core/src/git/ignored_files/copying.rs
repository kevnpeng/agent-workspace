use super::{
    listing::{Listing, paths},
    not_copied::{NotCopied, Reason},
    wanted::Wanted,
};
use crate::git::{
    GitError, Stop,
    command::{ask_until_stopped, git},
};
use platform::folder;
use std::{
    collections::HashSet,
    fs::{self, DirBuilder, File},
    io::{self, Read},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, symlink},
    path::{Component, Path, PathBuf},
};

const BETWEEN_LOOKS: u64 = 8 * 1024 * 1024;
const PERMISSIONS: u32 = 0o777;
const OPEN_TO_ITS_OWNER: u32 = 0o700;
const SUBMODULE: &[u8] = b"160000 ";

enum Place {
    Free,
    HasAFile,
    HasSomethingElse,
}

pub fn copy_all(
    wanted: Wanted,
    project: &Path,
    worktree: &Path,
    stop: &Stop,
) -> Result<NotCopied, GitError> {
    let mut not_copied = NotCopied::default();
    for repository in wanted.repositories {
        not_copied.add(repository, Reason::IsARepository);
    }
    if wanted.files.is_empty() {
        return Ok(not_copied);
    }
    let submodules = submodules(worktree, stop)?;
    let mut free = Listing::default();
    for file in wanted.files {
        match place(&file, worktree, &submodules) {
            Ok(Place::Free) => free.files.push(file),
            Ok(Place::HasAFile) => {}
            Ok(Place::HasSomethingElse) => not_copied.add(file, Reason::IsSomethingElse),
            Err(error) => not_copied.add(file, Reason::Failed(error)),
        }
    }
    let stays_ignored = free.ignored_by(&mut git(worktree), stop)?;
    let (to_copy, exposed): (Vec<_>, Vec<_>) = free
        .files
        .into_iter()
        .partition(|file| stays_ignored.contains(file));
    for file in exposed {
        not_copied.add(file, Reason::WouldNotBeIgnored);
    }
    let mut copied = Vec::new();
    for file in to_copy {
        let copy = copy(&file, project, worktree, stop);
        if stop.is_asked() {
            return Err(GitError::Stopped);
        }
        match copy {
            Ok(()) => copied.push(file),
            Err(_) if is_gone(&project.join(&file)) => {}
            Err(reason) => not_copied.add(file, reason),
        }
    }
    for file in copied {
        if is_broken(&worktree.join(&file)) && !is_broken(&project.join(&file)) {
            not_copied.add(file, Reason::LinksToSomethingNotCopied);
        }
    }
    Ok(not_copied)
}

fn copy(file: &Path, project: &Path, worktree: &Path, stop: &Stop) -> Result<(), Reason> {
    let from = project.join(file);
    let to = worktree.join(file);
    let details = fs::symlink_metadata(&from)?;
    if details.is_symlink() {
        let target = fs::read_link(&from)?;
        if !stays_inside(file, &target) {
            return Err(Reason::LinksOutOfTheWorktree);
        }
        make_folders(file, project, worktree)?;
        symlink(target, to)?;
    } else if details.is_file() {
        let mut source = File::open(&from)?;
        make_folders(file, project, worktree)?;
        write(&mut source, &to, details.mode() & PERMISSIONS, stop)?;
    } else {
        return Err(io::Error::other("it isn't a file").into());
    }
    Ok(())
}

fn submodules(worktree: &Path, stop: &Stop) -> Result<HashSet<PathBuf>, GitError> {
    let tracked = ask_until_stopped(git(worktree).args(["ls-files", "-z", "--stage"]), stop)?;
    let submodules = paths(&tracked.output).filter(|entry| entry.starts_with(SUBMODULE));
    let submodules = submodules.filter_map(|entry| entry.splitn(2, |byte| *byte == b'\t').nth(1));
    Ok(submodules
        .map(|path| folder::from_bytes(path.to_vec()))
        .collect())
}

fn place(file: &Path, worktree: &Path, submodules: &HashSet<PathBuf>) -> io::Result<Place> {
    let mut path = PathBuf::new();
    for name in file.parent().into_iter().flat_map(Path::components) {
        path.push(name);
        match look(&worktree.join(&path))? {
            None => return Ok(Place::Free),
            Some(details) if details.is_dir() && !submodules.contains(&path) => {}
            Some(_) => return Ok(Place::HasSomethingElse),
        }
    }
    Ok(match look(&worktree.join(file))? {
        None => Place::Free,
        Some(details) if details.is_dir() => Place::HasSomethingElse,
        Some(_) => Place::HasAFile,
    })
}

fn look(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(details) => Ok(Some(details)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn is_gone(file: &Path) -> bool {
    matches!(look(file), Ok(None))
}

fn is_broken(file: &Path) -> bool {
    fs::metadata(file).is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
}

fn stays_inside(link: &Path, target: &Path) -> bool {
    let above = target
        .components()
        .take_while(|step| *step == Component::ParentDir)
        .count();
    let depth = link.components().count() - 1;
    above <= depth
        && target
            .components()
            .skip(above)
            .all(|step| matches!(step, Component::Normal(_) | Component::CurDir))
}

fn make_folders(file: &Path, project: &Path, worktree: &Path) -> io::Result<()> {
    let mut folder = PathBuf::new();
    for name in file.parent().into_iter().flat_map(Path::components) {
        folder.push(name);
        let made = worktree.join(&folder);
        if look(&made)?.is_some_and(|details| details.is_dir()) {
            continue;
        }
        let permissions = fs::metadata(project.join(&folder))?.mode() & PERMISSIONS;
        DirBuilder::new()
            .mode(permissions | OPEN_TO_ITS_OWNER)
            .create(made)?;
    }
    Ok(())
}

fn write(source: &mut File, to: &Path, permissions: u32, stop: &Stop) -> io::Result<()> {
    let mut copy = File::options()
        .write(true)
        .create_new(true)
        .mode(permissions)
        .open(to)?;
    let mut fill = || -> io::Result<()> {
        while !stop.is_asked() && io::copy(&mut source.take(BETWEEN_LOOKS), &mut copy)? > 0 {}
        Ok(())
    };
    let filled = fill();
    if filled.is_err() {
        fs::remove_file(to).ok();
    }
    filled
}

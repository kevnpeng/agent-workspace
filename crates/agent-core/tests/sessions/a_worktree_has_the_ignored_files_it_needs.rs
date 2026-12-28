use crate::folder::{
    Folder, SECRET, add_hook, begin, copied, everything_in, finish, git, project, send_again,
    set_permissions, stop_once, write_file,
};
use std::{
    fs::{self, File},
    os::unix::fs::PermissionsExt,
    path::Path,
};

const LARGE: u64 = 4 * 1024 * 1024 * 1024;

#[test]
fn env_files_are_copied_without_being_asked_for() {
    let folder = project("default", ".env\n.env.*\n*.log\nnode_modules\n.venv\n");
    for file in [
        ".env",
        ".env.local",
        "apps/web/.env",
        "server.log",
        "node_modules/left-pad/.env",
        ".venv/.env",
        "tools/.env/bin/python",
        "tools/.env.d/.env",
    ] {
        write_file(&folder.project().join(file), SECRET);
    }
    write_file(&folder.project().join(".env.unignored/notes"), "");
    let before = everything_in(&folder.project());

    let session = begin(&folder);
    assert_eq!(copied(&session), [".env", ".env.local", "apps/web/.env"]);
    let contents = fs::read_to_string(session.worktree().folder.join("apps/web/.env"));
    assert_eq!(contents.expect("it was copied"), SECRET);
    assert_eq!(session.problems().count(), 0);
    assert_eq!(everything_in(&folder.project()), before);
}

#[test]
fn a_worktreeinclude_file_says_what_to_copy_instead() {
    let folder = project(
        "include",
        ".env*\n*.key\n*.pem\nvendor/\ncache/\n.tools/\nbuild/\ncertificates/\n",
    );
    let include = "# Comment\r\n\n*.key  \n!old.key\n/vendor/**/config.json\nbuild/\n/**/.tools/skills/*.md\nCertificates/dev/*.key\n*.ts\n*.pem\n!certs/*.pem\n";
    write_file(&folder.project().join(".worktreeinclude"), include);
    let odd = "a \"b\"\n[c]*\\ü.key";
    for file in [
        ".env",
        odd,
        ":(top)x.key",
        "deep/down/deliver.key",
        "deep/old.key",
        "vendor/a/b/config.json",
        "vendor/a/b/other.json",
        "vendor/a/hidden.key",
        "cache/hidden.key",
        "cache/config.json",
        "apps/.tools/skills/ship.md",
        "apps/.tools/skills/ship.txt",
        "build/out/ferry",
        "certificates/dev/ferry.key",
        "certificates/ferry.key",
        "not-ignored.ts",
        "certs/one.pem",
        "two.pem",
    ] {
        write_file(&folder.project().join(file), SECRET);
    }

    let session = begin(&folder);
    let mut expected = [
        odd,
        ":(top)x.key",
        "apps/.tools/skills/ship.md",
        "build/out/ferry",
        "certificates/dev/ferry.key",
        "deep/down/deliver.key",
        "two.pem",
        "vendor/a/b/config.json",
    ];
    expected.sort_unstable();
    assert_eq!(copied(&session), expected);
    assert_eq!(session.problems().count(), 0);
}

#[test]
fn an_empty_worktreeinclude_file_copies_nothing() {
    let folder = project("empty-include", ".env\n");
    write_file(&folder.project().join(".worktreeinclude"), "");
    write_file(&folder.project().join(".env"), SECRET);
    let session = begin(&folder);
    assert!(copied(&session).is_empty());
    assert_eq!(session.problems().count(), 0);
}

#[test]
fn permissions_are_kept() {
    let folder = project("permissions", "*.key\n.env\nsecrets/\n");
    let project = folder.project();
    write_file(&project.join(".worktreeinclude"), "secrets/\n.env\n");
    for (file, permissions) in [
        (".env", 0o600),
        ("secrets/read-only", 0o400),
        ("secrets/run", 0o700),
    ] {
        write_file(&project.join(file), SECRET);
        set_permissions(&project.join(file), permissions);
    }
    set_permissions(&project.join("secrets"), 0o700);

    let session = begin(&folder);
    let worktree = &session.worktree().folder;
    let permissions = [".env", "secrets", "secrets/read-only", "secrets/run"].map(|file| {
        let details = fs::metadata(worktree.join(file)).expect("it was copied");
        details.permissions().mode() & 0o777
    });
    assert_eq!(permissions, [0o600, 0o700, 0o400, 0o700]);
}

#[test]
fn a_file_already_in_the_worktree_is_left_alone() {
    let folder = project("already-there", ".env\n.env.*\n");
    let project = folder.project();
    write_file(&project.join(".env"), SECRET);
    write_file(&project.join(".env.local"), SECRET);
    let hook = "#!/bin/sh\necho from the hook > .env\n";
    add_hook(&project, "post-checkout", hook);

    let session = begin(&folder);
    let worktree = &session.worktree().folder;
    let kept = fs::read_to_string(worktree.join(".env")).expect("the hook wrote it");
    assert_eq!(kept, "from the hook\n");
    assert!(worktree.join(".env.local").exists());
    assert_eq!(session.problems().count(), 0);
}

#[test]
fn a_project_without_a_checkout_has_nothing_to_copy() {
    let folder = Folder::new("bare");
    git(folder.path(), "clone --quiet --bare ferry-api bare");
    fs::remove_dir_all(folder.project()).expect("the project is ours");
    let bare = folder.path().join("bare");
    let add = format!("worktree add --quiet {}", folder.project().display());
    git(&bare, &add);
    git(&bare, "remote remove origin");

    let session = begin(&folder);
    let problems: Vec<_> = session.problems().collect();
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn stopping_a_long_copy_starts_it_again_next_time() {
    let folder = project("long-copy", ".env\n");
    let source = folder.project().join(".env");
    let large = File::create(&source).expect("the project is writable");
    large.set_len(LARGE).expect("it takes no space");

    let is_copying = |worktree: &Path| worktree.join(".env").exists();
    let mut session = stop_once(is_copying, &folder);
    let copy = session.worktree().folder.join(".env");
    let half = fs::metadata(&copy).expect("it was started").len();
    assert!(half < LARGE, "{half}");

    write_file(&source, SECRET);
    let preparation = send_again("Say hello", &mut session);
    finish(&mut session, preparation);
    let contents = fs::read_to_string(copy).expect("it was copied");
    assert_eq!(contents, SECRET);
}

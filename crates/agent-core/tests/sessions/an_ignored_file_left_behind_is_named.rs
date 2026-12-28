use crate::folder::{
    Folder, SECRET, add_hook, begin, commit, copied, everything_in, git, give_it_a_remote, link,
    only_notice, project, set_permissions, write_file,
};
use std::{fs, path::Path};

#[test]
fn links_are_copied_only_when_they_stay_in_the_project() {
    let folder = project("links", ".env\n.env.*\n");
    let project = folder.project();
    let outside = folder.path().join("outside");
    write_file(&outside, SECRET);
    write_file(&project.join(".env"), SECRET);
    fs::create_dir_all(project.join("apps/web")).expect("the project is writable");
    link("../../.env", &project.join("apps/web/.env"));
    link("../../../outside", &project.join("apps/web/.env.up"));
    link(&outside, &project.join(".env.absolute"));

    let session = begin(&folder);
    assert_eq!(copied(&session), [".env", "apps/web/.env"]);
    let copy = session.worktree().folder.join("apps/web/.env");
    let target = fs::read_link(copy).expect("it is a link");
    assert_eq!(target, Path::new("../../.env"));
    let notice = only_notice(&session);
    assert!(
        notice.contains(".env.absolute: it's a link that leads outside"),
        "{notice}"
    );
    assert!(
        notice.contains("apps/web/.env.up: it's a link that leads outside"),
        "{notice}"
    );
}

#[test]
fn nothing_is_written_through_a_link_on_the_branch() {
    let folder = Folder::new("linked-folder");
    let upstream = give_it_a_remote(&folder);
    let outside = folder.path().join("outside");
    fs::create_dir_all(&outside).expect("the folder is ours");
    commit(&upstream, ".gitignore", ".env\n");
    link(&outside, &upstream.join("config"));
    git(&upstream, "add config");
    git(&upstream, "commit --quiet -m link");
    write_file(&folder.project().join(".git/info/exclude"), ".env\n");
    write_file(&folder.project().join("config/.env"), SECRET);
    write_file(&folder.project().join(".env"), SECRET);

    let session = begin(&folder);
    assert_eq!(everything_in(&outside).len(), 0);
    assert!(session.worktree().folder.join(".env").exists());
    let notice = only_notice(&session);
    assert!(
        notice.contains("config/.env: the session's branch has something else"),
        "{notice}"
    );
}

#[test]
fn a_file_the_branch_does_not_ignore_is_not_copied() {
    let folder = Folder::new("not-ignored");
    give_it_a_remote(&folder);
    write_file(&folder.project().join(".gitignore"), ".env\n");
    write_file(&folder.project().join(".env"), SECRET);

    let session = begin(&folder);
    assert_eq!(git(&session.worktree().folder, "status --porcelain"), "");
    let notice = only_notice(&session);
    assert!(
        notice.contains(".env: the session's branch doesn't"),
        "{notice}"
    );
    assert!(!notice.contains(SECRET), "{notice}");
}

#[test]
fn what_could_not_be_copied_is_named() {
    let folder = project("unreadable", ".env\n.env.*\nclones/\n");
    let project = folder.project();
    write_file(&project.join(".worktreeinclude"), ".env\n.env.*\nclones/\n");
    for file in [".env", ".env.a", ".env.b\nc", ".env.d", ".env.e"] {
        write_file(&project.join(file), SECRET);
        if file != ".env" {
            set_permissions(&project.join(file), 0o000);
        }
    }
    let clone = format!("clone --quiet . {}", project.join("clones/ferry").display());
    git(&project, &clone);

    let session = begin(&folder);
    assert_eq!(copied(&session), [".env"]);
    let notice = only_notice(&session);
    assert!(
        notice.contains("clones/ferry: it's another repository"),
        "{notice}"
    );
    assert!(
        notice.contains(".env.a: Marimba isn't allowed to copy it\n.env.b\u{fffd}c: "),
        "{notice}"
    );
    assert!(notice.starts_with("5 ignored files weren't"), "{notice}");
    assert!(notice.contains("\nand 2 more\nCopy them"), "{notice}");
}

#[test]
fn a_worktreeinclude_file_that_cannot_be_read_does_not_stop_the_session() {
    let folder = project("bad-include", ".env\n");
    fs::create_dir(folder.project().join(".worktreeinclude")).expect("the project is writable");
    write_file(&folder.project().join(".env"), SECRET);
    let session = begin(&folder);
    assert!(copied(&session).is_empty());
    let notice = only_notice(&session);
    assert!(notice.contains(".worktreeinclude"), "{notice}");
}

#[test]
fn a_copied_link_that_leads_nowhere_is_named() {
    let folder = project("broken-link", ".env\nsecrets/\n");
    let project = folder.project();
    write_file(&project.join("secrets/dev.env"), SECRET);
    link("secrets/dev.env", &project.join(".env"));

    let session = begin(&folder);
    let notice = only_notice(&session);
    assert!(notice.starts_with("1 ignored file wasn't"), "{notice}");
    assert!(notice.contains(".env: it links to"), "{notice}");
}

#[test]
fn a_link_cannot_leave_through_another() {
    let folder = project("chained-links", ".env.*\n");
    let project = folder.project();
    link(".", &project.join(".env.here"));
    link(".env.here/../../outside", &project.join(".env.out"));

    let session = begin(&folder);
    assert_eq!(copied(&session), [".env.here"]);
    let notice = only_notice(&session);
    assert!(
        notice.contains(".env.out: it's a link that leads outside"),
        "{notice}"
    );
}

#[test]
fn a_submodule_does_not_stop_other_files() {
    let folder = Folder::new("submodule");
    let upstream = give_it_a_remote(&folder);
    let id = git(&upstream, "rev-parse HEAD");
    commit(&upstream, ".gitignore", ".env\n");
    let add = format!("update-index --add --cacheinfo 160000,{id},vendor/ferry");
    git(&upstream, &add);
    git(&upstream, "commit --quiet -m submodule");
    write_file(&folder.project().join(".git/info/exclude"), ".env\n");
    write_file(&folder.project().join("vendor/ferry/.env"), SECRET);
    write_file(&folder.project().join(".env"), SECRET);

    let session = begin(&folder);
    assert_eq!(copied(&session), [".env"]);
    let notice = only_notice(&session);
    assert!(
        notice.contains("vendor/ferry/.env: the session's"),
        "{notice}"
    );
}

#[test]
fn a_folder_that_cannot_be_searched_is_named() {
    let folder = project("unsearchable", "secrets/\n");
    let project = folder.project();
    write_file(&project.join(".worktreeinclude"), "secrets/\n");
    write_file(&project.join("secrets/one"), SECRET);
    write_file(&project.join("secrets/closed/two"), SECRET);
    set_permissions(&project.join("secrets/closed"), 0o000);

    let session = begin(&folder);
    set_permissions(&project.join("secrets/closed"), 0o700);
    assert_eq!(copied(&session), ["secrets/one"]);
    let notice = only_notice(&session);
    assert!(notice.contains("secrets/closed"), "{notice}");
}

#[test]
fn a_folder_with_the_name_of_a_file_is_reported() {
    let folder = project("same-name", ".env\n");
    let project = folder.project();
    write_file(&project.join(".env"), SECRET);
    add_hook(&project, "post-checkout", "#!/bin/sh\nmkdir .env\n");

    let session = begin(&folder);
    let notice = only_notice(&session);
    assert!(
        notice.contains(".env: the session's branch has"),
        "{notice}"
    );
}

#[test]
fn a_file_named_inside_another_repository_is_reported() {
    let folder = project("inside-repository", "clone/\n");
    let project = folder.project();
    write_file(&project.join(".worktreeinclude"), "clone/.env\n");
    git(&project, "clone --quiet . clone");
    write_file(&project.join("clone/.env"), SECRET);

    let session = begin(&folder);
    let notice = only_notice(&session);
    assert!(notice.contains("clone: it's another"), "{notice}");
}

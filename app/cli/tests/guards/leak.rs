//! The leak guard and the public scan, run over throwaway trees and deployments, never the real
//! ones: the lists live only in the private data repository, so a failure prints each hit's file
//! and line and nothing else.

use super::{Scratch, binary, repo, stderr};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn public_tree_script() -> PathBuf {
    repo().join("scripts/public-tree.sh")
}

/// A public tree is built from a checkout (`git archive HEAD`), and its link rule asks git which
/// private history the checkout holds; the deployed code root is a store path with no `.git`,
/// where the triage push runs this suite, so there these guards say so and pass.
fn a_checkout(guard: &str) -> bool {
    let checkout = repo().join(".git").exists();
    if !checkout {
        eprintln!("skipping {guard}: the code root is not a checkout");
    }
    checkout
}

/// An `instance` of `None` leaves the script its own default, `<repo>/instance.toml`.
fn public_tree(args: &[&Path], instance: Option<&Path>) -> Output {
    let mut command = Command::new(public_tree_script());
    command.args(args).env("SUZATARY_BIN", binary::path());
    if let Some(instance) = instance {
        command.env(suzatary_cli::instance::ENV, instance);
    } else if let Ok(set) = std::env::var(suzatary_cli::instance::ENV) {
        command.env(suzatary_cli::instance::ENV, set);
    }
    command.output().expect("public-tree.sh runs")
}

/// No tracked file, the private history included, holds a term from the data repository's lists.
#[test]
fn personal_terms_no_tracked_file_names_a_person() {
    let out = public_tree(&[Path::new("--check"), Path::new("--terms"), &repo()], None);
    eprint!("{}", stderr(&out));
    assert!(
        out.status.success(),
        "tracked files hold a term from the data repository's lists, at:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

/// The tree a public repository would start from holds nothing of this deployment: no address
/// outside the reserved domains, no tailnet name, no home path, none of this box's names and
/// no term of the data repository's lists.
#[test]
fn public_tree_holds_nothing_of_this_deployment() {
    if !a_checkout("public_tree_holds_nothing_of_this_deployment") {
        return;
    }
    let scratch = Scratch::new("public-tree");
    let tree = scratch.join("tree");
    let made = public_tree(&[&tree], None);
    assert!(made.status.success(), "{}", stderr(&made));
    let out = public_tree(&[Path::new("--check"), &tree], None);
    eprint!("{}", stderr(&out));
    assert!(
        out.status.success(),
        "the public tree would leak, at:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

/// A commit of the public tree's output, run through its own copy of the script, writes that
/// output again, byte for byte.
#[test]
fn public_tree_is_a_fixpoint_of_itself() {
    if !a_checkout("public_tree_is_a_fixpoint_of_itself") {
        return;
    }
    let scratch = Scratch::new("public-tree-fixpoint");
    let (first, second) = (scratch.join("first"), scratch.join("second"));
    let made = public_tree(&[&first], None);
    assert!(made.status.success(), "{}", stderr(&made));
    let git = |args: &[&str]| {
        // A commit of this many objects starts a detached `git gc`, which would write into the
        // scratch as it is removed.
        let out = Command::new("git")
            .args(["-c", "user.name=cast", "-c", "user.email=cast@example.test"])
            .args(["-c", "gc.auto=0"])
            .args(args)
            .current_dir(&first)
            .output()
            .expect("git runs");
        assert!(out.status.success(), "{}", stderr(&out));
    };
    git(&["init", "-q"]);
    // Forced: a published file is published even where a `.gitignore` names it.
    git(&["add", "-A", "--force"]);
    git(&["commit", "-q", "-m", "the public tree"]);
    let again = Command::new(first.join("scripts/public-tree.sh"))
        .arg(&second)
        .output()
        .expect("the public tree's own script runs");
    assert!(again.status.success(), "{}", stderr(&again));
    let diff = Command::new("diff")
        .args(["-r", "--no-dereference", "-x", ".git"])
        .arg(&first)
        .arg(&second)
        .output()
        .expect("diff runs");
    assert!(
        diff.status.success(),
        "the public tree's own script wrote another tree:\n{}",
        String::from_utf8_lossy(&diff.stdout)
    );
}

/// The deployment's words (`suzatary instance words`, the one function `public-tree.sh` and door
/// 1 read) are the box's name in `FETCHER` without spaces, the labels of `web.app_url`'s host but
/// the generic ones and those of a scheme not in lower case, each home path's user and the
/// scratch's home user if any, all lowercased, and nothing outside `[a-z0-9_-]`.
#[test]
fn the_deployments_words_are_the_words_stated() {
    let (home, users, tailnet) = (
        concat!("/ho", "me"),
        concat!("/Use", "rs"),
        concat!(".ts", ".net"),
    );
    let cases: [(&str, Option<&str>, &[&str]); 5] = [
        (
            &format!(
                "repo = \"{home}/zzuser/code\"\ndata = \"{users}/ZzMac/data\"\n[web]\n\
                 app_url = \"https://zzbox.ZzNet{tailnet}:8443/app\"\n"
            ),
            Some(" zz fetch\n"),
            &["zzbox", "zzfetch", "zzmac", "zznet", "zzuser"],
        ),
        (
            "repo = \"relative/code\"\n[web]\napp_url = \"http://www.10.localhost\"\n",
            None,
            &[],
        ),
        (
            "repo = \"/srv/code\"\n[web]\napp_url = \"HTTPS://zzupper.example.org\"\n",
            Some("zzhost"),
            &["zzhost"],
        ),
        (
            &format!("repo = \"{home}//x\"\n[web]\napp_url = \"://zz..odd_label\"\n"),
            Some(""),
            &["odd_label", "zz"],
        ),
        ("repo = \"/srv/code\"\n", Some("zz.box-1\n"), &[]),
    ];
    for (i, (text, fetcher, stated)) in cases.iter().enumerate() {
        let scratch = Scratch::new(&format!("words-{i}"));
        let instance = scratch.join("instance.toml");
        std::fs::write(&instance, text).expect("the instance");
        if let Some(fetcher) = fetcher {
            std::fs::write(scratch.join("FETCHER"), fetcher).expect("FETCHER");
        }
        let mut expected: std::collections::BTreeSet<String> =
            stated.iter().map(|word| (*word).to_owned()).collect();
        let real = std::fs::canonicalize(&instance).expect("the instance's real path");
        let mut parts = real
            .components()
            .skip(1)
            .map(std::path::Component::as_os_str);
        if let (Some(root), Some(user)) = (parts.next(), parts.next())
            && (root == "home" || root == "Users")
        {
            expected.insert(user.to_string_lossy().to_lowercase());
        }
        let function = binary::run(Path::new(binary::path()))
            .args([
                "--instance",
                &instance.to_string_lossy(),
                "instance",
                "words",
            ])
            .output()
            .expect("the binary runs");
        assert!(function.status.success(), "{}", stderr(&function));
        let words: std::collections::BTreeSet<String> = String::from_utf8_lossy(&function.stdout)
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(words, expected, "case {i}");
    }
}

/// Every leak is spelled in pieces, so the tree this guard reads does not hold them.
#[test]
#[allow(clippy::too_many_lines)]
fn public_tree_guard_finds_each_leak_and_never_prints_it() {
    if !a_checkout("public_tree_guard_finds_each_leak_and_never_prints_it") {
        return;
    }
    let scratch = Scratch::new("public-tree-matcher");
    let (data, tree) = (scratch.join("data"), scratch.join("tree"));
    std::fs::create_dir_all(&data).expect("data dir");
    std::fs::create_dir_all(&tree).expect("tree dir");
    std::fs::write(
        data.join("instance.toml"),
        concat!(
            "repo = \"/ho",
            "me/zzuser/code\"\n[web]\napp_url = \"https://zzbox.zznet",
            ".ts.net\"\n"
        ),
    )
    .expect("instance writes");
    std::fs::write(data.join("FETCHER"), "zzfetch\n").expect("FETCHER writes");
    let local = data.join("local");
    std::fs::create_dir_all(&local).expect("the box-local tier");
    std::fs::write(
        local.join("personal-terms.txt"),
        "# a comment, not a term\n\nZzPerson\nzz  two words\n",
    )
    .expect("terms write");
    std::fs::write(local.join("context-terms.txt"), "zzcontext\nzzshort\n")
        .expect("context writes");

    std::fs::write(
        tree.join("clean.txt"),
        concat!(
            "her@example.invalid, a@b.test, ops@mail.example.com, svc@example.iam.x",
            "yz.com\n",
            "box.example",
            ".ts.net and peer.tailnet",
            ".ts.net\n",
            "/ho",
            "me/ada/Mail and /ho",
            "me/root/.ssh\n",
            "https://user@calendar.goo",
            "gle.com and https://u:pass@acme.cloud.databricks.com\n",
            "Co-Authored-By: Claude <noreply@anthrop",
            "ic.com>\n",
            "zzboxes is another word than the box's\n",
        ),
    )
    .expect("clean.txt writes");
    std::fs::write(
        tree.join("leaks.txt"),
        concat!(
            "nothing here\n",
            "mail zz@realm",
            "ail.com\n",
            "the zzbox box\n",
            "the zzfetch box\n",
            "via peer.zznet",
            ".ts.net\n",
            "/ho",
            "me/zzother/x\n",
            "a ZZPERSON mention\n",
            "zzcontext\n",
            ".claude/projects/-home-zzuser/memory\n",
            "box.tailabc",
            ".ts.net\n",
            "write to mailto:zz@realm",
            "ail.com\n",
            "a wrapped zz two\n",
            "// words term\n",
            "zzshortcake is another word, and zzshort_x holds the term\n",
            "a (zzshort) mention\n",
        ),
    )
    .expect("leaks.txt writes");
    std::fs::write(tree.join("zzbox-notes.txt"), "nothing here\n").expect("notes write");
    std::fs::write(tree.join("binary.bin"), b"\0zzperson\n").expect("binary writes");
    std::fs::write(tree.join("image.png"), b"\x89PNG\0\0tEXt\0zzperson\0").expect("image writes");
    std::os::unix::fs::symlink("clean.txt", tree.join("link")).expect("link writes");

    let set = |out: &Output| -> std::collections::BTreeSet<String> {
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_owned)
            .collect()
    };
    let named = |hits: &[&str]| -> std::collections::BTreeSet<String> {
        hits.iter().map(|&hit| hit.to_owned()).collect()
    };
    let instance = data.join("instance.toml");
    let all = public_tree(&[Path::new("--check"), &tree], Some(&instance));
    let printed = format!("{}{}", String::from_utf8_lossy(&all.stdout), stderr(&all));
    assert!(!all.status.success(), "leaks were found: {printed}");
    let expected = named(&[
        "leaks.txt:2",
        "leaks.txt:3",
        "leaks.txt:4",
        "leaks.txt:5",
        "leaks.txt:6",
        "leaks.txt:7",
        "leaks.txt:8",
        "leaks.txt:9",
        "leaks.txt:10",
        "leaks.txt:11",
        "leaks.txt:12",
        "leaks.txt:14",
        "leaks.txt:15",
        "zzbox-notes.txt:0",
        "image.png:0",
        "binary.bin:0",
        "link:0",
    ]);
    assert_eq!(set(&all), expected, "each leak, and only the leaks");
    for said in [
        "leaks.txt:7 names a term of the lists",
        "leaks.txt:3 names a name of this deployment",
        "leaks.txt:2 names an email address",
    ] {
        assert!(printed.contains(said), "{said}: {printed}");
    }
    for secret in [
        "zzperson",
        "zzcontext",
        "zzshort",
        "zz two",
        "zzfetch",
        "zzuser",
        "zzother",
    ] {
        assert!(
            !printed.to_lowercase().contains(secret),
            "the guard printed what it guards: {printed}"
        );
    }

    let lists = public_tree(
        &[Path::new("--check"), Path::new("--lists"), &tree],
        Some(&instance),
    );
    assert_eq!(
        set(&lists),
        named(&[
            "leaks.txt:7",
            "leaks.txt:8",
            "leaks.txt:12",
            "leaks.txt:14",
            "leaks.txt:15",
            "image.png:0",
            "binary.bin:0",
            "link:0"
        ]),
        "--lists reads the two term lists, the secrets and the admitted files, and no other rule"
    );

    let nowhere = scratch.join("no-instance.toml");
    let bare = public_tree(&[Path::new("--check"), &tree], Some(&nowhere));
    let expected = named(&[
        "leaks.txt:2",
        "leaks.txt:5",
        "leaks.txt:6",
        "leaks.txt:10",
        "leaks.txt:11",
        "link:0",
        // No manifest lists either binary.
        "image.png:0",
        "binary.bin:0",
    ]);
    assert_eq!(
        set(&bare),
        expected,
        "with no deployment, the rules that need none still hold"
    );
    assert!(stderr(&bare).contains("skipped"), "a skip says so");
}

/// A tailnet node's address, a telephone number, an accented term and a binary file the manifest
/// does not list with its digest are each a leak, and the cast's tailnet block and a fictional
/// number are not.
#[test]
fn public_tree_guard_finds_what_a_reader_would() {
    let scratch = Scratch::new("public-tree-reader");
    let (data, tree) = (scratch.join("data"), scratch.join("tree"));
    std::fs::create_dir_all(&data).expect("data dir");
    std::fs::create_dir_all(&tree).expect("tree dir");
    std::fs::write(data.join("instance.toml"), "repo = \"/srv/code\"\n").expect("instance");
    std::fs::create_dir_all(data.join("local")).expect("the box-local tier");
    std::fs::write(data.join("local/personal-terms.txt"), "Zzperson\n").expect("terms");
    std::fs::write(data.join("local/context-terms.txt"), "zzcontext\n").expect("context");
    let lines = [
        "nothing here".to_owned(),
        concat!("host = \"100.", "101.102.103\"").to_owned(),
        concat!("call +961 ", "3 123 456").to_owned(),
        "host = \"100.64.0.9\", or (555) 555-0100".to_owned(),
        "a note about zzpérson".to_owned(),
    ];
    std::fs::write(tree.join("leaks.txt"), lines.join("\n") + "\n").expect("leaks");
    // Two pictures: one the manifest lists with its digest, and one it lists by another's.
    std::fs::create_dir_all(tree.join("scripts")).expect("scripts dir");
    let (listed, changed): (&[u8], &[u8]) = (b"\x89PNG\0\0listed\0", b"\x89PNG\0\0changed\0");
    std::fs::write(tree.join("listed.png"), listed).expect("a picture");
    std::fs::write(tree.join("changed.png"), changed).expect("a picture");
    let digest = |bytes: &[u8]| {
        use sha2::Digest as _;
        hex::encode(sha2::Sha256::digest(bytes))
    };
    std::fs::write(
        tree.join("scripts/public-admitted.sha256"),
        format!(
            "# the manifest\n{}  listed.png\n{}  changed.png\n",
            digest(listed),
            digest(listed)
        ),
    )
    .expect("the manifest");
    let instance = data.join("instance.toml");
    let all = public_tree(&[Path::new("--check"), &tree], Some(&instance));
    assert_eq!(
        String::from_utf8_lossy(&all.stdout)
            .lines()
            .collect::<std::collections::BTreeSet<_>>(),
        std::collections::BTreeSet::from([
            "changed.png:0",
            "leaks.txt:2",
            "leaks.txt:3",
            "leaks.txt:5",
        ]),
        "each leak, and only the leaks"
    );
}

/// A matcher that fails, without the verb or part way, is a check that did not run, never a clean
/// tree: exit 2 and no verdict, whatever the tree holds.
#[test]
fn public_tree_guard_is_not_clean_when_its_matcher_fails() {
    let scratch = Scratch::new("public-tree-matcher-fails");
    let (data, tree) = (scratch.join("data"), scratch.join("tree"));
    std::fs::create_dir_all(&data).expect("data dir");
    std::fs::create_dir_all(&tree).expect("tree dir");
    std::fs::write(data.join("instance.toml"), "repo = \"/srv/code\"\n").expect("instance");
    std::fs::create_dir_all(data.join("local")).expect("the box-local tier");
    std::fs::write(data.join("local/personal-terms.txt"), "zzperson\n").expect("terms");
    std::fs::write(data.join("local/context-terms.txt"), "zzcontext\n").expect("context");
    std::fs::write(tree.join("note.txt"), "a note about zzperson\n").expect("a leak");
    std::fs::write(tree.join("picture.png"), b"\x89PNG\0\0pixels\0").expect("a picture");
    let real = binary::path();
    for (name, body) in [
        (
            "old",
            "#!/bin/sh\necho \"error: unrecognized subcommand 'leaks'\" >&2\nexit 2\n".to_owned(),
        ),
        (
            "partway",
            format!(
                "#!/bin/sh\nfor a in \"$@\"; do case \"$a\" in --paths|instance) exec {real} \"$@\";; esac; done\nexit 1\n"
            ),
        ),
    ] {
        let bin = suzatary_testkit::fake_program(&scratch, name, &body);
        let out = Command::new(public_tree_script())
            .args([Path::new("--check"), &tree])
            .env(suzatary_cli::instance::ENV, data.join("instance.toml"))
            .env("SUZATARY_BIN", &bin)
            .output()
            .expect("public-tree.sh runs");
        assert_eq!(out.status.code(), Some(2), "{name}: {}", stderr(&out));
        assert!(out.stdout.is_empty(), "{name}: no verdict is printed");
        assert!(
            stderr(&out).contains("did not run whole"),
            "{name}: {}",
            stderr(&out)
        );
    }
}

/// A path holding a newline is refused before anything reads it, named escaped: a reader of
/// lines would see two paths, and a term split across them would pass.
#[test]
fn public_tree_guard_refuses_a_path_holding_a_newline() {
    let scratch = Scratch::new("public-tree-newline-path");
    let (data, tree) = (scratch.join("data"), scratch.join("tree"));
    std::fs::create_dir_all(&data).expect("data dir");
    std::fs::create_dir_all(&tree).expect("tree dir");
    std::fs::write(data.join("instance.toml"), "repo = \"/srv/code\"\n").expect("instance");
    std::fs::create_dir_all(data.join("local")).expect("the box-local tier");
    std::fs::write(data.join("local/personal-terms.txt"), "zzfirst zzlast\n").expect("terms");
    std::fs::write(data.join("local/context-terms.txt"), "zzcontext\n").expect("context");
    std::fs::write(tree.join("zzfirst\nzzlast.md"), "nothing here\n").expect("a file");
    let out = public_tree(
        &[Path::new("--check"), &tree],
        Some(&data.join("instance.toml")),
    );
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
    assert!(out.stdout.is_empty(), "no verdict is printed");
    assert!(
        stderr(&out).contains("control character") && stderr(&out).contains("zzfirst\\nzzlast.md"),
        "{}",
        stderr(&out)
    );
}

/// A file whose name git would quote is read, never skipped.
#[test]
fn public_scan_reads_a_file_whose_name_git_would_quote() {
    let scratch = Scratch::new("public-scan-quoted");
    let (data, scanned) = (scratch.join("data"), scratch.join("repo"));
    std::fs::create_dir_all(data.join("local")).expect("the box-local tier");
    std::fs::write(data.join("instance.toml"), "repo = \"/srv/code\"\n").expect("instance");
    std::fs::write(data.join("local/personal-terms.txt"), "zzperson\n").expect("terms");
    std::fs::write(data.join("local/context-terms.txt"), "zzcontext\n").expect("context");
    std::fs::create_dir_all(&scanned).expect("repo dir");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&scanned)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?}: {}", stderr(&out));
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(scanned.join("start.md"), "nothing\n").expect("a file");
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "start"]);
    git(&["tag", "base"]);
    std::fs::write(scanned.join("zoë.md"), "a note about zzperson\n").expect("a file");
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "a note"]);
    let out = Command::new(repo().join("scripts/public-scan.sh"))
        .arg(&scanned)
        .arg("base..main")
        .env(suzatary_cli::instance::ENV, data.join("instance.toml"))
        .env("SUZATARY_BIN", binary::path())
        .output()
        .expect("public-scan.sh runs");
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(stderr(&out).contains("zoë.md:1"), "{}", stderr(&out));

    // A scan that could not run is a 2, never a hit's 1: no instance to find the lists by, and
    // a pull request it cannot read (this repository has no origin to name it by).
    let scan = |instance: &Path, pr: Option<&str>| {
        let mut command = Command::new(repo().join("scripts/public-scan.sh"));
        command.arg(&scanned).arg("base..main").args(pr);
        command
            .env(suzatary_cli::instance::ENV, instance)
            .env("SUZATARY_BIN", binary::path())
            .output()
            .expect("public-scan.sh runs")
    };
    for (what, out) in [
        ("no instance", scan(&scratch.join("nowhere.toml"), None)),
        (
            "an unread pull request",
            scan(&data.join("instance.toml"), Some("7")),
        ),
    ] {
        assert_eq!(out.status.code(), Some(2), "{what}: {}", stderr(&out));
    }
}

/// A front page's relative links and pictures name files of the tree: a missing one, or one
/// outside the tree, is a hit at its line, an external link or an anchor never is, and
/// `--lists` reads no link.
#[test]
fn public_tree_guard_finds_each_dangling_link() {
    let scratch = Scratch::new("public-tree-links");
    let tree = scratch.join("tree");
    std::fs::create_dir_all(tree.join("docs/images")).expect("tree dirs");
    std::fs::write(tree.join("docs/images/shot.png"), "a picture\n").expect("picture writes");
    std::fs::write(tree.join("SECURITY.md"), "# Security\n").expect("page writes");
    std::fs::write(
        tree.join("README.md"),
        concat!(
            "<img src=\"docs/images/shot.png\"> and ![a shot](docs/images/shot.png)\n",
            "<img src=\"docs/images/gone.png\">\n",
            "[outside](../elsewhere.md)\n",
            "[security](SECURITY.md#reporting), [web](https://example.com/x), [top](#top)\n",
        ),
    )
    .expect("README writes");
    std::fs::write(
        tree.join("docs/README.md"),
        "[back](../README.md) and [gone](GONE.md)\n",
    )
    .expect("docs README writes");

    let nowhere = scratch.join("no-instance.toml");
    let out = public_tree(&[Path::new("--check"), &tree], Some(&nowhere));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .collect::<Vec<_>>(),
        ["README.md:2", "README.md:3", "docs/README.md:1"],
        "each dangling link, and only those"
    );
    let lists = public_tree(
        &[Path::new("--check"), Path::new("--lists"), &tree],
        Some(&nowhere),
    );
    assert!(
        stderr(&out).contains("README.md:2 links to nothing"),
        "{}",
        stderr(&out)
    );
    assert!(lists.status.success(), "--lists reads no link");
}

/// The tree of the commit named is written whatever later commits and the working tree hold, an
/// undated changelog `unreleased` and never dated by the clock, and `--strict`, the check a
/// publication passes, fails where a rule would skip.
#[test]
fn public_tree_is_a_function_of_its_commit() {
    let scratch = Scratch::new("public-tree-of");
    let source = scratch.join("source");
    let write = |rel: &str, content: &str| {
        let path = source.join(rel);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("dirs");
        std::fs::write(path, content).expect("a file writes");
    };
    std::fs::create_dir_all(source.join("scripts")).expect("scripts");
    for file in ["public-changelog.md", "secret-rules.toml"] {
        std::fs::copy(
            repo().join("scripts").join(file),
            source.join("scripts").join(file),
        )
        .expect("the file copies");
    }
    suzatary_testkit::copy_program(
        &public_tree_script(),
        &source.join("scripts/public-tree.sh"),
    );
    write(
        "app/Cargo.toml",
        "[workspace.package]\nversion = \"9.8.7\"\n",
    );
    write("CHANGELOG.md", "# Changelog\n\n## [Unreleased]\n");
    write("private/notes.md", "the private history\n");
    write(
        ".gitattributes",
        "/private/** export-ignore\n/CHANGELOG.md export-ignore\n",
    );
    write("a.txt", "the first\n");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(["-c", "user.name=cast", "-c", "user.email=cast@example.test"])
            .args(args)
            .current_dir(&source)
            .env("GIT_COMMITTER_DATE", "2001-02-03T23:30:00+05:00")
            .output()
            .expect("git runs");
        assert!(out.status.success(), "{}", stderr(&out));
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "the first"]);
    let first = git(&["rev-parse", "HEAD"]);
    write("a.txt", "the second\n");
    git(&["commit", "-q", "-am", "the second"]);
    write("a.txt", "not committed\n");

    let tree = scratch.join("tree");
    let made = Command::new(source.join("scripts/public-tree.sh"))
        .arg(&tree)
        .arg(&first)
        .output()
        .expect("public-tree.sh runs");
    assert!(made.status.success(), "{}", stderr(&made));
    let read = |rel: &str| std::fs::read_to_string(tree.join(rel)).unwrap_or_default();
    assert_eq!(read("a.txt"), "the first\n", "the commit named, not HEAD");
    assert!(!tree.join("private").exists(), "the private history stays");
    assert!(
        read("CHANGELOG.md").contains("## [9.8.7] - unreleased"),
        "dated by nothing outside the tree: {}",
        read("CHANGELOG.md")
    );

    let nowhere = scratch.join("no-instance.toml");
    let check = |strict: bool| {
        let mut command = Command::new(source.join("scripts/public-tree.sh"));
        command.arg("--check");
        if strict {
            command.arg("--strict");
        }
        command
            .arg(&tree)
            .env(suzatary_cli::instance::ENV, &nowhere)
            .env("SUZATARY_BIN", binary::path())
            .output()
            .expect("public-tree.sh runs")
    };
    assert!(check(false).status.success(), "{}", stderr(&check(false)));
    let strict = check(true);
    assert_eq!(
        strict.status.code(),
        Some(2),
        "a skipped rule is a check that did not run whole, never a hit"
    );
    assert!(stderr(&strict).contains("--strict"), "{}", stderr(&strict));
    std::fs::write(
        tree.join("b.txt"),
        format!("write to someone{}mail.invalid.org\n", '@'),
    )
    .expect("a leaking file");
    assert_eq!(
        check(false).status.code(),
        Some(1),
        "a hit, and only a hit, is 1"
    );
}

/// Bytes no test holds as text: `n` letters and digits of a xorshift from `seed`, so a key built
/// from them is a scanner's finding and never a key anyone issued.
fn noise(seed: u32, n: usize) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut state = seed;
    (0..n)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            char::from(ALPHABET[state as usize % ALPHABET.len()])
        })
        .collect()
}

/// Its lists hold one term each.
fn throwaway_deployment(scratch: &Scratch) -> PathBuf {
    let data = scratch.join("data");
    std::fs::create_dir_all(data.join("local")).expect("the box-local tier");
    std::fs::write(data.join("instance.toml"), "repo = \"/srv/code\"\n").expect("instance");
    std::fs::write(data.join("local/personal-terms.txt"), "zzperson\n").expect("terms");
    std::fs::write(data.join("local/context-terms.txt"), "zzcontext\n").expect("context");
    data.join("instance.toml")
}

/// A GitHub token, an AWS key pair, a PEM key and a base64-wrapped token are each a hit printed by
/// file and line alone, and a `.gitleaksignore` fingerprint passes one only at that path, once the
/// manifest admits the file's bytes too.
#[test]
fn public_tree_guard_finds_secrets_with_gitleaks() {
    use base64::Engine as _;
    let scratch = Scratch::new("public-tree-gitleaks");
    let instance = throwaway_deployment(&scratch);
    let tree = scratch.join("tree");
    for dir in ["fixtures", "elsewhere", "scripts"] {
        std::fs::create_dir_all(tree.join(dir)).expect("tree dirs");
    }
    let token = format!("{}{}", concat!("gh", "p_"), noise(0x2545_F491, 36));
    std::fs::write(tree.join("token.txt"), format!("token = {token}\n")).expect("a token");
    std::fs::write(
        tree.join("aws.txt"),
        format!(
            "aws_access_key_id = {}\naws_secret_access_key = {}\n",
            // gitleaks's own test data.
            concat!("AKIA", "LALEMEL33243OLIA"),
            noise(0x1234_5678, 40)
        ),
    )
    .expect("an AWS key pair");
    std::fs::write(
        tree.join("wrapped.txt"),
        format!(
            "payload: {}\n",
            base64::engine::general_purpose::STANDARD.encode(format!("token = {token}"))
        ),
    )
    .expect("a wrapped token");
    let key =
        std::fs::read(repo().join("app/io-mail/tests/fixtures/bridge-key.pem")).expect("a key");
    std::fs::write(tree.join("fixtures/key.pem"), &key).expect("the admitted key");
    std::fs::write(tree.join("fixtures/unlisted.pem"), &key).expect("a key not listed");
    std::fs::write(tree.join("elsewhere/key.pem"), &key).expect("the same key elsewhere");
    std::fs::write(
        tree.join(".gitleaksignore"),
        "# vouched for\nfixtures/key.pem:private-key:1\nfixtures/unlisted.pem:private-key:1\n",
    )
    .expect("the admission");
    let digest = {
        use sha2::Digest as _;
        hex::encode(sha2::Sha256::digest(&key))
    };
    std::fs::write(
        tree.join("scripts/public-admitted.sha256"),
        format!("{digest}  fixtures/key.pem\n"),
    )
    .expect("the manifest");

    let out = public_tree(&[Path::new("--check"), &tree], Some(&instance));
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .collect::<std::collections::BTreeSet<_>>(),
        std::collections::BTreeSet::from([
            "aws.txt:1",
            "aws.txt:2",
            "elsewhere/key.pem:0",
            "elsewhere/key.pem:1",
            "fixtures/unlisted.pem:0",
            "token.txt:1",
            "wrapped.txt:1",
        ]),
        "each secret, the admitted key at its own path alone (elsewhere its PEM body is opaque \
         too), and its bytes admitted too"
    );
    let printed = format!("{}{}", String::from_utf8_lossy(&out.stdout), stderr(&out));
    assert!(!printed.contains(&token[4..]), "the guard printed a token");
}

/// gitleaks's default allowlist passes over pictures, lock files, `node_modules/`, PDFs, `.bin`s
/// and any path naming its config, so the guard hands it every file under a neutral name.
#[test]
fn public_tree_guard_finds_a_secret_whatever_its_path() {
    let scratch = Scratch::new("public-tree-gitleaks-paths");
    let instance = throwaway_deployment(&scratch);
    let tree = scratch.join("tree");
    let token = format!("{}{}", concat!("gh", "p_"), noise(0x00C0_FFEE, 36));
    let paths = [
        "logo.svg",
        "web/static/icon.svg",
        "yarn.lock",
        "package-lock.json",
        "go.sum",
        "go.mod",
        "node_modules/x/i.js",
        "vendor/x/i.go",
        "scripts/secret-rules.toml",
        "scripts/gitleaks.toml",
        "notes.pdf",
        "blob.bin",
    ];
    for path in paths {
        let file = tree.join(path);
        std::fs::create_dir_all(file.parent().expect("a parent")).expect("dirs");
        std::fs::write(file, format!("token = {token}\n")).expect("a token");
    }
    let out = public_tree(&[Path::new("--check"), &tree], Some(&instance));
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    let hits = String::from_utf8_lossy(&out.stdout);
    for path in paths {
        assert!(hits.contains(&format!("{path}:1")), "{path}: {hits}");
    }
    assert!(
        stderr(&out).contains("gitleaks rule github-pat"),
        "{}",
        stderr(&out)
    );
}

/// A `.gitleaksignore` line with a space at either end is a check that did not run: gitleaks
/// trims it and would admit the finding, while the manifest's rule would name no file.
#[test]
fn public_tree_guard_refuses_an_untrimmed_admission() {
    let scratch = Scratch::new("public-tree-untrimmed");
    let instance = throwaway_deployment(&scratch);
    let tree = scratch.join("tree");
    std::fs::create_dir_all(&tree).expect("tree dir");
    let token = format!("{}{}", concat!("gh", "p_"), noise(0x5EED_0001, 36));
    std::fs::write(tree.join("a.txt"), format!("nothing\ntoken = {token}\n")).expect("a token");
    std::fs::write(tree.join(".gitleaksignore"), "  a.txt:github-pat:2\n").expect("an admission");
    let out = public_tree(&[Path::new("--check"), &tree], Some(&instance));
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
    assert!(out.stdout.is_empty(), "no verdict is printed");
}

/// A go.sum line passes only as a module, a version of digits and words and an `h1:` checksum, so
/// a key where the version stands is a secret like any other.
#[test]
fn public_tree_guard_takes_a_go_sum_line_only_in_its_shape() {
    use base64::Engine as _;
    use sha2::Digest as _;
    let scratch = Scratch::new("public-tree-go-sum");
    let instance = throwaway_deployment(&scratch);
    let tree = scratch.join("tree");
    std::fs::create_dir_all(&tree).expect("tree dir");
    let checksum =
        base64::engine::general_purpose::STANDARD.encode(sha2::Sha256::digest(b"a module"));
    std::fs::write(
        tree.join("go.sum"),
        format!(
            "example.com/mod v1.2.3+incompatible/go.mod h1:{checksum}\n\
             example.com/mod v{}={} h1:{checksum}\n",
            concat!("api", "_key"),
            noise(0x00D0_0D1E, 32)
        ),
    )
    .expect("a go.sum");
    let out = public_tree(&[Path::new("--check"), &tree], Some(&instance));
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "go.sum:2");
}

/// 64 hex characters, as a name, a public key or a hash is written.
fn hex64(name: &str) -> String {
    use sha2::Digest as _;
    hex::encode(sha2::Sha256::digest(name.as_bytes()))
}

/// The key of a whole `Signed` literal is a public key and is admitted, counted and never named,
/// on the first line, on a later one and inside a one-line JSON fixture; every other finding
/// stands: the same key outside a literal, a signature or an object of the wrong length, and a
/// secret on the same line as an admitted key.
#[test]
fn public_tree_guard_admits_the_key_of_a_signed_literal_alone() {
    let scratch = Scratch::new("public-tree-signed");
    let instance = throwaway_deployment(&scratch);
    let tree = scratch.join("tree");
    std::fs::create_dir_all(&tree).expect("tree dir");
    let signed = |n: u32, object: &str, signature: &str| {
        format!(
            "Signed(object='{object}', key='{}', signature='{signature}')",
            hex64(&format!("key {n}"))
        )
    };
    let whole = |n: u32| {
        signed(
            n,
            &hex64("object"),
            &format!("{}{}", hex64("a"), hex64("b")),
        )
    };
    let secret = format!(
        "{} = '{}'",
        concat!("secret", "_key"),
        noise(0x5163_ED01, 40)
    );
    let files = [
        ("first.txt", format!("{}\nplain\n", whole(1))),
        ("later.txt", format!("plain\n{}\n", whole(2))),
        (
            "fixture.json",
            format!("{{\"answer\": \"{}\", \"n\": 1}}\n", whole(3)),
        ),
        (
            "beside.json",
            format!("{{\"answer\": \"{}\", \"{secret}\"}}\n", whole(4)),
        ),
        (
            "short.txt",
            format!("{}\n", signed(5, &hex64("object"), &hex64("a"))),
        ),
        (
            "object.txt",
            format!(
                "{}\n",
                signed(6, &hex64("object")[1..], &hex64("a").repeat(2))
            ),
        ),
        ("bare.txt", format!("key='{}'\n", hex64("key 7"))),
    ];
    for (path, content) in &files {
        std::fs::write(tree.join(path), content).expect("a file");
    }
    let out = public_tree(&[Path::new("--check"), &tree], Some(&instance));
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .collect::<std::collections::BTreeSet<_>>(),
        std::collections::BTreeSet::from([
            "beside.json:1",
            "short.txt:1",
            "object.txt:1",
            "bare.txt:1"
        ]),
    );
    assert!(
        stderr(&out).contains("4 finding(s) admitted as the key of a Signed literal"),
        "{}",
        stderr(&out)
    );
    let printed = format!("{}{}", String::from_utf8_lossy(&out.stdout), stderr(&out));
    assert!(
        !printed.contains(&hex64("key 1")),
        "the guard printed a key"
    );
}

/// A sealed slot passes both checks only in its exact shape: a key beside it or elsewhere, and a
/// slot of a near-miss shape, are still found.
#[test]
fn public_tree_guard_reads_a_sealed_slot_as_ciphertext() {
    use base64::Engine as _;
    use sha2::Digest as _;
    let scratch = Scratch::new("public-tree-sealed");
    let instance = throwaway_deployment(&scratch);
    let tree = scratch.join("tree");
    std::fs::create_dir_all(&tree).expect("tree dir");
    let random = |n: usize| -> Vec<u8> {
        (0u32..)
            .flat_map(|i| sha2::Sha256::digest(i.to_le_bytes()).to_vec())
            .take(n)
            .collect()
    };
    let name = hex::encode(sha2::Sha256::digest(b"a key's name"));
    let slot = |name: &str, bytes: &[u8]| {
        format!(
            "Locked(key='{name}', box='{}')",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        )
    };
    let object = |slot: &str| format!("Change(deps=(), event=Opened(words=({slot},)))");
    let sealed = object(&slot(&name, &random(256 + 16)));
    let key = format!(
        "{} = '{}'",
        concat!("secret", "_key"),
        noise(0x5EA1_ED00, 40)
    );
    let files = [
        ("object.py", sealed.clone()),
        (
            "vectors.json",
            format!("{{\n  \"text\": \"{sealed}\"\n}}\n"),
        ),
        ("config.py", format!("{key}\n")),
        ("same-line.py", format!("{sealed}, {key}\n")),
        (
            "near.py",
            format!(
                "{}\n",
                object(&slot(&name.to_uppercase(), &random(256 + 16)))
            ),
        ),
    ];
    for (path, content) in &files {
        std::fs::write(tree.join(path), content).expect("a file");
    }
    let out = public_tree(&[Path::new("--check"), &tree], Some(&instance));
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    let hits = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_owned)
        .collect::<std::collections::BTreeSet<_>>();
    for hit in ["config.py:1", "same-line.py:1", "near.py:1"] {
        assert!(hits.contains(hit), "{hit}: {hits:?}");
    }
    assert!(
        hits.iter()
            .all(|hit| !hit.starts_with("object.py") && !hit.starts_with("vectors.json")),
        "{hits:?}"
    );
}

/// A secret scanner that could not run is a check that did not run: a gitleaks that fails, here
/// with 1 as its fatal errors do, makes the guard exit 2 with no verdict.
#[test]
fn public_tree_guard_is_not_clean_when_gitleaks_fails() {
    let scratch = Scratch::new("public-tree-gitleaks-fails");
    let instance = throwaway_deployment(&scratch);
    let tree = scratch.join("tree");
    std::fs::create_dir_all(&tree).expect("tree dir");
    std::fs::write(tree.join("note.txt"), "nothing here\n").expect("a file");
    let stub = scratch.join("bin");
    std::fs::create_dir_all(&stub).expect("a stub dir");
    let _ = suzatary_testkit::fake_program(
        &stub,
        "gitleaks",
        "#!/bin/sh\necho 'FTL broken' >&2\nexit 1\n",
    );
    let path = format!(
        "{}:{}",
        stub.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = Command::new(public_tree_script())
        .args([Path::new("--check"), &tree])
        .env(suzatary_cli::instance::ENV, &instance)
        .env("SUZATARY_BIN", binary::path())
        .env("PATH", path)
        .output()
        .expect("public-tree.sh runs");
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
    assert!(out.stdout.is_empty(), "no verdict is printed");
}

/// An opaque file is a hit until the manifest lists its path with its bytes' digest, at that path
/// alone, and a changed one is a hit again; its encoded content is not read, its plain lines are.
#[test]
fn public_tree_guard_admits_opaque_files_by_digest() {
    use base64::Engine as _;
    let scratch = Scratch::new("public-tree-opaque");
    let instance = throwaway_deployment(&scratch);
    let tree = scratch.join("tree");
    std::fs::create_dir_all(tree.join("scripts")).expect("tree dirs");
    let blob = |text: &str| {
        format!(
            "a note\npayload: {}\n",
            base64::engine::general_purpose::STANDARD.encode(text.repeat(12))
        )
    };
    let listed = blob("a note about zzperson, ");
    let plain = format!("{listed}and zzcontext in the clear\n");
    for (name, bytes) in [
        ("listed.txt", listed.as_bytes()),
        ("plain.txt", plain.as_bytes()),
        ("moved.txt", listed.as_bytes()),
        ("fresh.txt", listed.as_bytes()),
        ("picture.png", b"\x89PNG\0\0zzperson\0".as_slice()),
    ] {
        std::fs::write(tree.join(name), bytes).expect("a file");
    }
    let digest = |bytes: &[u8]| {
        use sha2::Digest as _;
        hex::encode(sha2::Sha256::digest(bytes))
    };
    std::fs::write(
        tree.join("scripts/public-admitted.sha256"),
        format!(
            "# admitted\n{0}  listed.txt\n{1}  plain.txt\n{2}  moved.txt\n{3}  picture.png\n",
            digest(listed.as_bytes()),
            digest(plain.as_bytes()),
            digest(blob("other bytes, ").as_bytes()),
            digest(b"\x89PNG\0\0zzperson\0"),
        ),
    )
    .expect("the manifest");
    let out = public_tree(&[Path::new("--check"), &tree], Some(&instance));
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .collect::<std::collections::BTreeSet<_>>(),
        std::collections::BTreeSet::from(["fresh.txt:0", "moved.txt:0", "plain.txt:3"]),
        "the unlisted blob, the one whose bytes moved, and the admitted file's plain line"
    );
    for said in [
        "fresh.txt holds base64 or hex; once you have looked at these bytes",
        "sha256sum fresh.txt >> scripts/public-admitted.sha256",
        "scripts/train.sh publish --admit fresh.txt",
        "plain.txt:3 names a term of the lists",
    ] {
        assert!(stderr(&out).contains(said), "{said}: {}", stderr(&out));
    }
}

/// The Prodrome's scan is the public tree's guard over a range: a secret gitleaks finds and an
/// opaque file no one admitted are hits; `--admit` from a script is refused, and at a terminal
/// it admits the file's bytes at the tip for that scan.
#[test]
fn public_scan_shares_the_guard_and_admits_at_a_terminal() {
    use base64::Engine as _;
    let scratch = Scratch::new("public-scan-guard");
    let instance = throwaway_deployment(&scratch);
    let scanned = scratch.join("repo");
    std::fs::create_dir_all(&scanned).expect("repo dir");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&scanned)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?}: {}", stderr(&out));
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(scanned.join("start.md"), "nothing\n").expect("a file");
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "start"]);
    git(&["tag", "base"]);
    let blob = base64::engine::general_purpose::STANDARD.encode("a vector of bytes, ".repeat(16));
    std::fs::write(scanned.join("vector.txt"), format!("{blob}\n")).expect("a blob");
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "a vector"]);
    git(&["tag", "blob"]);
    std::fs::write(
        scanned.join("token.txt"),
        format!(
            "token = {}{}\n",
            concat!("gh", "p_"),
            noise(0x0BAD_5EED, 36)
        ),
    )
    .expect("a token");
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "a token"]);
    let scan = |range: &str, admit: &[&str]| {
        let mut command = Command::new(repo().join("scripts/public-scan.sh"));
        for path in admit {
            command.args(["--admit", path]);
        }
        command
            .arg(&scanned)
            .arg(range)
            .env(suzatary_cli::instance::ENV, &instance)
            .env("SUZATARY_BIN", binary::path())
            .stdin(std::process::Stdio::null());
        command
    };
    let out = scan("base..main", &[])
        .output()
        .expect("public-scan.sh runs");
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    for hit in ["vector.txt:0", "token.txt:1"] {
        assert!(stderr(&out).contains(hit), "{hit}: {}", stderr(&out));
    }
    let scripted = scan("base..blob", &["vector.txt"])
        .output()
        .expect("public-scan.sh runs");
    assert_eq!(scripted.status.code(), Some(2), "{}", stderr(&scripted));
    assert!(
        stderr(&scripted).contains("at a terminal"),
        "{}",
        stderr(&scripted)
    );
    let command = scan("base..blob", &["vector.txt"]);
    let line = std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(|word| format!("'{}'", word.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ");
    let at_a_terminal = Command::new("script")
        .args(["-qec", &line, "/dev/null"])
        .env(suzatary_cli::instance::ENV, &instance)
        .env("SUZATARY_BIN", binary::path())
        .output()
        .expect("script runs");
    assert!(
        at_a_terminal.status.success(),
        "{}{}",
        String::from_utf8_lossy(&at_a_terminal.stdout),
        stderr(&at_a_terminal)
    );
}

/// A push publishes every commit, so a term one commit adds and the next removes is a hit, and a
/// commit's own file is never overwritten by the scan's copy of its message.
#[test]
fn public_scan_reads_every_commit_of_the_range() {
    let scratch = Scratch::new("public-scan-every-commit");
    let instance = throwaway_deployment(&scratch);
    let scanned = scratch.join("repo");
    std::fs::create_dir_all(&scanned).expect("repo dir");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&scanned)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?}: {}", stderr(&out));
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(scanned.join("note.md"), "nothing\n").expect("a file");
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "start"]);
    git(&["tag", "base"]);
    std::fs::write(scanned.join("note.md"), "a note about zzperson\n").expect("a term");
    git(&["commit", "-q", "-am", "a note"]);
    std::fs::write(scanned.join("note.md"), "nothing again\n").expect("no term");
    git(&["commit", "-q", "-am", "and gone"]);
    // A file at the path the scan once wrote a commit's message to is read as the file it is.
    std::fs::create_dir_all(scanned.join(".public-scan")).expect("a dir");
    std::fs::write(
        scanned.join(".public-scan/message"),
        "another note about zzperson\n",
    )
    .expect("a term");
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "a quiet message"]);
    let out = Command::new(repo().join("scripts/public-scan.sh"))
        .arg(&scanned)
        .arg("base..main")
        .env(suzatary_cli::instance::ENV, &instance)
        .env("SUZATARY_BIN", binary::path())
        .output()
        .expect("public-scan.sh runs");
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(stderr(&out).contains("note.md:1"), "{}", stderr(&out));
    assert!(
        stderr(&out).contains(".public-scan/message:1"),
        "{}",
        stderr(&out)
    );
}

/// A push publishes each commit's author and committer, so a term in either name or address as git
/// stores it is a hit at its line of `identity` (1 the author, 2 the committer), even where a
/// `.mailmap` would show a clean name.
#[test]
fn public_scan_reads_each_commit_s_author_and_committer() {
    let scratch = Scratch::new("public-scan-identity");
    let instance = throwaway_deployment(&scratch);
    let scanned = scratch.join("repo");
    std::fs::create_dir_all(&scanned).expect("repo dir");
    let git = |args: &[&str], author: &str, committer: &str| {
        let person = |who: &str| -> (String, String) {
            let (name, email) = who.split_once(" <").expect("a name and an address");
            (name.to_owned(), email.trim_end_matches('>').to_owned())
        };
        let ((an, ae), (cn, ce)) = (person(author), person(committer));
        let out = Command::new("git")
            .arg("-C")
            .arg(&scanned)
            .args(args)
            .env("GIT_AUTHOR_NAME", an)
            .env("GIT_AUTHOR_EMAIL", ae)
            .env("GIT_COMMITTER_NAME", cn)
            .env("GIT_COMMITTER_EMAIL", ce)
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?}: {}", stderr(&out));
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    };
    let clean = "T <t@example.invalid>";
    git(&["init", "-q", "-b", "main"], clean, clean);
    std::fs::write(
        scanned.join(".mailmap"),
        "Clean <clean@example.invalid> <who@zzcontext.example>\n",
    )
    .expect("a mailmap");
    std::fs::write(scanned.join("note.md"), "nothing\n").expect("a file");
    git(&["add", "."], clean, clean);
    git(&["commit", "-q", "-m", "start"], clean, clean);
    git(&["tag", "base"], clean, clean);
    let mut expected = Vec::new();
    for (n, author, committer, line) in [
        (1, "Ada Zzperson <ada@example.invalid>", clean, Some(1)),
        (2, clean, "T <who@zzcontext.example>", Some(2)),
        (3, "Ada <who@zzcontext.example>", clean, Some(1)),
        (4, clean, clean, None),
    ] {
        std::fs::write(scanned.join("note.md"), format!("nothing, {n}\n")).expect("a file");
        git(
            &["commit", "-q", "-am", "a quiet message"],
            author,
            committer,
        );
        let sha = git(&["rev-parse", "HEAD"], clean, clean);
        expected.push((format!("{n}-{}: identity", &sha[..12]), line));
    }
    let out = Command::new(repo().join("scripts/public-scan.sh"))
        .arg(&scanned)
        .arg("base..main")
        .env(suzatary_cli::instance::ENV, &instance)
        .env("SUZATARY_BIN", binary::path())
        .output()
        .expect("public-scan.sh runs");
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    for (tree, line) in expected {
        match line {
            Some(line) => assert!(
                stderr(&out).contains(&format!("{tree}:{line}")),
                "{tree}:{line}: {}",
                stderr(&out)
            ),
            None => assert!(!stderr(&out).contains(&tree), "{tree}: {}", stderr(&out)),
        }
    }
}

/// A commit message is words a person wrote, never admitted: an opaque one is a hit, and
/// `--admit message` names no file of the range, even at a terminal.
#[test]
fn public_scan_never_admits_a_message() {
    use base64::Engine as _;
    let scratch = Scratch::new("public-scan-message");
    let instance = throwaway_deployment(&scratch);
    let scanned = scratch.join("repo");
    std::fs::create_dir_all(&scanned).expect("repo dir");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&scanned)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?}: {}", stderr(&out));
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(scanned.join("note.md"), "nothing\n").expect("a file");
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "start"]);
    git(&["tag", "base"]);
    std::fs::write(scanned.join("note.md"), "nothing new\n").expect("a file");
    let blob = base64::engine::general_purpose::STANDARD.encode("a message, encoded. ".repeat(16));
    git(&["commit", "-q", "-am", &blob]);
    let command = |admit: bool| {
        let mut command = Command::new(repo().join("scripts/public-scan.sh"));
        if admit {
            command.args(["--admit", "message"]);
        }
        command
            .arg(&scanned)
            .arg("base..main")
            .env(suzatary_cli::instance::ENV, &instance)
            .env("SUZATARY_BIN", binary::path());
        command
    };
    let out = command(false).output().expect("public-scan.sh runs");
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(stderr(&out).contains("message:0"), "{}", stderr(&out));
    assert!(stderr(&out).contains("never admitted"), "{}", stderr(&out));
    assert!(
        !stderr(&out).contains("--admit message"),
        "{}",
        stderr(&out)
    );
    let admit = command(true);
    let line = std::iter::once(admit.get_program())
        .chain(admit.get_args())
        .map(|word| format!("'{}'", word.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ");
    let at_a_terminal = Command::new("script")
        .args(["-qec", &line, "/dev/null"])
        .env(suzatary_cli::instance::ENV, &instance)
        .env("SUZATARY_BIN", binary::path())
        .output()
        .expect("script runs");
    assert!(
        String::from_utf8_lossy(&at_a_terminal.stdout).contains("--admit message names no file"),
        "{}",
        String::from_utf8_lossy(&at_a_terminal.stdout)
    );
}

/// The law of the guard's passes: a check that reads only the files whose bytes or rules moved
/// since they passed gives the full check's verdict on the same tree, after a file changes,
/// after a list gains a term, after the manifest changes and after the matcher changes; a second
/// run reads no file that passed; and a hit is never kept as a pass.
#[test]
#[allow(clippy::too_many_lines)]
fn public_tree_guard_incremental_and_full_checks_agree() {
    let scratch = Scratch::new("public-tree-passes");
    let (data, tree, passes) = (
        scratch.join("data"),
        scratch.join("tree"),
        scratch.join("passes"),
    );
    std::fs::create_dir_all(data.join("local")).expect("the box-local tier");
    std::fs::create_dir_all(tree.join("scripts")).expect("tree dir");
    std::fs::write(data.join("instance.toml"), "repo = \"/srv/code\"\n").expect("instance");
    std::fs::write(data.join("local/personal-terms.txt"), "zzperson\n").expect("terms");
    std::fs::write(data.join("local/context-terms.txt"), "zzcontext\n").expect("context");
    for n in 0..20 {
        std::fs::write(
            tree.join(format!("clean{n}.txt")),
            format!("line {n} of zzplain\n"),
        )
        .expect("a clean file");
    }
    std::fs::write(tree.join("note.txt"), "a note\n").expect("a note");
    let picture: &[u8] = b"\x89PNG\0\0pixels\0";
    std::fs::write(tree.join("picture.png"), picture).expect("a picture");
    let digest = |bytes: &[u8]| {
        use sha2::Digest as _;
        hex::encode(sha2::Sha256::digest(bytes))
    };
    let manifest = tree.join("scripts/public-admitted.sha256");
    std::fs::write(&manifest, format!("{}  picture.png\n", digest(picture))).expect("manifest");
    let instance = data.join("instance.toml");
    let check = |full: bool, bin: &Path| {
        let mut args = vec![Path::new("--check")];
        if full {
            args.push(Path::new("--full"));
        }
        args.push(&tree);
        let out = Command::new(public_tree_script())
            .args(&args)
            .env(suzatary_cli::instance::ENV, &instance)
            .env("SUZATARY_BIN", bin)
            .env("SUZATARY_GUARD_PASSES", &passes)
            // A full gate sets it for every check it runs; this test chooses each check's mode.
            .env_remove("SUZATARY_GUARD_FULL")
            .output()
            .expect("public-tree.sh runs");
        let mut hits: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_owned)
            .collect();
        hits.sort();
        (out.status.code(), hits, stderr(&out))
    };
    let real = PathBuf::from(binary::path());
    let agree = |why: &str, hits: &[&str]| {
        let incremental = check(false, &real);
        let full = check(true, &real);
        assert_eq!(
            (incremental.0, &incremental.1),
            (full.0, &full.1),
            "{why}: the incremental check and the full one disagree: {}",
            incremental.2
        );
        assert_eq!(incremental.1, hits, "{why}");
        incremental.2
    };

    let first = agree("a first check", &[]);
    assert!(first.contains("reading 23 files; 0 passed"), "{first}");
    let second = check(false, &real);
    assert_eq!(second.0, Some(0));
    assert!(
        second.2.contains("reading 0 files; 23 passed"),
        "{}",
        second.2
    );

    std::fs::write(tree.join("note.txt"), "a note about zzperson\n").expect("a leak");
    agree("a file changes", &["note.txt:1"]);
    let again = check(false, &real);
    assert_eq!(again.1, ["note.txt:1"], "a hit is never kept as a pass");
    assert!(
        again.2.contains("reading 1 files; 22 passed"),
        "{}",
        again.2
    );
    std::fs::write(tree.join("note.txt"), "a note\n").expect("clean again");

    std::fs::write(data.join("local/personal-terms.txt"), "zzperson\nzzplain\n").expect("terms");
    let hits: Vec<String> = (0..20).map(|n| format!("clean{n}.txt:1")).collect();
    let mut sorted: Vec<&str> = hits.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    agree("a list gains a term an unchanged file holds", &sorted);
    std::fs::write(data.join("local/personal-terms.txt"), "zzperson\n").expect("terms");

    std::fs::write(&manifest, format!("{}  picture.png\n", digest(b"other"))).expect("manifest");
    agree(
        "the manifest no longer admits the picture",
        &["picture.png:0"],
    );

    // Another matcher is another rule: a program that answers as the real one, with other bytes.
    let other = scratch.join("matcher");
    suzatary_testkit::write_program(
        &other,
        format!(
            "#!/bin/sh\n# another matcher\nexec {} \"$@\"\n",
            real.display()
        )
        .as_bytes(),
    );
    let moved = check(false, &other);
    assert_eq!(
        (moved.0, moved.1),
        (Some(1), vec!["picture.png:0".to_owned()])
    );
    assert!(
        moved.2.contains("reading 23 files; 0 passed"),
        "{}",
        moved.2
    );
}

/// `prodrome draw`'s pictures pass the scan of a commit exactly when drawing the store at that
/// commit gives their bytes, and each refusal names the file and no word.
#[test]
#[allow(clippy::too_many_lines)]
fn door_2_admits_a_picture_by_drawing_the_store_again() {
    use prodrome_data::literal::Datetime;
    use suzatary_record::record::{MarkupSource, mk_authored};
    let scratch = Scratch::new("door-2");
    let instance = throwaway_deployment(&scratch);
    let roadmap = scratch.join("roadmap");
    let packages =
        std::env::var_os("TYPST_PACKAGE_PATH").expect("TYPST_PACKAGE_PATH: run in .#triage");
    let suzatary = |args: &[&std::ffi::OsStr]| {
        let out = binary::run(Path::new(binary::path()))
            .args(args)
            .env("TYPST_PACKAGE_PATH", &packages)
            .output()
            .expect("the binary runs");
        assert!(out.status.success(), "{args:?}: {}", stderr(&out));
        out
    };
    let os = |text: &str| std::ffi::OsString::from(text);
    suzatary(&[
        &os("prodrome"),
        &os("init"),
        &os("--public"),
        &os("--store"),
        roadmap.as_os_str(),
    ]);
    let add = |id: &str, body: &str, day: u32| {
        let at = Datetime::new(2026, 11, day, 9, 0, 0, 0).expect("an instant");
        let record = mk_authored(
            id,
            at,
            "assistant",
            "todo",
            at,
            MarkupSource::from_chain(body),
            prodrome_term::fpl::mk_flat(0.4).expect("a price"),
            Vec::new(),
            "",
            "",
            MarkupSource::escaped(""),
            None,
            Vec::new(),
            Vec::new(),
            "",
        )
        .expect("a record");
        suzatary_store::store::append_to(
            &prodrome_store::store::EventStore::new(
                &roadmap,
                prodrome_data::policy::Untrusted::none(),
            ),
            suzatary_record::record::GENESIS,
            record,
        )
        .expect("appends");
    };
    let draw = || {
        suzatary(&[
            &os("prodrome"),
            &os("draw"),
            &os("--store"),
            roadmap.as_os_str(),
            &os("--link"),
            &os("https://example.org/roadmap/"),
        ]);
    };
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&roadmap)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?}: {}", stderr(&out));
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    };
    let scan = |range: &str| {
        Command::new(repo().join("scripts/public-scan.sh"))
            .arg(&roadmap)
            .arg(range)
            .env(suzatary_cli::instance::ENV, &instance)
            .env("SUZATARY_BIN", binary::path())
            .env("TYPST_PACKAGE_PATH", &packages)
            .stdin(std::process::Stdio::null())
            .output()
            .expect("public-scan.sh runs")
    };
    git(&["init", "-q", "-b", "main"]);
    add("coldstart", "A cold start reads every object again", 1);
    draw();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "the first task"]);
    let first = (
        std::fs::read(roadmap.join("roadmap.svg")).expect("the picture"),
        std::fs::read(roadmap.join("roadmap-dark.svg")).expect("the dark picture"),
    );
    assert_ne!(first.0, first.1, "the two themes drew one picture");
    assert!(
        std::fs::read_to_string(roadmap.join("README.md"))
            .expect("the README")
            .contains("<a href=\"https://example.org/roadmap/\"><picture>"),
    );
    add("foldrun", "Keep the fold's reading across restarts", 2);
    draw();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "a second task"]);
    git(&["tag", "fresh"]);

    // The same store drawn again elsewhere, in another zone and language, gives the same bytes.
    let copy = scratch.join("copy");
    std::fs::create_dir_all(&copy).expect("a copy");
    let archive = Command::new("sh")
        .arg("-c")
        .arg("git -C \"$1\" archive HEAD | tar -x -C \"$2\"")
        .args(["sh", &roadmap.to_string_lossy(), &copy.to_string_lossy()])
        .output()
        .expect("archive runs");
    assert!(archive.status.success(), "{}", stderr(&archive));
    let again = binary::run(Path::new(binary::path()))
        .args(["prodrome", "draw", "--admissions", "--store"])
        .arg(&copy)
        .env("TYPST_PACKAGE_PATH", &packages)
        .env("TZ", "Pacific/Chatham")
        .env("LANG", "fr_FR.UTF-8")
        .output()
        .expect("the binary runs");
    assert!(again.status.success(), "{}", stderr(&again));
    let digests = Command::new("sha256sum")
        .args(["roadmap.svg", "roadmap-dark.svg"])
        .current_dir(&roadmap)
        .output()
        .expect("sha256sum runs");
    assert_eq!(
        String::from_utf8_lossy(&again.stdout),
        String::from_utf8_lossy(&digests.stdout)
    );

    let out = scan("main");
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));

    // One byte changed in a picture.
    let mut changed = std::fs::read(roadmap.join("roadmap.svg")).expect("the picture");
    let at = changed.len() / 2;
    changed[at] = if changed[at] == b'1' { b'2' } else { b'1' };
    std::fs::write(roadmap.join("roadmap.svg"), &changed).expect("a changed picture");
    git(&["commit", "-q", "-am", "a changed picture"]);
    let out = scan("fresh..main");
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(stderr(&out).contains("roadmap.svg:0"), "{}", stderr(&out));
    assert!(
        !stderr(&out).contains("roadmap-dark.svg:0"),
        "{}",
        stderr(&out)
    );
    git(&["reset", "-q", "--hard", "fresh"]);

    // A picture drawn before the object its commit adds.
    add("staleone", "A task the picture does not show", 3);
    git(&["add", "-A"]);
    git(&[
        "commit",
        "-q",
        "-m",
        "an object, and the pictures as they were",
    ]);
    let out = scan("fresh..main");
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    for picture in ["roadmap.svg:0", "roadmap-dark.svg:0"] {
        assert!(stderr(&out).contains(picture), "{}", stderr(&out));
    }
    assert!(
        !stderr(&out).contains("picture does not show"),
        "{}",
        stderr(&out)
    );
    git(&["reset", "-q", "--hard", "fresh"]);

    // An object door 1 would refuse, with its pictures drawn: refused by the object's words.
    add("zzperson", "Ask zzperson about the notes", 3);
    draw();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "a task with a term"]);
    let out = scan("fresh..main");
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(stderr(&out).contains("objects/"), "{}", stderr(&out));
    assert!(!stderr(&out).contains("roadmap.svg:0"), "{}", stderr(&out));
    assert!(!stderr(&out).contains("zzperson"), "{}", stderr(&out));
    git(&["reset", "-q", "--hard", "fresh"]);

    // The redraw reads the commit alone: a link anywhere in a chartered tree is a hit by its path.
    std::os::unix::fs::symlink("/etc/hostname", roadmap.join("elsewhere")).expect("a link");
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "a link"]);
    let out = scan("fresh..main");
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("elsewhere:0 is not a file"),
        "{}",
        stderr(&out)
    );
    git(&["reset", "-q", "--hard", "fresh"]);

    // The commit's own attributes change nothing the redraw reads: with its objects export-ignored,
    // its pictures are still the store's.
    let attributes = roadmap.join(".gitattributes");
    let mut text = std::fs::read_to_string(&attributes).expect("init's attributes");
    text.push_str("objects/** export-ignore\n");
    std::fs::write(&attributes, text).expect("an export-ignore");
    git(&["commit", "-q", "-am", "objects export-ignored"]);
    let out = scan("fresh..main");
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    git(&["reset", "-q", "--hard", "fresh"]);

    // An object written past door 1 whose body builds a listed word from parts: door 2 reads what
    // it draws, and names the reading's file, never the word.
    add("zzbuilt", r#"Ask #("zz" + "person") about the notes"#, 3);
    draw();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "a task that draws a term"]);
    let out = scan("fresh..main");
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(stderr(&out).contains(".py.texts:"), "{}", stderr(&out));
    assert!(!stderr(&out).contains("zzperson"), "{}", stderr(&out));
    git(&["reset", "-q", "--hard", "fresh"]);

    // A body that builds a listed word only where it sees its page's headings: door 2 reads it
    // alone, as door 1 does, and passes it, and the pages of the commit never draw the word.
    add(
        "zzshed",
        r#"Sort the shed #context if query(heading).len() > 0 [#("zz" + "person")]"#,
        3,
    );
    draw();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "a task that sees its page"]);
    let out = scan("fresh..main");
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let site = scratch.join("site");
    suzatary(&[
        &os("prodrome"),
        &os("pages"),
        &os("--store"),
        roadmap.as_os_str(),
        &os("--at"),
        &os("2030-01-01"),
        &os("--into"),
        site.as_os_str(),
    ]);
    let page = std::fs::read_to_string(site.join("todo/zzshed.html")).expect("the page");
    assert!(
        page.contains("Sort the shed") && !page.contains("zzperson"),
        "{page}"
    );
    git(&["reset", "-q", "--hard", "fresh"]);

    // A body the closed world refuses (`plugin`) or stops (a loop past its child's CPU cap) is
    // drawn as text and refused by its path, as door 1 would; one that breaks a page is taken.
    add("aplugin", "Load #plugin(bytes(()))", 4);
    add("aloop", "Count #for i in range(1000000000) {}", 4);
    add("apage", "Before #pagebreak() after", 4);
    draw();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "bodies the closed world refuses"]);
    let out = scan("fresh..main");
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert_eq!(
        stderr(&out)
            .matches(".py:0 holds markup that does not draw in the closed world")
            .count(),
        2,
        "{}",
        stderr(&out)
    );
    assert!(!stderr(&out).contains("roadmap.svg:0"), "{}", stderr(&out));
}

/// A text the train posts is read by the tree's own rules over a tree of one file named `text`
/// (the train's `outbound::Text`): the commit messages it writes for a row and for a gate
/// branch pass, and a text that holds a term, an address or an encoded blob is refused by its line
/// or as a whole, and never printed.
#[test]
fn public_tree_guard_reads_a_text_as_a_tree_of_one_file() {
    use base64::Engine as _;
    if !a_checkout("public_tree_guard_reads_a_text_as_a_tree_of_one_file") {
        return;
    }
    let scratch = Scratch::new("public-tree-text");
    let instance = throwaway_deployment(&scratch);
    let sha = "0123456789abcdef0123456789abcdef01234567";
    let row = format!(
        "Publish 0123456789ab\n\nSource: {sha}\nSkipped: {sha}\nAdmitted: .gitleaksignore\n\
         Admitted: app/a/tests/k.pem\nAdmitted: scripts/secret-rules.toml\n\
         Moved: app/a/tests/k.pem -> app/b/tests/k.pem\n"
    );
    let gate = format!("Gate 0123456789ab, 2026-11-29T01:02:03.123456789Z\n\nGate: {sha}\n");
    let check = format!("Check #12 0123456789ab, 2026-11-29T01:02:03.000000001Z\n\nCheck: {sha}\n");
    let blob = base64::engine::general_purpose::STANDARD.encode("a vector of bytes, ".repeat(16));
    let cases: [(&str, String, &[&str]); 6] = [
        ("row", row, &[]),
        ("gate", gate, &[]),
        ("check", check, &[]),
        (
            "term",
            "a subject\n\na zzperson trailer\n".to_owned(),
            &["text:3"],
        ),
        (
            "address",
            concat!("a subject\n\nmail zz@realm", "ail.com\n").to_owned(),
            &["text:3"],
        ),
        ("blob", format!("a subject\n\n{blob}\n"), &["text:0"]),
    ];
    for (name, words, hits) in cases {
        let dir = scratch.join(name);
        std::fs::create_dir_all(&dir).expect("a dir");
        std::fs::write(dir.join("text"), &words).expect("a text");
        let out = public_tree(
            &[Path::new("--check"), Path::new("--strict"), &dir],
            Some(&instance),
        );
        let said: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(said, hits.to_vec(), "{name}: {}", stderr(&out));
        assert_eq!(
            out.status.code(),
            Some(i32::from(!hits.is_empty())),
            "{name}"
        );
        let printed = format!("{said:?}{}", stderr(&out)).to_lowercase();
        assert!(!printed.contains("zzperson"), "{name}: {printed}");
    }
}

/// `scripts/pr-scan.sh <pr>` reads what a pull request adds to master and its description, and
/// names each hit by its place alone: a file and line, or the description's line. A pull request
/// origin lacks is a scan that did not run (2), never a clean one.
#[test]
fn pr_scan_names_the_place_of_each_hit_and_never_the_term() {
    let scratch = Scratch::new("pr-scan");
    let instance = throwaway_deployment(&scratch);
    let (origin, work) = (scratch.join("origin.git"), scratch.join("work"));
    let git = |dir: &Path, args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?}: {}", stderr(&out));
    };
    git(
        &scratch,
        &["init", "-q", "--bare", "-b", "master", "origin.git"],
    );
    git(&scratch, &["init", "-q", "-b", "master", "work"]);
    git(
        &work,
        &["remote", "add", "origin", &origin.display().to_string()],
    );
    std::fs::write(work.join("start.md"), "nothing\n").expect("a file");
    git(&work, &["add", "."]);
    git(&work, &["commit", "-q", "-m", "start"]);
    git(&work, &["push", "-q", "origin", "master"]);
    git(&work, &["checkout", "-q", "-b", "change"]);
    std::fs::write(work.join("note.md"), "a line\na note about zzperson\n").expect("a term");
    git(&work, &["add", "."]);
    git(&work, &["commit", "-q", "-m", "a quiet message"]);
    git(&work, &["push", "-q", "origin", "HEAD:refs/pull/7/head"]);
    git(&work, &["checkout", "-q", "master"]);
    let gh = suzatary_testkit::fake_program(
        &scratch.join("bin"),
        "gh",
        "#!/bin/sh\nprintf 'A title\\n\\nsome words\\nnames zzcontext here\\n'\n",
    );
    let path = format!(
        "{}:{}",
        gh.parent().expect("the stub's directory").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let scan = |pr: &str| {
        Command::new(repo().join("scripts/pr-scan.sh"))
            .arg(pr)
            .current_dir(&work)
            .env(suzatary_cli::instance::ENV, &instance)
            .env("SUZATARY_BIN", binary::path())
            .env("PATH", &path)
            .stdin(std::process::Stdio::null())
            .output()
            .expect("pr-scan.sh runs")
    };
    let out = scan("7");
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), stderr(&out));
    assert_eq!(out.status.code(), Some(1), "{said}");
    for place in ["note.md:2", "pull-request: description:4"] {
        assert!(said.contains(place), "{place}: {said}");
    }
    for term in ["zzperson", "zzcontext"] {
        assert!(!said.contains(term), "the scan prints {term}: {said}");
    }
    let unknown = scan("8");
    assert_eq!(unknown.status.code(), Some(2), "{}", stderr(&unknown));
}

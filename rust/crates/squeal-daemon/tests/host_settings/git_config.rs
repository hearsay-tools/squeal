//! `core.worktree` in a common dir's `config` of any size (row 032-402): TypeScript reads the
//! file whole, so a config over 1 MiB, a line over 1 MiB or a value over 1 MiB that names a real
//! root keeps the submodule's checkout as the repository key and its project cap.

use crate::fixture::*;
use squeal_daemon::host_pool::settings::repository_root;
use std::path::PathBuf;

const MIB: usize = 1 << 20;

/// `[branch]` sections, as many as a large repository keeps, past `bytes`.
pub fn branches(bytes: usize) -> String {
    let mut out = String::new();
    let mut n = 0;
    while out.len() <= bytes {
        out.push_str(&format!(
            "[branch \"topic/b-{n:06}\"]\n\tremote = origin\n\tmerge = refs/heads/topic/b-{n:06}\n"
        ));
        n += 1;
    }
    out
}

/// The submodule's common config as git wrote it, without its `core.worktree` line.
fn base(l: &Layouts) -> String {
    let text = std::fs::read_to_string(l.submodule().common.join("config")).unwrap();
    text.lines()
        .filter(|line| !line.trim_start().starts_with("worktree"))
        .map(|line| format!("{line}\n"))
        .collect()
}

/// A config variant and whether it names the checkout (`super/m`), or else the common dir.
pub struct Variant {
    pub name: &'static str,
    pub text: String,
    pub names_checkout: bool,
}

/// Configs over 1 MiB, or with a line, a whitespace run or a value over 1 MiB, each with the
/// `core.worktree` placement under test. `pad(text, start)` starts `text` at byte `start`, so a
/// character or run straddles the 64 KiB read boundary.
pub fn variants(l: &Layouts) -> Vec<Variant> {
    let base = base(l);
    let big = branches(MIB + MIB / 4);
    let ws = |n: usize| " ".repeat(n);
    let pad = |text: &str, start: usize| {
        let out = format!("{base}#{}\n{text}", "x".repeat(start - base.len() - 2));
        assert_eq!(out.len() - text.len(), start);
        out
    };
    let v = |name, text: String, names_checkout| Variant {
        name,
        text,
        names_checkout,
    };
    vec![
        v(
            "worktree last",
            format!("{base}{big}[core]\n\tworktree = ../../../m\n"),
            true,
        ),
        v(
            "worktree first",
            format!("{base}[core]\n\tworktree = ../../../m\n{big}"),
            true,
        ),
        v(
            "a line over 1 MiB before it",
            format!(
                "{base}# {}\n[core]\nworktree = ../../../m\n",
                "y".repeat(MIB + 7)
            ),
            true,
        ),
        v(
            "whitespace runs over 1 MiB around every token",
            format!(
                "{base}{w}[{w}CoRe{w}]\n{w}WORKTREE{w}={w}../../../m{w}\r\n",
                w = ws(MIB + 3)
            ),
            true,
        ),
        v(
            "a value over 1 MiB of `./`",
            format!("{base}[core]\nworktree = {}../../../m\n", "./".repeat(MIB)),
            true,
        ),
        v(
            "a deep value popped back, quoted",
            format!(
                "{base}[core]\nworktree = \"{}{}../../../m\"\n",
                "d/".repeat(MIB / 2),
                "../".repeat(MIB / 2)
            ),
            true,
        ),
        v(
            "a surviving path past PATH_MAX",
            format!(
                "{base}[core]\nworktree = ../../../m/{}\n",
                "d/".repeat(4096)
            ),
            false,
        ),
        v(
            "a line terminator inside the first value",
            format!("{base}{big}[core]\nworktree = ../\rx\nworktree = ../../../m\n"),
            true,
        ),
        v(
            "a no-break space across a read boundary",
            pad("[core]\n\u{A0}worktree = ../../../m\n", 65535 - 7),
            true,
        ),
        v(
            "a line separator across a read boundary",
            pad("[core]\nworktree = ../../../m/\u{2028}/..\n", 65535 - 29),
            false,
        ),
        // A component of 16 KiB of spaces, past the 4096-byte path bound, popped again. Not
        // 1 MiB: TypeScript's `(.*?)\s*$` backtracks over an inner whitespace run in quadratic
        // time (1 MiB kept Node at full CPU for minutes); the unit tests take longer runs.
        v(
            "a popped component of 16 KiB of spaces across a read boundary",
            pad(
                &format!("[core]\nworktree = ../../../m/{}/..\n", ws(16 * 1024)),
                60_000,
            ),
            true,
        ),
        v(
            "interior spaces across a read boundary",
            pad("[core]\nworktree = ../../../m/a    b/..\n", 65536 - 32),
            true,
        ),
    ]
}

fn sub_checkout(l: &Layouts) -> PathBuf {
    std::fs::canonicalize(l.tmp.path("super/m")).unwrap()
}

fn write_config(l: &Layouts, text: &str) {
    std::fs::write(l.submodule().common.join("config"), text).unwrap();
}

#[test]
fn a_large_common_config_keeps_the_submodule_checkout_as_the_key() {
    let l = Layouts::new("large-config");
    let s = l.submodule_linked();
    for v in variants(&l) {
        write_config(&l, &v.text);
        let want = if v.names_checkout {
            sub_checkout(&l)
        } else {
            s.common.clone()
        };
        assert_eq!(repository_root(&s.root, &s.common), want, "{}", v.name);
        // The main checkout is its own git dir's worktree: no config read decides it.
        assert_eq!(
            repository_root(&l.submodule().root, &s.common),
            l.tmp.path("super/m"),
            "{}",
            v.name
        );
    }
}

#[test]
fn the_project_cap_of_the_checkout_holds_with_a_large_config() {
    let l = Layouts::new("large-cap");
    let s = l.submodule_linked();
    write_config(&l, &variants(&l)[0].text);
    let xdg = l.tmp.path("xdg");
    let sub = l.tmp.path("super/m");
    l.tmp.write(
        "xdg/squeal/config.json",
        &format!(
            r#"{{"capacity":{{"projects":{{"{}":{{"slots":2}}}}}}}}"#,
            sub.display()
        ),
    );
    let env = Env::new(&l.tmp.path("home")).set("XDG_CONFIG_HOME", xdg.to_str().unwrap());
    let project = settings(&s, &env, 8).config.project.unwrap();
    assert_eq!(
        (project.id, project.slots),
        (sub_checkout(&l).display().to_string(), 2)
    );
}

#[test]
fn a_symlinked_missing_or_directory_config() {
    let l = Layouts::new("config-kinds");
    let s = l.submodule_linked();
    let config = s.common.join("config");
    let elsewhere = l.tmp.write("elsewhere/config", &variants(&l)[0].text);
    std::fs::remove_file(&config).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &config).unwrap();
    assert_eq!(
        repository_root(&s.root, &s.common),
        sub_checkout(&l),
        "a link is followed"
    );
    std::fs::remove_file(&config).unwrap();
    assert_eq!(repository_root(&s.root, &s.common), s.common, "missing");
    std::fs::create_dir(&config).unwrap();
    assert_eq!(repository_root(&s.root, &s.common), s.common, "a directory");
}

#[test]
fn other_layouts_with_a_large_config_keep_their_key() {
    let l = Layouts::new("large-others");
    let big = branches(MIB + MIB / 4);
    let real = |rel: &str| std::fs::canonicalize(l.tmp.path(rel)).unwrap();
    for (tree, want) in [
        (l.main(), l.tmp.path("main")),
        (l.linked(), real("main")),
        (l.bare(), real("bare.git")),
        (l.separate(), l.tmp.path("sep-main")),
        (l.separate_linked(), real("sep.git")),
    ] {
        let config = tree.common.join("config");
        let text = std::fs::read_to_string(&config).unwrap();
        std::fs::write(&config, format!("{text}{big}")).unwrap();
        assert_eq!(repository_root(&tree.root, &tree.common), want, "{tree:?}");
    }
}

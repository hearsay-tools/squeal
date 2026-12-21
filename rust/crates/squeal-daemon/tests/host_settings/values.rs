//! The settings' numbers from the worktree's own environment: CPU count, default and cut host
//! slots, project cap by repository key, background share, log and the one note.

use crate::fixture::*;
use squeal_scheduler::capacity::host::{Config, Project};

fn config_under(tmp: &Tmp, dir: &str, text: &str) {
    tmp.write(&format!("{dir}/squeal/config.json"), text);
}

#[test]
fn a_one_cpu_host_without_a_config_gets_one_slot() {
    let l = Layouts::new("one-cpu");
    let env =
        Env::new(&l.tmp.path("home")).set("XDG_CONFIG_HOME", l.tmp.path("xdg").to_str().unwrap());
    let s = settings(&l.main(), &env, 1);
    let want = Config {
        id: "wt-1".into(),
        host_slots: 1,
        cpus: 1,
        background_share: 0.75,
        project: None,
        log: true,
    };
    assert_eq!((s.config, s.note), (want, None));
    assert_eq!(s.path, l.tmp.path("xdg/squeal/config.json"));
    assert_eq!(settings(&l.main(), &env, 8).config.host_slots, 7);
}

#[test]
fn the_worktree_environment_names_the_config_never_the_shell() {
    let l = Layouts::new("env");
    let t = &l.tmp;
    config_under(t, "xdg", r#"{"capacity":{"hostSlots":2}}"#);
    config_under(t, "home/.config", r#"{"capacity":{"hostSlots":3}}"#);
    config_under(t, "fallback/.config", r#"{"capacity":{"hostSlots":4}}"#);
    let (xdg, home) = (t.path("xdg"), t.path("home"));
    let slots = |env: Env| settings(&l.main(), &env, 8).config.host_slots;
    let fallback = t.path("fallback");
    let with_home = || Env::new(&fallback).set("HOME", home.to_str().unwrap());
    assert_eq!(
        slots(with_home().set("XDG_CONFIG_HOME", xdg.to_str().unwrap())),
        2
    );
    // An XDG_CONFIG_HOME that is relative or empty is ignored, as the XDG specification says.
    assert_eq!(slots(with_home().set("XDG_CONFIG_HOME", "xdg")), 3);
    assert_eq!(slots(with_home().set("XDG_CONFIG_HOME", "")), 3);
    // An unset or empty HOME: the registration's home, not this process's.
    assert_eq!(slots(Env::new(&fallback)), 4);
    assert_eq!(slots(Env::new(&fallback).set("HOME", "")), 4);
}

#[test]
fn worktrees_of_one_repository_share_its_project_cap() {
    let l = Layouts::new("projects");
    let t = &l.tmp;
    let main = std::fs::canonicalize(t.path("main")).unwrap();
    let text = format!(
        r#"{{"capacity":{{"hostSlots":6,"projects":{{"{}":{{"slots":3}},"{}":{{"slots":99}},"{}":{{"slots":2}}}}}}}}"#,
        main.display(),
        std::fs::canonicalize(t.path("bare.git")).unwrap().display(),
        t.path("super/m").display(),
    );
    config_under(t, "xdg", &text);
    let env = Env::new(&t.path("home")).set("XDG_CONFIG_HOME", t.path("xdg").to_str().unwrap());
    let project = |tree: Tree| settings(&tree, &env, 8).config.project;
    let named = |id: &std::path::Path, slots| {
        Some(Project {
            id: id.display().to_string(),
            slots,
        })
    };
    assert_eq!(project(l.main()), named(&main, 3));
    assert_eq!(project(l.linked()), named(&main, 3));
    // A cap above the host's slots is the host's slots; the bare common dir is the key.
    let bare = std::fs::canonicalize(t.path("bare.git")).unwrap();
    assert_eq!(project(l.bare()), named(&bare, 6));
    assert_eq!(project(l.submodule_linked()), named(&t.path("super/m"), 2));
    assert_eq!(project(l.separate()), None, "no entry, no cap");
}

#[test]
fn extreme_values_are_cut_to_the_cpus_with_one_note() {
    let l = Layouts::new("extreme");
    let t = &l.tmp;
    let text = format!(
        r#"{{"capacity":{{"hostSlots":1e300,"backgroundShare":0,"projects":{{"{}":{{"slots":1e300}}}}}}}}"#,
        t.path("main").display()
    );
    config_under(t, "xdg", &text);
    let env = Env::new(&t.path("home")).set("XDG_CONFIG_HOME", t.path("xdg").to_str().unwrap());
    let s = settings(&l.main(), &env, 4);
    assert_eq!((s.config.host_slots, s.config.background_share), (4, 0.0));
    assert_eq!(s.config.project.unwrap().slots, 4);
    let note = s.note.clone().unwrap();
    assert_eq!(
        note,
        format!(
            "{}: \"capacity.hostSlots\" 1e+300 is above the CPU count, 4; it is cut to 4",
            s.path.display()
        )
    );
}

#[test]
fn the_note_is_said_once_against_the_newest_stored_note() {
    let l = Layouts::new("note");
    let t = &l.tmp;
    config_under(t, "xdg", r#"{"capacity":{"hostSlots":"4"}}"#);
    let env = Env::new(&t.path("home")).set("XDG_CONFIG_HOME", t.path("xdg").to_str().unwrap());
    let s = settings(&l.main(), &env, 8);
    let note = s.note.clone().unwrap();
    assert!(note.ends_with("\"capacity.hostSlots\" must be a positive integer, got \"4\"; the defaults apply in their place"));
    assert_eq!(s.config.host_slots, 7);
    assert_eq!(s.note_after(None), Some(note.as_str()));
    assert_eq!(
        s.note_after(Some(note.as_str())),
        None,
        "the store already says it"
    );
    assert_eq!(s.note_after(Some("an older note")), Some(note.as_str()));
    config_under(t, "xdg", r#"{"capacity":{"hostSlots":4}}"#);
    assert_eq!(
        settings(&l.main(), &env, 8).note_after(Some(&note)),
        None,
        "fixed: nothing to say"
    );
}

#[test]
fn a_fifo_user_config_refuses_the_registration_with_its_path_and_a_remedy() {
    let l = Layouts::new("fifo");
    let t = &l.tmp;
    let path = t.path("xdg/squeal/config.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &path,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o600),
        0,
    )
    .unwrap();
    let env = Env::new(&t.path("home")).set("XDG_CONFIG_HOME", t.path("xdg").to_str().unwrap());
    let error = try_settings(&l.main(), &env, 8).unwrap_err();
    assert_eq!(
        error.to_string(),
        format!(
            "personal settings file {} is a FIFO (named pipe), not a regular file; Squeal will \
             not guess host limits without it, so work that needs them is refused. Replace it \
             with a regular JSON file, or remove it to use the defaults.",
            path.display()
        )
    );
}

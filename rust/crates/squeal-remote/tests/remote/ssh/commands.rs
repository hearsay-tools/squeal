use super::*;
use squeal_json::{JsString, quote_js};
use squeal_remote::commands_there::*;

fn needs(s: &str) -> CommandNeeds {
    command_needs(&squeal_json::parse(s).unwrap()).unwrap()
}

#[derive(Default)]
struct Look {
    asked: Vec<String>,
}
impl CommandLook for Look {
    fn missing(&mut self, commands: &[JsString]) -> Result<Vec<JsString>, String> {
        assert!(!commands.is_empty());
        Ok(commands
            .iter()
            .filter(|s| !matches!(s.as_str(), Some("git" | "no-local")))
            .cloned()
            .collect())
    }
    fn version_here(&mut self, name: &JsString, arg: &JsString) -> Option<JsString> {
        (name == "git").then(|| if arg == "-v" { "same" } else { "git 2.51" }.into())
    }
    fn version(&mut self, name: &JsString, arg: &JsString) -> Result<JsString, String> {
        self.asked.push(format!("{name} {arg}"));
        Ok(if arg == "-v" { "same" } else { "git 2.43" }.into())
    }
}

fn facts(required: &CommandNeeds) -> CommandsThere {
    commands_there(required, &mut Look::default()).unwrap()
}

#[test]
fn global_missing_or_differing_refuses_once_but_globs_only_route() {
    for input in [
        r#"["git","python3","python3"]"#,
        r#"{"web/**":["chrome"],"*":["python3"]}"#,
    ] {
        assert_eq!(
            commands_there(&needs(input), &mut Look::default()),
            Err(CommandError::Refusal(
                "tests need python3; not found on PATH there".into()
            ))
        );
    }
    assert_eq!(facts(&needs("[]")), CommandsThere::default());
    assert_eq!(facts(&needs(r#"["git"]"#)).checked, ["git"]);
    let v = needs(
        r#"{"*":[{"command":"git","version":"--version"},{"command":"git","version":"--version"}],"b/**":[{"command":"git","version":"-v"}]}"#,
    );
    assert_eq!(
        commands_there(&v, &mut Look::default()).unwrap_err(),
        CommandError::Refusal(
            r#"tests need the same version of git "git 2.43" there, "git 2.51" here"#.into()
        )
    );
    let req = needs(r#"{"web/**":["chrome","git"],"*":["git"]}"#);
    let f = facts(&req);
    assert_eq!(f.checked, ["git", "chrome"]);
    assert_eq!(f.missing, ["chrome"]);
    let route = command_route(&req, Some(&f), "vm");
    assert_eq!(route.globs, ["web/**"]);
    assert_eq!(
        route.text.unwrap(),
        "vm lacks chrome for web/**; these files run here; add it to remote.setup"
    );
    assert!(!route.provisional);
}

#[test]
fn measured_once_per_argument_plain_needs_and_missing_here_do_not_compare() {
    let req = needs(
        r#"{"*":["git",{"command":"git","version":"-v"}],"plain":["git"],"a/**":[{"command":"git","version":"--version"},"ffmpeg"],"b/**":[{"command":"git","version":"-v"},{"command":"no-local","version":"-v"}]}"#,
    );
    let mut look = Look::default();
    let f = commands_there(&req, &mut look).unwrap();
    assert_eq!(look.asked, ["git -v", "git --version"]);
    assert_eq!(f.versions.len(), 3);
    assert_eq!(
        (f.versions[2].here.as_ref(), f.versions[2].there.as_ref()),
        (None, None)
    );
    let route = command_route(&req, Some(&f), "vm");
    assert_eq!(route.globs, ["a/**"]);
    assert_eq!(
        route.text.unwrap(),
        r#"vm lacks ffmpeg for a/**; vm has git "git 2.43", this machine "git 2.51", for a/**; these files run here; add them to remote.setup"#
    );
    assert!(!route.provisional);
}

#[test]
fn policy_reload_uses_connect_facts_not_globs() {
    let req = needs(r#"{"old":["chrome"],"*":["git"]}"#);
    let f = facts(&req);
    assert_eq!(
        command_route(&req, None, "vm"),
        CommandRoute {
            globs: vec!["old".into()],
            text: None,
            provisional: true
        }
    );
    assert_eq!(
        command_route(&needs(r#"["git"]"#), None, "vm"),
        CommandRoute::default()
    );
    let moved = command_route(&needs(r#"{"new":["chrome"]}"#), Some(&f), "vm");
    assert_eq!(moved.globs, ["new"]);
    assert!(!moved.provisional);
    let required =
        needs(r#"{"*":["git","python3"],"web":[{"command":"git","version":"--version"}]}"#);
    let r = command_route(&required, Some(&f), "vm");
    assert_eq!(r.globs, ["**", "web"]);
    assert!(r.provisional);
    assert_eq!(
        r.text.unwrap(),
        "python3 not yet looked for on vm for every test file; git --version not yet looked for on vm for web; these files run here until it connects again"
    );
}

#[test]
fn ssh_looks_on_remote_path_and_compares_first_lines_even_on_nonzero_exit() {
    let l = login("unset LOCAL; exec /bin/sh -c \"$7\"");
    executable(
        l.root.path(),
        "tool",
        r#"[ "$#" = 1 ] || exit 255
printf '\n   %s:%s    \r\nnext\n' "${LOCAL:-remote}" "$1" >&2; exit 7"#,
    );
    let p = places();
    let mut look = ssh_look(&l.env, &l.target, &p, RunOptions::new(5000));
    let req = needs(r#"{"web":[{"command":"tool","version":"v ' $HOME"},"no-such-tool"]}"#);
    let found = commands_there(&req, &mut look).unwrap();
    assert_eq!(found.missing, ["no-such-tool"]);
    assert_eq!(found.versions[0].here, Some("yes:v ' $HOME".into()));
    assert_eq!(found.versions[0].there, Some("remote:v ' $HOME".into()));
}

#[test]
fn transport_and_malformed_results_are_not_refusals() {
    let l = login("echo '[\"unexpected\"]'");
    let p = places();
    let mut look = ssh_look(&l.env, &l.target, &p, RunOptions::new(5000));
    let err = commands_there(&needs(r#"["tool"]"#), &mut look).unwrap_err();
    assert!(
        matches!(err,CommandError::Probe(s) if s.starts_with("could not look for tool on box: its Node printed"))
    );
    executable(l.root.path(), "ssh", "echo disconnected >&2; exit 255");
    assert_eq!(
        look.version(&"tool".into(), &"--version".into())
            .unwrap_err(),
        "could not run tool --version on box: disconnected"
    );
}

fn policy_needs(commands: &str) -> CommandNeeds {
    use squeal_policy::{ConfigFile, LoadedPolicy};
    let input = format!(r#"{{"requires":{{"commands":{commands}}}}}"#);
    let value = squeal_json::parse(&input).unwrap();
    let policy = LoadedPolicy::of(&ConfigFile::Object(value.as_object().unwrap().clone()));
    assert!(policy.problems.is_empty(), "{:?}", policy.problems);
    command_needs(&policy.policy.get("requires").unwrap()["commands"]).unwrap()
}

#[test]
fn lone_surrogate_glob_keeps_global_checks_and_reload_routes() {
    let l = login("echo '[\"git\"]'");
    let p = places();
    let mut look = ssh_look(&l.env, &l.target, &p, RunOptions::new(5000));
    let required = policy_needs(r#"{"*":["git"],"\ud800":["node"]}"#);
    assert_eq!(required.names(), ["git", "node"]);
    assert_eq!(
        commands_there(&required, &mut look),
        Err(CommandError::Refusal(
            "tests need git; not found on PATH there".into()
        ))
    );
    let connected = facts(&policy_needs(r#"{"old":["node"],"*":["git"]}"#));
    let route = command_route(&required, Some(&connected), "vm");
    assert!(!route.provisional);
    let glob = JsString::from_utf16(vec![0xd800]);
    assert_eq!(
        command_route(&required, None, "vm").globs,
        std::slice::from_ref(&glob)
    );
    assert_eq!(route.globs, [glob]);
    assert_eq!(
        quote_js(&route.text.unwrap()),
        r#""vm lacks node for \ud800; these files run here; add it to remote.setup""#
    );
}

#[test]
fn policy_names_and_version_arguments_do_not_alias_replacement_characters() {
    let required = policy_needs(
        r#"{"test":["\ud800","�",{"command":"git","version":"\udfff"},{"command":"git","version":"�"}]}"#,
    );
    let connected = facts(&required);
    assert_eq!(connected.checked.len(), 3);
    assert_eq!(
        connected.missing,
        [JsString::from_utf16(vec![0xd800]), "�".into()]
    );
    assert_eq!(connected.versions.len(), 2);
    assert_eq!(
        connected.versions[0].version,
        JsString::from_utf16(vec![0xdfff])
    );
    assert_eq!(connected.versions[1].version, "�");
}

#[test]
fn split_stderr_surrogate_refuses_a_replacement_character_version() {
    let suffix = "a".repeat(3999);
    let l = login(&format!(
        r#"case "$7" in
        'localstub --version') printf '🙂{suffix}' >&2 ;;
        *) echo '[]' ;;
    esac"#
    ));
    executable(
        l.root.path(),
        "localstub",
        &format!("printf '\u{fffd}{suffix}'"),
    );
    let p = places();
    let mut look = ssh_look(&l.env, &l.target, &p, RunOptions::new(5000));
    let req = policy_needs(r#"{"*":[{"command":"localstub","version":"--version"}]}"#);
    let Err(CommandError::Refusal(text)) = commands_there(&req, &mut look) else {
        panic!("split low surrogate must differ from U+FFFD");
    };
    assert_eq!(
        text,
        JsString::from(format!(
            r#"tests need the same version of localstub "\ude42{suffix}" there, "�{suffix}" here"#
        ))
    );
}

#[test]
fn split_tail_keeps_first_line_units_for_file_version_facts_and_route() {
    // 4001 units. Trimming before slicing would keep the whole smiley.
    let tail = format!("🙂v\u{feff}\r\n{}  ", "b".repeat(3993));
    let l = login(&format!(
        r#"case "$7" in
        'tool -v') printf '{tail}' >&2 ;;
        *) echo '[]' ;;
    esac"#
    ));
    executable(l.root.path(), "tool", "echo v");
    let p = places();
    let mut look = ssh_look(&l.env, &l.target, &p, RunOptions::new(5000));
    let req = policy_needs(r#"{"test":[{"command":"tool","version":"-v"}]}"#);
    let connected = commands_there(&req, &mut look).unwrap();
    assert_eq!(
        connected.versions[0].there,
        Some(JsString::from_utf16(vec![0xde42, b'v' as u16]))
    );
    let route = command_route(&req, Some(&connected), "vm");
    assert_eq!(
        route.text.unwrap(),
        r#"vm has tool "\ude42v", this machine "v", for test; these files run here; add it to remote.setup"#
    );
}

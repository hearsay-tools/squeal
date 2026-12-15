use super::*;
use squeal_remote::commands_there::*;

fn needs(s: &str) -> CommandNeeds {
    command_needs(&squeal_json::parse(s).unwrap()).unwrap()
}

#[derive(Default)]
struct Look {
    asked: Vec<String>,
}
impl CommandLook for Look {
    fn missing(&mut self, commands: &[String]) -> Result<Vec<String>, String> {
        assert!(!commands.is_empty());
        Ok(commands
            .iter()
            .filter(|s| !matches!(s.as_str(), "git" | "no-local"))
            .cloned()
            .collect())
    }
    fn version_here(&mut self, name: &str, arg: &str) -> Option<String> {
        (name == "git").then(|| if arg == "-v" { "same" } else { "git 2.51" }.into())
    }
    fn version(&mut self, name: &str, arg: &str) -> Result<String, String> {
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
    let mut look = ssh_look(&l.env, &l.target, &p, 5000);
    let req = needs(r#"{"web":[{"command":"tool","version":"v ' $HOME"},"no-such-tool"]}"#);
    let found = commands_there(&req, &mut look).unwrap();
    assert_eq!(found.missing, ["no-such-tool"]);
    assert_eq!(found.versions[0].here.as_deref(), Some("yes:v ' $HOME"));
    assert_eq!(found.versions[0].there.as_deref(), Some("remote:v ' $HOME"));
}

#[test]
fn transport_and_malformed_results_are_not_refusals() {
    let l = login("echo '[\"unexpected\"]'");
    let p = places();
    let mut look = ssh_look(&l.env, &l.target, &p, 5000);
    let err = commands_there(&needs(r#"["tool"]"#), &mut look).unwrap_err();
    assert!(
        matches!(err,CommandError::Probe(s) if s.starts_with("could not look for tool on box: its Node printed"))
    );
    executable(l.root.path(), "ssh", "echo disconnected >&2; exit 255");
    assert_eq!(
        look.version("tool", "--version").unwrap_err(),
        "could not run tool --version on box: disconnected"
    );
}

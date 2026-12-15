use super::*;
use squeal_remote::git_version::*;

#[test]
fn git_floor_ignores_patch_but_not_major_or_minor() {
    assert_eq!(
        parse_git_version("git version 2.39.5 (Apple Git-154)"),
        Some([2, 39, 5])
    );
    assert_eq!(
        parse_git_version("git version 2.45.windows.1"),
        Some([2, 45, 0])
    );
    assert_eq!(parse_git_version("command not found"), None);
    let check =
        |git: &str| git_version_refusal(RemoteGit::Reported(git), Some("git version 2.43.7"));
    for git in ["2.43.0", "2.43.8", "2.56.1", "3.0.0"] {
        assert_eq!(check(git), None);
    }
    assert!(check("1.99.0").is_some());
    assert_eq!(
        check("git version 2.39.5").unwrap(),
        "git 2.39.5 on the remote is older than 2.43.7 here; upgrade Git on the remote or disable the remote lane"
    );
    assert_eq!(
        check("oops").unwrap(),
        "git on the remote printed \"oops\" (2.43.7 here)"
    );
    assert!(
        check(&format!("{}🙂", "x".repeat(79)))
            .unwrap()
            .contains("\\ud83d")
    );
}

#[test]
fn distinguish_missing_unreported_and_unreadable() {
    assert_eq!(
        git_version_refusal(RemoteGit::Missing, Some("2.43")).unwrap(),
        "git is not installed on the remote (2.43.0 here)"
    );
    assert_eq!(
        git_version_refusal(RemoteGit::Unreported, Some("2.43")),
        None
    );
    assert_eq!(git_version_refusal(RemoteGit::Missing, None), None);
    assert_eq!(
        git_version_refusal(RemoteGit::Missing, Some("unreadable")),
        None
    );
}

#[test]
fn read_the_registrations_git_once() {
    let l = login("exit 1");
    let git = LocalGit::new(&l.env);
    assert_eq!(git.version(), None);
    executable(
        l.root.path(),
        "git",
        "echo $1 >> calls; echo noisy >&2; echo ' git version 2.43.3 '",
    );
    assert_eq!(git.version(), None);
    let git = LocalGit::new(&l.env);
    assert_eq!(git.version(), Some("git version 2.43.3"));
    assert_eq!(git.version(), Some("git version 2.43.3"));
    assert_eq!(
        fs::read_to_string(l.root.path().join("calls")).unwrap(),
        "--version\n"
    );
}

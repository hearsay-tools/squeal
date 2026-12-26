//! Folders of packages that this user cannot read.
use super::*;
use std::os::unix::fs::PermissionsExt;

/// Runs `act` while no one but root can read `folder`. Root reads it all the
/// same: then there is nothing to test.
fn closed(folder: &Path, act: impl FnOnce()) {
    let mode = |bits| fs::set_permissions(folder, fs::Permissions::from_mode(bits)).unwrap();
    mode(0o000);
    let bites = fs::read_dir(folder).is_err();
    let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| bites.then(act)));
    mode(0o755);
    done.unwrap();
}

/// Python goes on without such a folder. A `.pth` file can name it.
#[test]
fn a_left_over_folder_that_cannot_be_read_keeps_no_test_from_its_run() {
    let m = Mounted::new("closed");
    m.cfg(&m.version());
    let ask = |last: &str| answer(m.ask(last)).trim().to_owned();
    // The Python of a machine can have paths of its own.
    let paths = || {
        let text = ask("json.dumps(probe({}, None)[1])");
        let paths = squeal_json::parse(&text).unwrap();
        let paths = paths.as_array().unwrap().iter();
        paths
            .map(|p| p.as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let without = paths();
    fs::write(m.site.join("hook.pth"), "../../python3.0/site-packages\n").unwrap();
    let missing = m.digest();
    let other = m.other("python3.0");
    let empty = m.digest();
    let input =
        "[i[2] for i in probe({}, None)[0][2] if i[1] == '.venv/lib/python3.0/site-packages']";
    assert_eq!(ask(input), "[[]]");
    let (named, rest): (Vec<_>, Vec<_>) = paths()
        .into_iter()
        .partition(|p| p.ends_with("/python3.0/site-packages"));
    assert_eq!((named.len(), &rest), (1, &without));
    for folder in [&other, other.parent().unwrap()] {
        closed(folder, || {
            let unread = m.digest();
            assert_ne!(unread, missing, "{folder:?}");
            assert_ne!(unread, empty, "{folder:?}");
            assert_eq!(m.digest(), unread, "{folder:?}");
            // The daemon has nothing to compare, and pytest nothing to import.
            assert_eq!(ask(input), "[]", "{folder:?}");
            assert_eq!(paths(), without, "{folder:?}");
        });
        assert_eq!(m.digest(), empty, "{folder:?}");
    }
}

/// Also where pytest itself lies in another folder.
#[test]
fn a_folder_in_use_that_cannot_be_read_stops_the_listing() {
    let m = Mounted::with_pytest_in_the_image("closed-used");
    m.cfg(&m.version());
    answer(m.ask("probe({}, None)[0][1]"));
    closed(&m.site, || {
        let out = m.ask("probe({}, None)[0][1]");
        let text = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{out:?}");
        assert!(text.contains("PermissionError"), "{text}");
    });
}

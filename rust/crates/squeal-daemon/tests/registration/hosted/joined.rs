//! 032-420: the joined 403 reader through the 410 resolver, without Node.
//! Every resolver step here is `Pass`: only the file on disk refuses. An
//! unsafe personal settings file (a FIFO with no writer, a device) refuses
//! its root before it submits, serves or plans, while a sibling with its
//! own valid settings keeps serving and an earlier running claim stays.
//! A regular file then admits a clean replacement.
use super::*;
use crate::engine::wait;
use std::io::ErrorKind;
use std::os::unix::fs::symlink;
use std::process::Command;

#[derive(Clone, Copy, Debug)]
pub enum Unsafe {
    Fifo,
    Device,
}

impl Unsafe {
    pub const ALL: [Self; 2] = [Self::Fifo, Self::Device];

    /// Puts this kind of file at `path`: what the refusal calls it.
    pub fn place(self, path: &Path) -> &'static str {
        let _ = fs::remove_file(path);
        match self {
            Self::Fifo => {
                let made = Command::new("mkfifo").arg(path).status().unwrap();
                assert!(made.success(), "mkfifo {}", path.display());
                "a FIFO (named pipe)"
            }
            Self::Device => {
                symlink("/dev/null", path).unwrap();
                "a character device"
            }
        }
    }
}

/// The real reader, not the gate, refused `root` for `what` at `path`.
#[track_caller]
pub fn refused_by_reader(h: &Hosted, root: &Path, path: &Path, what: &str) {
    let (kind, text) = h.gate.refused(root).expect("the settings reader refused");
    assert_eq!(kind, ErrorKind::Unsupported, "{text}");
    let start = format!(
        "personal settings file {} is {what}, not a regular file",
        path.display()
    );
    assert!(text.starts_with(&start), "{text}");
}

/// `$dir/squeal/config.json` holding `json`, for a root of its own.
fn own_config(dir: &Path, json: &str) -> PathBuf {
    fs::create_dir_all(dir.join("squeal")).unwrap();
    fs::write(dir.join("squeal/config.json"), json).unwrap();
    dir.to_owned()
}

#[test]
fn unsafe_settings_refuse_beside_a_serving_sibling_then_a_replacement_serves() {
    for kind in Unsafe::ALL {
        let h = Hosted::new(Store::live(), &format!("joined-{kind:?}"), 4);
        let main = h.repo.root.clone();
        let peer = h.repo.linked();
        let peer_config = own_config(
            &h.dir.0.join("peer-config"),
            r#"{"capacity":{"hostSlots":2}}"#,
        );
        claim_running(&h.repo, &main);
        let path = h.user_config_path();
        let what = kind.place(&path);

        let sibling = h.owners.start(h.settings_in(&peer, &peer_config)).unwrap();
        wait(|| sibling.last().is_ok());
        wait(|| h.runtime.snapshot().tracked == 1);

        let bad = h.start(&main).unwrap();
        // Ends refused, never serving first: a root that served would stop the
        // wait too and fail below with the reason.
        wait(|| bad.finished() || bad.last().is_ok());
        assert!(bad.last().is_err(), "{kind:?}: served past a refusal");
        refused_by_reader(&h, &main, &path, what);
        assert_eq!(h.gate.refused(&peer), None, "{kind:?}");
        untouched(&h, &main);
        assert_eq!(
            claim(&h.repo, &main).as_deref(),
            Some("running"),
            "{kind:?}"
        );
        assert_eq!(
            h.runtime.snapshot().tracked,
            1,
            "{kind:?}: only the sibling"
        );
        assert_eq!(h.runtime.health(), Health::Running, "{kind:?}");
        let exit = retire(&bad);
        assert!(exit.failed && !exit.cleanup_failed, "{kind:?}: {exit:?}");
        assert_eq!(h.owners.quarantined(), 0, "{kind:?}");
        assert_eq!(
            claim(&h.repo, &main).as_deref(),
            Some("running"),
            "{kind:?}"
        );

        // The sibling never noticed.
        assert!(sibling.status(false, end()).is_ok(), "{kind:?}");
        assert!(serving(&h.repo, &peer).is_some(), "{kind:?}");
        assert!(ledger_rows(&h.repo, &peer) > 0, "{kind:?}");

        // A regular file in its place: one more read, and the root serves.
        fs::remove_file(&path).unwrap();
        h.user_config(r#"{"capacity":{"hostSlots":2.0}}"#);
        let good = h.start(&main).unwrap();
        wait(|| good.last().is_ok());
        assert!(serving(&h.repo, &main).is_some(), "{kind:?}");
        assert!(ledger_rows(&h.repo, &main) > 0, "{kind:?}");
        assert_eq!(
            h.gate.calls(&main),
            2,
            "{kind:?}: one read per registration"
        );
        assert_eq!(h.gate.calls(&peer), 1, "{kind:?}");
        wait(|| h.runtime.snapshot().tracked == 2);
        assert!(!retire(&good).failed, "{kind:?}");
        // Having submitted, the replacement settles the old claim itself.
        assert_ne!(
            claim(&h.repo, &main).as_deref(),
            Some("running"),
            "{kind:?}"
        );
        assert!(!retire(&sibling).failed, "{kind:?}");
        assert_eq!(h.finish(), Health::Ended, "{kind:?}");
    }
}

/// Control: malformed text in a regular file is stable's defaults and a
/// note, not a refusal. The same sequence serves and settles the claim, so
/// the refusal assertions above discriminate.
#[test]
fn control_malformed_regular_settings_are_defaults_not_a_refusal() {
    let h = Hosted::new(Store::live(), "joined-malformed", 4);
    let main = h.repo.root.clone();
    claim_running(&h.repo, &main);
    h.user_config(r#"{"capacity":{"hostSlots":2.0}"#);
    let a = h.start(&main).unwrap();
    wait(|| a.last().is_ok());
    assert_eq!(h.gate.refused(&main), None);
    assert!(serving(&h.repo, &main).is_some());
    assert!(ledger_rows(&h.repo, &main) > 0);
    wait(|| h.runtime.snapshot().tracked == 1);
    assert!(!retire(&a).failed);
    assert_ne!(claim(&h.repo, &main).as_deref(), Some("running"));
    assert_eq!(h.finish(), Health::Ended);
}

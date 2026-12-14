//! The process and injected driver use the same scratch layout and packet.
use super::{
    Scratch,
    socket::{Request, Settings, native::Operation},
};
use squeal_hooks::{Action, Event, Harness, Hook, Prepare};
use std::{fs, os::unix::fs::PermissionsExt};

pub(super) struct Fixture {
    pub(super) _dir: tempfile::TempDir,
    pub(super) scratch: Scratch,
    pub(super) settings: Settings,
}
impl Fixture {
    pub(super) fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        crate::common::git(&root, &["init", "-q"]);
        let scratch = Scratch::initialize(&root).unwrap();
        let settings = Settings {
            env: [("PATH".into(), "/usr/bin:/bin".into())].into(),
            ..crate::test_settings::settings(&root)
        };
        Self {
            _dir: dir,
            scratch,
            settings,
        }
    }
    pub(super) fn start(&self) -> Request {
        Request::Native {
            settings: self.settings.clone(),
            op: Operation::Preflight,
            hook: Hook {
                harness: Harness::ClaudeCode,
                session: "s".into(),
                agent: "main".into(),
                action: Action::Prepare(Box::new(Prepare {
                    generation: None,
                    started_ms: 1,
                    process: None,
                    command: "squeal".into(),
                    skill: None,
                    event: Event::Start { source: None },
                })),
            },
        }
    }
}

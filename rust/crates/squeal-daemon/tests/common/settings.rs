use crate::daemon::socket::Settings;
use std::path::Path;

pub fn settings(root: &Path) -> Settings {
    Settings {
        root: root.into(),
        home: "/tmp".into(),
        git: "/usr/bin/git".into(),
        bundle: "/usr/bin/true".into(),
        node: "/usr/bin/true".into(),
        env: [
            ("PATH".into(), "/usr/bin:/bin".into()),
            ("GIT_NO_REPLACE_OBJECTS".into(), "1".into()),
        ]
        .into(),
    }
}

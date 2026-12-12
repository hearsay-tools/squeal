//! `reads.ts` (spec 014 D2, D6, D7): the directory listings, the process names and the pool's
//! directories the stages share. A read gives empty or `None` for what is not there.

use std::fs;

use squeal_presence::host::runtime_slot_dir;

use crate::model::path::join;
use crate::model::types::PsPlaces;

/// `NODE_COMMS`: the names of a Node main thread (Node 26, 24 and older).
pub const NODE_COMMS: [&str; 3] = ["node-MainThread", "MainThread", "node"];

/// `names(dir)`: the names in `dir`, sorted by UTF-16 code units (`.sort()`); none when it is
/// missing or cannot be read. A name that is not UTF-8 is decoded as Node decodes it.
pub fn names(dir: &str) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            return Vec::new();
        };
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    squeal_keys::js::sort_utf16(&mut names);
    names
}

/// `slowSlotDir(env, userDir)`: `$XDG_RUNTIME_DIR/squeal` when it is set and absolute, else
/// `userDir`.
pub fn slow_slot_dir(runtime_dir: Option<&str>, user_dir: &str) -> String {
    runtime_slot_dir(runtime_dir)
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|| user_dir.to_owned())
}

/// `<tempDir>/squeal-<uid>`.
pub fn user_dir(places: &PsPlaces) -> String {
    join(&[
        &places.temp_dir,
        &format!("squeal-{}", squeal_json::number(places.uid)),
    ])
}

/// `poolDirs`: the pool's directories, of a daemon started without the runtime directory `ps`
/// sees and of one started with it.
pub fn pool_dirs(places: &PsPlaces) -> Vec<String> {
    let user = user_dir(places);
    let runtime = slow_slot_dir(places.runtime_dir.as_deref(), &user);
    if runtime == user {
        vec![user]
    } else {
        vec![user, runtime]
    }
}

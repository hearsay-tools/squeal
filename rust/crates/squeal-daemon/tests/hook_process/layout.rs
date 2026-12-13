//! Only synthetic inputs. Two separate 108 fixtures authorize both roots.
use super::producer::Root;
use squeal_daemon::VERSION;
use squeal_json::{Value, array, object, to_string};
use squeal_store::StoreKind;
use std::{
    fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

pub fn sentinels(a: &Root, init: bool) {
    let live = a.path.join(".git/squeal");
    if init {
        fs::DirBuilder::new().mode(0o700).create(&live).unwrap();
    }
    for kind in StoreKind::ALL {
        let file = live.join(kind.file_name());
        if init {
            fs::write(&file, kind.file_name()).unwrap();
        }
        assert_eq!(fs::read_to_string(file).unwrap(), kind.file_name());
    }
    assert_eq!(fs::read_dir(live).unwrap().count(), 3);
}

fn text(p: &Path) -> &str {
    p.to_str().unwrap()
}

// The synthetic sibling directory created by 70's linked().
pub fn home(r: &Root) -> PathBuf {
    let h = r.path.with_file_name(format!(
        "{}-home",
        r.path.file_name().unwrap().to_str().unwrap()
    ));
    assert!(h.is_dir());
    h
}

fn entry(roots: &[Root; 2], i: usize, bundle: &Path) -> Value {
    let r = &roots[i];
    // Opposite session Node and first PATH hit. Only the project pin is correct.
    let session = &roots[1 - i].node;
    let home = home(r);
    let path = format!(
        "{}:{}:/usr/bin:/bin",
        text(session.parent().unwrap()),
        text(r.node.parent().unwrap())
    );
    object! {
        "anchor"=>roots[0].name(), "root"=>r.name(), "home"=>text(&home), "git"=>"/usr/bin/git",
        "node"=>text(session), "bundle"=>text(bundle), "env"=>object! {
            "PATH"=>path, "HOME"=>text(&home), "GIT_NO_REPLACE_OBJECTS"=>"1",
            "GIT_CONFIG_NOSYSTEM"=>"1", "LIVE_NODE"=>text(&r.node), "LIVE_ROOT"=>r.name()
        }
    }
}

pub fn settings(base: &Path, roots: &[Root; 2], launcher: &Path) -> [PathBuf; 2] {
    let sessions = base.join("sessions");
    fs::DirBuilder::new().mode(0o700).create(&sessions).unwrap();
    let bundle = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/claude-code/dist/cli/squeal.mjs")
        .canonicalize()
        .unwrap();
    let entries = [0, 1].map(|i| entry(roots, i, &bundle));
    [0, 1].map(|i| {
        let facts = object! {
            "version"=>VERSION, "cwd"=>roots[i].name(), "sessions"=>text(&sessions),
            "dev"=>text(launcher), "command"=>"squeal", "skill"=>Value::Null,
            "process"=>array![i64::from(std::process::id())],
            "env"=>object! {"CLAUDE_CODE_SESSION_ATTENDED"=>"1"}, "roots"=>entries.to_vec()
        };
        let file = base.join(format!("settings-{i}"));
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&file)
            .unwrap();
        f.write_all(to_string(&facts).as_bytes()).unwrap();
        file
    })
}

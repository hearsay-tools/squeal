use super::*;
use squeal_ci::codec::{gunzip, gzip};
use squeal_json::{Value, parse, to_string};
use std::os::unix::fs::MetadataExt;

#[test]
fn fresh_install_then_reject_every_mismatch_before_publication() {
    let tmp = temp();
    let home = tmp.path();
    let launcher = home.join("bin/squeal");
    let native = home.join("native");
    let current = native.join("current");
    let state = native.join("previous.json");
    let run = || {
        isolated(home, BIN)
            .env("SQUEAL_RELEASE_SOURCE", "missing")
            .args(["update", "--yes", "--source", "assets"])
            .output()
            .unwrap()
    };
    fixture::write(
        home,
        fixture::script("0.2.0", "echo original").as_bytes(),
        "0.2.0",
    );
    let first = run();
    assert!(first.status.success(), "{first:?}");
    assert_eq!(launcher.metadata().unwrap().mode() & 0o777, 0o755);
    let link = current.symlink_metadata().unwrap().ino();
    let script = fs::read(&launcher).unwrap();
    let record = fs::read(&state).unwrap();
    let (asset, metadata) = fixture::release(home, "0.2.1");
    let desc = parse(&fs::read_to_string(&metadata).unwrap()).unwrap();
    let archive = fs::read(&asset).unwrap();
    for case in [
        "archive",
        "sha256",
        "size",
        "manifest",
        "file",
        "extra",
        "symlink",
        "hardlink",
        "traversal",
        "mode",
        "target",
        "version",
        "binarySha256",
    ] {
        let mut bytes = archive.clone();
        let mut d = desc.as_object().unwrap().clone();
        match case {
            "archive" => bytes[10] ^= 1,
            "sha256" | "binarySha256" => d.insert(case, "0".repeat(64)),
            "size" => d.insert(case, 1),
            "target" | "version" => d.insert(case, "mismatch"),
            _ => {
                let mut tar = gunzip(&bytes).unwrap();
                match case {
                    "manifest" => {
                        let key = b"\"sha256\": \"";
                        let i = tar.windows(key.len()).position(|w| w == key).unwrap() + key.len();
                        tar[i] = if tar[i] == b'0' { b'1' } else { b'0' };
                    }
                    "file" => tar[512] ^= 1,
                    "extra" => {
                        let mut extra = tar[..1024].to_vec();
                        extra[..7].copy_from_slice(b"unowned");
                        fixture::checksum(&mut extra);
                        let end = tar.len() - 1024;
                        tar.splice(end..end, extra);
                    }
                    "symlink" | "hardlink" => {
                        tar[156] = if case == "symlink" { b'2' } else { b'1' };
                        tar[157..167].copy_from_slice(b"bin/squeal");
                    }
                    "traversal" => tar[..9].copy_from_slice(b"../escape"),
                    "mode" => tar[106] = b'7',
                    _ => unreachable!(),
                }
                fixture::checksum(&mut tar);
                bytes = gzip(&tar);
                d.insert("sha256", fixture::hash(&bytes));
                d.insert("size", bytes.len() as i64);
            }
        }
        fs::write(&asset, &bytes).unwrap();
        fs::write(&metadata, to_string(&Value::Object(d))).unwrap();
        let out = run();
        assert_eq!(out.status.code(), Some(1), "{case}: {out:?}");
        assert_eq!(current.symlink_metadata().unwrap().ino(), link);
        assert_eq!(fs::read(&launcher).unwrap(), script);
        assert_eq!(fs::read(&state).unwrap(), record);
        assert_eq!(native.join("versions").read_dir().unwrap().count(), 1);
        assert_eq!(ok(isolated(home, &launcher).env("PATH", "")), "original\n");
    }
    let rollback = isolated(home, BIN)
        .args(["update", "--rollback", "--yes"])
        .output()
        .unwrap();
    assert_eq!(
        rollback.status.code(),
        Some(1),
        "no TS backup: {rollback:?}"
    );
    assert!(current.is_symlink());
}

#[test]
fn native_upgrade_without_a_ts_backup_never_claims_to_restore_one() {
    let tmp = temp();
    let home = tmp.path();
    let launcher = home.join("bin/squeal");
    let current = home.join("native/current");
    fs::create_dir_all(home.join("native/versions/0.1.9/bin")).unwrap();
    std::os::unix::fs::symlink("versions/0.1.9", &current).unwrap();
    fs::write(&launcher, "#!/bin/sh\n# squeal-launcher format 11\n").unwrap();
    fixture::release(home, "0.2.0");
    ok(isolated(home, BIN).args(["update", "--yes"]));
    assert_eq!(current.read_link().unwrap(), Path::new("versions/0.2.0"));
    let out = isolated(home, BIN)
        .args(["update", "--rollback", "--yes"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(current.read_link().unwrap(), Path::new("versions/0.2.0"));
}

#[test]
fn an_unresponsive_writer_prevents_publication() {
    let tmp = temp();
    let home = tmp.path();
    let launcher = home.join("bin/squeal");
    fs::write(&launcher, "# squeal-launcher format 10\n").unwrap();
    fixture::release(home, "0.2.0");
    let root = home.join("repo");
    let locks = root.join(".git/squeal/locks");
    fs::create_dir_all(&locks).unwrap();
    let id = squeal_store::layout::worktree_id_of_real_path(&root.to_string_lossy());
    let lock = locks.join(format!("{id}.sqlite"));
    let sock = home.join(format!("run/squeal-{id}.sock"));
    let script = home.join("squeal.mjs");
    fs::write(
        &script,
        "import fs from 'node:fs'; import net from 'node:net';\n\
         const fd = fs.openSync(process.env.LOCK, 'w');\n\
         const server = net.createServer((c) => c.end());\n\
         server.listen(process.env.SOCK, () => console.log('ready'));\n\
         setInterval(() => void fd, 1000);\n",
    )
    .unwrap();
    let mut child = isolated(home, "node")
        .env("LOCK", &lock)
        .env("SOCK", &sock)
        .arg(script)
        .arg("daemon")
        .arg(&root)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    use std::io::BufRead;
    std::io::BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let out = isolated(home, BIN)
        .args(["update", "--yes"])
        .output()
        .unwrap();
    let alive = child.try_wait().unwrap().is_none();
    if alive {
        child.kill().unwrap();
        child.wait().unwrap();
    }
    assert!(alive && line == "ready\n");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stdout).contains(&format!("TS daemon PID {}", child.id())),
        "{out:?}"
    );
    assert_eq!(
        fs::read_to_string(launcher).unwrap(),
        "# squeal-launcher format 10\n"
    );
    assert!(!home.join("native/current").is_symlink());
    assert_eq!(home.join("native/versions").read_dir().unwrap().count(), 0);
}

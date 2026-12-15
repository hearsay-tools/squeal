use squeal_remote::tree_wire::*;

#[test]
fn paths_and_blob_ids() {
    for path in [
        "", "/etc", "a/", "a//b", "a/./b", "a/..", ".git", ".git/x", "nul\0x",
    ] {
        assert!(!inside_root(path));
    }
    for path in [".gitignore", "a/.git/x", "back\\slash", ".a"] {
        assert!(inside_root(path));
    }
    assert_eq!(
        tree_blob(b"hello\n"),
        "ce013625030ba8dba906f756967f9e9ca394464a"
    );
}
use squeal_json::{JsString, parse, to_string};
#[test]
fn wire_keeps_utf16_and_exact_bytes_including_empty_files_and_modes() {
    let entry = TreeEntry {
        path: JsString::from_utf16(vec![0xd800]),
        blob: "id".into(),
        mode: TreeMode::Link,
    };
    let mut w = pack_files(&[
        (entry.clone(), vec![]),
        (
            TreeEntry {
                mode: TreeMode::Executable,
                ..entry
            },
            vec![0, 255, 42],
        ),
    ]);
    w.removed.push("gone".into());
    let json = to_string(&w.json());
    assert!(json.contains(r#""path":"\ud800","blob":"id","mode":"link","size":0"#));
    let decoded = TreeWrite::from_json(&parse(&json.replace(":3}", ":3e0}")).unwrap()).unwrap();
    assert_eq!(decoded, w);
    let files = unpack_files(&decoded).unwrap();
    assert!(files[0].1.is_empty());
    assert_eq!(files[1].1, [0, 255, 42]);
    let empty = pack_files(&[]);
    assert!(unpack_files(&empty).unwrap().is_empty());
    assert!(
        unpack_files(&TreeWrite {
            gzip: "x".into(),
            ..empty
        })
        .unwrap_err()
        .contains("without files")
    );
}

#[test]
fn node_members_size_and_crc_checks() {
    let mut w=TreeWrite::from_json(&parse(r#"{"files":[{"path":"a","blob":"x","size":2.0}],"gzip":"H4sIAAAAAAAAA0sEAEO+t+gBAAAAH4sIAAAAAAAAA0sCAPnvvnEBAAAA","removed":[]}"#).unwrap()).unwrap();
    assert_eq!(unpack_files(&w).unwrap()[0].1, b"ab");
    for (n, msg) in [
        (-1., "no byte count"),
        (0.5, "no byte count"),
        (1., "do not unpack"),
        (3., "holds 2 bytes"),
    ] {
        w.files[0].size = n;
        assert!(unpack_files(&w).unwrap_err().contains(msg));
    }
    w.files[0].size = 2.;
    w.gzip = w.gzip.as_str().unwrap().replace("nvvn", "aaaa").into();
    assert!(unpack_files(&w).unwrap_err().contains("CRC32"));
    w.files.push(WireFile {
        entry: w.files[0].entry.clone(),
        size: squeal_json::MAX_SAFE_INTEGER as f64,
    });
    assert!(unpack_files(&w).unwrap_err().contains("past a byte count"));
}

#[test]
fn replies_keep_exact_text_absence_and_empty_lists() {
    use squeal_json::{Value, object};
    use squeal_remote::remote_setup::{SetupAnswer, setup_refusal};
    let answer =
        parse(r#"{"ran":true,"sha256":null,"output":"a\ud800","failed":"b\udfff"}"#).unwrap();
    let setup = SetupAnswer::from_json(&answer).unwrap();
    assert_eq!(setup.json(), answer);
    assert_eq!(
        to_string(&Value::from(setup_refusal("s", "box", &setup))),
        r#""remote.setup s failed on box (b\udfff): a\ud800""#
    );
    let core=parse(r#"{"nodeVersion":"v","platform":"linux","arch":"x64","installedDependencies":"none","env":{"\ud800":"\udfff"}}"#).unwrap();
    assert_eq!(HostCore::from_json(&core).unwrap().json(), core);
    let answer = object! {"missing"=>vec![JsString::from_utf16(vec![0xd800])]};
    assert_eq!(TreeAnswer::from_json(&answer).unwrap().json(), answer);
    assert_eq!(RemoteRunReply::default().json(), object! {});
    let reply = RemoteRunReply {
        unmade_runtime: Some(vec![]),
        ..Default::default()
    };
    assert_eq!(to_string(&reply.json()), r#"{"unmadeRuntime":[]}"#);
    let options = RemoteRunOptions {
        coverage_format: Some(squeal_keys::files::ObjectFormat::Sha256),
        admitted: true,
        ..Default::default()
    };
    assert_eq!(
        to_string(&options.json()),
        r#"{"admitted":true,"coverageFormat":"sha256"}"#
    );
}

#[test]
fn large_tree_write_is_readable_by_node_and_back() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let bytes: Vec<_> = (0..100_000).map(|i| (i % 251) as u8).collect();
    let entry = TreeEntry {
        path: "x".into(),
        blob: tree_blob(&bytes).into(),
        mode: TreeMode::Plain,
    };
    let mut write = pack_files(&[(entry, bytes.clone())]);
    let tmp = tempfile::tempdir().unwrap();
    let env = super::env(tmp.path());
    let mut child=Command::new("node").env_clear().envs(env.vars()).current_dir(env.root())
        .args(["-e",r#"const z=require('node:zlib');const bytes=z.gunzipSync(Buffer.from(require('node:fs').readFileSync(0,'utf8'),'base64'));process.stdout.write(z.gzipSync(bytes).toString('base64'))"#])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(write.gzip.as_str().unwrap().as_bytes())
        .unwrap();
    let node = child.wait_with_output().unwrap();
    assert!(node.status.success());
    write.gzip = String::from_utf8(node.stdout).unwrap().into();
    assert_eq!(unpack_files(&write).unwrap()[0].1, bytes);
}

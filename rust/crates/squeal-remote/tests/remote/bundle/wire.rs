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

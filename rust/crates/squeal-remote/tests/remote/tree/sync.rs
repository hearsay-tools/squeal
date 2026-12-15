use super::*;

#[test]
fn literal_pathspecs_are_bounded_by_count_and_encoded_bytes() {
    let mut names: Vec<JsString> = (0..100).map(|i| format!("a{i}").into()).collect();
    assert_eq!(tree_pathspecs(&names).unwrap()[0], ":(literal)a0");
    names.push("b".into());
    assert!(tree_pathspecs(&names).is_none());
    assert!(tree_pathspecs(&["日".repeat(5500).into()]).is_none());
}

#[test]
fn exact_limits_and_unsafe_names() {
    let mut at: Vec<JsString> = (0..64)
        .map(|i| format!("{}{:05}", "ż".repeat(120), i).into())
        .collect();
    assert_eq!(tree_pathspecs(&at).unwrap().len(), 64);
    at[0].push_str("x");
    assert!(tree_pathspecs(&at).is_none());
    assert_eq!(
        tree_pathspecs(&names(&["[a]", "[a]", "../b", "/b", ".git/config"])).unwrap(),
        [":(literal)[a]"]
    );
}

#[cfg(target_os = "linux")]
#[test]
fn byte_names_never_lend_membership_or_index_ids_to_another_file() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let d = tempdir().unwrap();
    let e = env(&d.path().join("root"));
    let r = e.root();
    put(r, ".gitignore", "bad-�\n");
    put(r, "日本/ż", "text");
    fs::write(r.join(OsStr::from_bytes(b"bad-\xff")), "raw").unwrap();
    commit(&e);
    put(r, "bad-�", "ignored");
    put(r, "new-字", "new");
    let mut asked = names(&["bad-�", "日本/ż", "new-字", "日本", "gone"]);
    asked.push(JsString::from_utf16(vec![0xd800]));
    for (count, len) in [(0, 0), (90, 200), (101, 1)] {
        let mut paths = asked.clone();
        paths.extend((0..count).map(|n| JsString::from(format!("{}{}", "x".repeat(len), n))));
        let members = tree_paths_for(&e, &paths).unwrap();
        assert_eq!(members, names(&["日本/ż", "new-字"]));
        let writes = writes_for(r, &paths, &members, WRITE_BYTES);
        assert_eq!(writes.len(), 1);
        assert!(writes[0].removed.contains(&"bad-�".into()));
        assert!(
            unpack_files(&writes[0])
                .unwrap()
                .iter()
                .all(|(_, bytes)| bytes != b"ignored")
        );
    }
    assert_eq!(
        tree_paths(&e).unwrap(),
        names(&[".gitignore", "new-字", "日本/ż"])
    );
    assert!(!tree_entries(&e).unwrap().iter().any(|f| f.path == "bad-�"));
    put(r, ".gitignore", "");
    git(&e, &["commit", "-qam", "unignore"]);
    old(&r.join("bad-�"));
    assert!(
        tree_entries(&e)
            .unwrap()
            .contains(&file("bad-�", "ignored").0)
    );
}

#[test]
fn disk_modes_dirty_ignored_and_deleted_paths() {
    let d = tempdir().unwrap();
    let e = env(&d.path().join("root"));
    let r = e.root();
    for p in ["run", "dirty", "gone", "src/[id]", "flagged"] {
        put(r, p, "a")
    }
    put(r, ".gitignore", ".env\n");
    put(r, ".env", "ignored");
    symlink("run", r.join("link")).unwrap();
    commit(&e);
    git(&e, &["config", "core.filemode", "false"]);
    git(&e, &["config", "core.symlinks", "false"]);
    git(&e, &["update-index", "--assume-unchanged", "flagged"]);
    fs::set_permissions(r.join("run"), fs::Permissions::from_mode(0o755)).unwrap();
    fs::remove_file(r.join("link")).unwrap();
    put(r, "link", "run");
    put(r, "new", "new");
    put(r, "dirty", "other");
    put(r, "flagged", "other");
    fs::remove_file(r.join("gone")).unwrap();
    for p in ["run", "link", "flagged", "dirty"] {
        old(&r.join(p))
    }
    let paths = names(&[
        ".env",
        "src/[id]",
        "dirty",
        "gone",
        "new",
        "src",
        "../escape",
    ]);
    let members = tree_paths_for(&e, &paths).unwrap();
    assert_eq!(members, names(&["src/[id]", "dirty", "gone", "new"]));
    let entries = tree_entries(&e).unwrap();
    assert_eq!(
        entries,
        tree_paths(&e)
            .unwrap()
            .iter()
            .filter_map(|p| read_entry(r, p).map(|r| r.0))
            .collect::<Vec<_>>()
    );
    assert!(
        entries
            .iter()
            .any(|f| f.path == "run" && f.mode == TreeMode::Executable)
    );
    assert!(entries.contains(&file("link", "run").0));
    let writes = writes_for(r, &paths, &members, 3);
    assert_eq!(writes.len(), 3);
    assert_eq!(writes[0].removed, names(&[".env", "gone"]));
}

#[test]
fn untracked_and_ignored_attributes_force_disk_bytes() {
    let d = tempdir().unwrap();
    let e = env(&d.path().join("root"));
    let r = e.root();
    put(r, "a.txt", "line\n");
    commit(&e);
    put(r, ".gitattributes", "*.txt text eol=crlf\n");
    put(r, "a.txt", "line\r\n");
    git(&e, &["add", "a.txt"]);
    old(&r.join("a.txt"));
    for ignore in ["", ".gitattributes\n"] {
        put(r, ".gitignore", ignore);
        assert!(
            tree_entries(&e)
                .unwrap()
                .contains(&file("a.txt", "line\r\n").0)
        );
    }
}

#[test]
fn only_requested_verified_blobs_and_successful_writes_count() {
    let d = tempdir().unwrap();
    let e = env(&d.path().join("root"));
    let r = e.root();
    put(r, "a", "x\n");
    put(r, "deleted", "old");
    commit(&e);
    let mut entries = vec![
        file("a", "x\n").0,
        file("b", "x\n").0,
        file("new", "new").0,
        file("bad", "").0,
    ];
    entries[3].blob = "HEAD\n".into();
    let mut called = vec![];
    let done = git::materialize_from_git(&e, &entries, |f, b| {
        assert_eq!(b, b"x\n");
        called.push(f.path.clone());
        if f.path == "b" { Err(()) } else { Ok(()) }
    });
    assert_eq!(called, names(&["a", "b"]));
    assert_eq!(done.into_iter().collect::<Vec<_>>(), names(&["a"]));
}

#[test]
fn split_batch_across_pipe_buffers_ignores_missing_and_wrong_bytes() {
    let d = tempdir().unwrap();
    let e = env(&d.path().join("root"));
    let r = e.root();
    let content = "x\0\n".repeat(50000);
    put(r, "a", &content);
    put(r, "b", "two");
    commit(&e);
    let a = file("a", &content).0;
    let b = file("b", "two").0;
    let mut entries = vec![a.clone(), b.clone()];
    for i in 0..2000 {
        entries.push(file("missing", &i.to_string()).0)
    }
    let done = git::materialize_from_git(&e, &entries, |_, _| Ok::<_, ()>(()));
    assert_eq!(done.len(), 2);
    git(
        &e,
        &[
            "replace",
            a.blob.as_str().unwrap(),
            b.blob.as_str().unwrap(),
        ],
    );
    let done = git::materialize_from_git(&e, &[a, b], |_, _| Ok::<_, ()>(()));
    assert_eq!(done.len(), 1);
    assert!(done.contains(&"b".into()));
}

#[test]
fn writes_keep_utf16_order_empty_files_links_and_removals() {
    let d = tempdir().unwrap();
    let r = d.path();
    let text = "line\n".repeat(2000);
    put(r, "字", &text);
    put(r, "🔥", "");
    symlink("字", r.join("\u{e000}")).unwrap();
    let asked = names(&["\u{e000}", "🔥", "字", "字", "gone", "../invalid"]);
    let writes = writes_for(r, &asked, &asked, WRITE_BYTES);
    assert_eq!(writes.len(), 1);
    let w = &writes[0];
    assert_eq!(w.removed, names(&["gone"]));
    assert!(w.gzip.len_utf16() < text.len() / 10);
    let read = unpack_files(w).unwrap();
    assert_eq!(
        read.iter()
            .map(|(f, _)| f.entry.path.clone())
            .collect::<Vec<_>>(),
        names(&["字", "🔥", "\u{e000}"])
    );
    assert_eq!(read[0].1, text.as_bytes());
    assert_eq!(read[1].1, b"");
    assert_eq!(read[2].1, "字".as_bytes());
    assert_eq!(read[2].0.entry.mode, TreeMode::Link);
    let lone = JsString::from_utf16(vec![0xd800]);
    let query = vec![lone.clone(), "�".into()];
    assert_eq!(tree_members(&query, "�\0".as_bytes()), names(&["�"]));
    assert_eq!(
        writes_for(r, std::slice::from_ref(&lone), &[], WRITE_BYTES),
        [TreeWrite {
            removed: vec![lone],
            ..Default::default()
        }]
    );
}

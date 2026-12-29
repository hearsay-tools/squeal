use squeal_json::JsString;
use squeal_text::{
    detail::runtime::{RuntimeFilesStatus, RuntimeReader, runtime_files_lines},
    views::TestFileRef,
};

fn reader(project: JsString, path: JsString, paths: Vec<JsString>) -> RuntimeReader {
    RuntimeReader {
        test_file: TestFileRef { project, path },
        paths,
        conflicts: vec![],
    }
}

#[test]
fn first_seen_heads_keep_order_and_conflicts_keep_their_reason() {
    let mut first = reader("p".into(), "a".into(), vec!["z".into(), "a".into()]);
    first.conflicts = vec![("z".into(), "source".into()), ("z".into(), "test".into())];
    let status = RuntimeFilesStatus {
        pending: true,
        readers: vec![
            first.clone(),
            reader("q".into(), "b".into(), vec!["a".into(), "z".into()]),
            first,
        ],
        notes: vec!["note".into(), "note".into()],
    };
    assert_eq!(runtime_files_lines(Some(&status)), vec![
        "Runtime files: pending policy; classification is unverified",
        "Last applied runtime file: z (observed bytes excluded by policy) for 2 test files [p, q]",
        "Last applied runtime file: a (observed bytes excluded by policy) for 2 test files [p, q]",
        "Runtime file conflict: z (source) [p:a]",
        "Runtime file conflict: z (test) [p:a]",
        "note", "note", "Cached test results do not prove a runtime server is alive."
    ].into_iter().map(JsString::from).collect::<Vec<_>>());
}

#[test]
fn nul_id_collision_replaces_the_file_in_each_group() {
    let status = RuntimeFilesStatus {
        pending: false,
        readers: vec![
            reader("p\0q".into(), "r".into(), vec!["one".into(), "two".into()]),
            reader("p".into(), "q\0r".into(), vec!["one".into()]),
            reader("z".into(), "other".into(), vec!["two".into()]),
            reader("p".into(), "q\0r".into(), vec!["two".into()]),
        ],
        notes: vec![],
    };
    let lines = runtime_files_lines(Some(&status));
    assert_eq!(
        lines[0],
        "Runtime file: one (observed bytes excluded by policy) [p:q\0r]"
    );
    assert_eq!(
        lines[1],
        "Runtime file: two (observed bytes excluded by policy) for 2 test files [p, z]"
    );
}

#[test]
fn unicode_keys_stay_distinct_and_projects_sort_by_utf16() {
    let lone = JsString::from_utf16(vec![0xd800]);
    let replacement: JsString = "�".into();
    let status = RuntimeFilesStatus {
        pending: false,
        readers: vec![
            reader(
                "\u{e000}".into(),
                "a".into(),
                vec!["shared".into(), lone.clone()],
            ),
            reader(
                "😀".into(),
                "a".into(),
                vec!["shared".into(), replacement.clone()],
            ),
            reader(
                lone.clone(),
                "a".into(),
                vec!["shared".into(), lone.clone()],
            ),
            reader(replacement, "a".into(), vec!["shared".into()]),
            reader("".into(), "a".into(), vec!["shared".into()]),
            reader("😀".into(), "a".into(), vec!["shared".into()]),
        ],
        notes: vec![],
    };
    let lines = runtime_files_lines(Some(&status));
    let mut expected =
        "Runtime file: shared (observed bytes excluded by policy) for 5 test files ["
            .encode_utf16()
            .collect::<Vec<_>>();
    expected.push(0xd800);
    expected.extend(", 😀, \u{e000}, �]".encode_utf16());
    assert_eq!(lines[0], JsString::from_utf16(expected));
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[1].units().filter(|u| *u == 0xd800).count(), 2);
    assert_eq!(
        lines[2],
        "Runtime file: � (observed bytes excluded by policy) [😀:a]"
    );
}

#[test]
fn absent_and_empty_status_and_unnamed_projects() {
    assert!(runtime_files_lines(None).is_empty());
    let mut status = RuntimeFilesStatus {
        pending: false,
        readers: vec![],
        notes: vec![],
    };
    assert_eq!(
        runtime_files_lines(Some(&status)),
        vec![JsString::from(
            "Cached test results do not prove a runtime server is alive."
        )]
    );
    status.readers = vec![
        reader("".into(), "a".into(), vec!["db".into()]),
        reader("".into(), "b".into(), vec!["db".into()]),
    ];
    assert_eq!(
        runtime_files_lines(Some(&status))[0],
        "Runtime file: db (observed bytes excluded by policy) for 2 test files"
    );
}

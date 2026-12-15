use miniz_oxide::{deflate::compress_to_vec, inflate::decompress_to_vec};
use squeal_json::{JsString, object, parse};
use squeal_keys::{digest::base64, files::ObjectFormat};
use squeal_remote::{
    coverage::*,
    tree_wire::{RemoteRecord, TestFileRef},
};
use std::fs;

fn file(project: &str) -> TestFileRef {
    TestFileRef {
        project: project.into(),
        path: "a.test.ts".into(),
    }
}
fn wire(text: &str) -> RemoteRecord {
    RemoteRecord {
        test_file: file(""),
        record: base64(&compress_to_vec(text.as_bytes(), 6)).into(),
    }
}

#[test]
fn host_mapped_v8_records_from_node_26_and_22() {
    // mapHere on remote-coverage.test.ts's plain function, including the
    // repository-relative path, lines 1 and 2, and both git object formats.
    for (record, hash) in [
        (
            "RY1NCoMwFAbv8q0f7YtWjQEXPYdkEfNDBUlKonYh3r0Ihe6GWcwc2KEEoaQtW1+gxgNvs76gULK9m9taQJiWNEGBHzJwLawMjeBKukY2netb29UhcOsnw46D6SsQljleNTw/wwCCTbvP3v1F2KJd5xSv4yiIqSYmoenHgoTWpyZsMXvjoEZ9fgE=",
            "d63874d0e3e349948032db1c72f24452aafce25df7f99a15bd59f2574748d289",
        ),
        (
            "RY5NCsMgFAbv8q0fbYzGqJBFzxFcRH3SQIklf12E3L0ECt0Ns5k5sMMJwlK2OfIC1x94D+sTDssc78NtXUAIrxLgkJJRnFhLw600bEIdVdsGZbiJOevUasuNTdpYw7Zmq21Qts4iK5aiEgqE1zhdFTw+XQdCLDvPnP4ib1NcxzJdJ72giiRVJDz9WJDw/vSEbZp5SHC9P78=",
            "c95d539c55b0fa3bbcd5d16e94b99ad4ce2c7899398fd5ccac8737a19322680e",
        ),
    ] {
        let remote = RemoteRecord {
            test_file: file(""),
            record: record.into(),
        };
        let shared = shared_of(&remote).unwrap();
        assert_eq!(shared.paths, ["src/a.ts"]);
        assert_eq!(shared.parts[0].hash, hash);
        assert!(shared.unread.is_empty());
        assert_eq!(
            decompress_to_vec(&shared.tail).unwrap(),
            br#""unread":["src/a.ts"]}"#
        );
    }
}

#[test]
fn malformed_records_drop_only_the_record() {
    for (text, why) in [
        ("null", "not a coverage record"),
        (
            r#"{"v":2,"sources":[],"unread":[]}"#,
            "not a coverage record",
        ),
        (
            r#"{"v":1,"sources":{},"unread":[]}"#,
            "not a coverage record",
        ),
        (
            r#"{"v":1,"sources":[null],"unread":[]}"#,
            "not an object: null",
        ),
        (
            r#"{"v":1,"sources":[{}],"unread":[]}"#,
            "outside the root: undefined",
        ),
        (
            r#"{"v":1,"sources":[{"path":7}],"unread":[]}"#,
            "outside the root: 7",
        ),
        (
            r#"{"v":1,"sources":[{"path":"x"}],"unread":[]}"#,
            r#"malformed source: "x""#,
        ),
        (
            r#"{"v":1,"sources":[{"path":"x","blob":"x","lines":"","covered":"","functions":[[0,1,2,3,1e999]]}],"unread":[]}"#,
            "malformed source",
        ),
    ] {
        assert!(shared_of(&wire(text)).unwrap_err().contains(why), "{text}");
    }
    for path in [
        "null",
        "3",
        r#""""#,
        r#""/srv/x.ts""#,
        r#""src/../../x""#,
        r#"".git/config""#,
        r#""src//a""#,
    ] {
        let text = format!(r#"{{"v":1,"sources":[],"unread":["ok",{path}]}}"#);
        assert_eq!(
            shared_of(&wire(&text)).unwrap_err(),
            format!("its remote record names a path outside the root: {path}")
        );
    }
    let mut broken = wire("null");
    broken.record = "not base64 deflate".into();
    assert!(shared_of(&broken).unwrap_err().contains("does not decode"));
    assert!(
        RemoteRecord::from_json(
            &object! {"testFile"=>broken.json()["testFile"].clone(),"record"=>42_i64}
        )
        .unwrap_err()
        .contains("does not decode")
    );
}

#[test]
fn utf16_numeric_values_and_long_parts_compose_as_raw_deflate() {
    let data = "x".repeat(90000);
    let remote = wire(&format!(
        r#"{{"v":1e0,"sources":[{{"functions":[[1.0,2.5,0,1,1]],"path":"\ud800","blob":"a","lines":"{data}","covered":""}}],"unread":["\ue000","a","a"]}}"#
    ));
    let shared = shared_of(&remote).unwrap();
    assert_eq!(
        shared.paths,
        [
            "a".into(),
            JsString::from_utf16(vec![0xd800]),
            "\u{e000}".into()
        ]
    );
    assert_eq!(shared.unread, [0, 2]);
    assert_eq!(shared.parts[0].at, 1);
    let mut bytes = shared.parts[0].bytes.clone();
    assert_eq!(bytes[0], 0);
    assert!(bytes.len() < 2000);
    bytes.extend(compress_to_vec(&[], 6));
    let text = String::from_utf8(decompress_to_vec(&bytes).unwrap()).unwrap();
    let v = parse(&text).unwrap();
    assert_eq!(v["lines"].as_str(), Some(data.as_str()));
    assert_eq!(v["path"].as_js_str(), Some(&shared.paths[1]));
}

#[test]
fn only_return_selected_records_and_discard_failed_and_dropped_payloads() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut coverage = RemoteCoverage::new(root);
    for (id, project) in [("ok", "a"), ("ok", "b"), ("ok", "bad"), ("lost", "c")] {
        let payload = root.join(project);
        let children = payload.with_extension("children");
        fs::write(&payload, "raw").unwrap();
        fs::create_dir(&children).unwrap();
        coverage.collected(
            id.into(),
            vec![CoveredFile {
                test_file: file(project),
                payload,
                children: Some(children),
                sources: (),
            }],
        );
    }
    let mut logs = vec![];
    let records = coverage.take(
        &"ok".into(),
        ObjectFormat::Sha256,
        |file, format, dropped| {
            assert_eq!(format, ObjectFormat::Sha256);
            if file.test_file.project == "bad" {
                return Err("bad payload".into());
            }
            dropped("missing child");
            Ok(compress_to_vec(br#"{"v":1,"sources":[],"unread":[]}"#, 6))
        },
        |line| logs.push(line),
    );
    assert_eq!(logs.len(), 3);
    assert_eq!(records.len(), 2);
    assert!(shared_of(&records[0]).is_ok());
    assert_eq!(records_without(&records, &[file("b")]), &records[..1]);
    assert!(root.join("c").is_file());
    coverage.drop_run(&"lost".into()).unwrap();
    assert_eq!(fs::read_dir(root).unwrap().count(), 0);
}

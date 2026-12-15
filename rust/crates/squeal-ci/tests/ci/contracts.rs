use squeal_ci::codec::{gunzip, gzip, read_bundle};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn node_zlib(method: &str, data: &[u8]) -> Vec<u8> {
    let mut child=Command::new("node").args(["-e",&format!("process.stdout.write(require('node:zlib').{method}(require('node:fs').readFileSync(0)))")]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(data).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    out.stdout
}
#[test]
fn gzip_node_round_trip_and_strict_framing() {
    for input in [vec![], (0..=255).cycle().take(250000).collect()] {
        let mut encoded = gzip(&input);
        assert_eq!(node_zlib("gunzipSync", &encoded), input);
        assert_eq!(gunzip(&node_zlib("gzipSync", &input)).unwrap(), input);
        let n = encoded.len();
        for i in [0, 2, 3, n - 8, n - 1] {
            encoded[i] ^= 128;
            assert!(gunzip(&encoded).is_err());
            encoded[i] ^= 128;
        }
        assert!(gunzip(&encoded[..n - 1]).is_err());
        encoded.insert(n - 8, 0);
        assert!(gunzip(&encoded).is_err());
    }
}
#[test]
fn concatenated_node_members_require_individual_trailers_and_exact_eof() {
    let doc = br#"{
        "format":"squeal-results/1",
        "header":{"squealVersion":"1","keyFormat":21,"commit":null,"dirty":false,
                  "createdAt":0,"source":{"kind":"local"}},
        "environments":[],"testFiles":[],"observedStartup":[],"results":[]
    }"#;
    let gzip = |s: &[u8]| node_zlib("gzipSync", s);
    let first = gzip(&doc[..5]);
    let second = gzip(&doc[5..]);
    let mut two = [first.clone(), second].concat();
    assert_eq!(gunzip(&two).unwrap(), doc);
    let three = [first.clone(), gzip(&doc[5..15]), gzip(&doc[15..])].concat();
    assert_eq!(gunzip(&three).unwrap(), doc);
    for len in first.len() + 1..two.len() {
        assert!(gunzip(&two[..len]).is_err());
    }
    for offset in [first.len(), two.len() - 8, two.len() - 4] {
        two[offset] ^= 1;
        assert!(gunzip(&two).is_err());
        two[offset] ^= 1;
    }
    read_bundle(&two).unwrap();
    for tail in [
        &[0][..],
        &[0, 0],
        &[0, 1],
        &[&[0][..], &gzip(b"")].concat(),
        b"junk",
    ] {
        let input = [&two[..], tail].concat();
        assert!(gunzip(&input).is_err(), "tail {tail:?}");
        assert!(read_bundle(&input).is_err(), "tail {tail:?}");
    }
    assert!(gunzip(&[]).is_err());
}

use squeal_ci::{endpoints::hash_in_child, git_names::*, withheld::*};
#[cfg(target_os = "linux")]
use squeal_json::Object;
use squeal_json::{Value, object, parse, to_string};
use std::{fs, path::Path};
use tempfile::tempdir;
#[cfg(target_os = "linux")]
fn list(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}
fn record(root: &Path, i: &Value) -> Value {
    for (name, data) in i["files"].as_object().unwrap().iter() {
        fs::write(root.join(name.as_str().unwrap()), data.as_str().unwrap()).unwrap();
    }
    let r = read_recorded(root).unwrap();
    let w = &r["withheld"];
    object! {"touched"=>r["touched"].clone(),"withheld"=>w.clone(),"line"=>(!w.is_null()).then(||format!("squeal ci record: {}\n",withheld_line(w)))}
}
#[cfg(target_os = "linux")]
fn names(root: &Path, i: &Value) -> Value {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    git(root, &["init", "-q"]).unwrap();
    for tracked in [true, false] {
        for entry in i["tree"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["tracked"].as_bool() == Some(tracked))
        {
            let hex = entry["pathHex"].as_str().unwrap();
            let data: Vec<_> = (0..hex.len())
                .step_by(2)
                .map(|p| u8::from_str_radix(&hex[p..p + 2], 16).unwrap())
                .collect();
            let file = root.join(OsStr::from_bytes(&data));
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "x\n").unwrap();
        }
        if tracked {
            git(root, &["add", "--all"]).unwrap();
            git(
                root,
                &[
                    "-c",
                    "user.email=a@b",
                    "-c",
                    "user.name=a",
                    "commit",
                    "-qm",
                    "bytes",
                ],
            )
            .unwrap();
        }
    }
    if i["call"] == "trackedRewrites" {
        let paths: Vec<_> = i["rewritten"]
            .as_array()
            .unwrap()
            .iter()
            .map(list)
            .collect();
        let asked = squeal_keys::js::sorted_unique(paths.iter().flatten());
        object! {"pathspecs"=>fits_pathspecs(&asked),"tracked"=>tracked_rewrites(root,&paths).unwrap()}
    } else {
        let dirs = list(&i["directories"]);
        let below = listings_below_here(root, &dirs).unwrap();
        let mut map = Object::new();
        for d in list(&i["below"]) {
            map.insert(&d, below(&d));
        }
        object! {"pathspecs"=>fits_pathspecs(&dirs),"below"=>map}
    }
}
#[test]
fn all_ci_vectors() {
    let mut lines = include_str!("../../../../../test/contracts/ci/ci.jsonl").lines();
    assert_eq!(
        parse(lines.next().unwrap()).unwrap()["contract"],
        "squeal-ci"
    );
    let mut seen = [0; 4];
    for line in lines {
        let row = parse(line).unwrap();
        let i = &row["input"];
        let dir = tempdir().unwrap();
        let root = dir.path();
        let out = match row["kind"].as_str().unwrap() {
            "withheld-record" => {
                seen[0] += 1;
                record(root, i)
            }
            "withheld-export" => {
                seen[1] += 1;
                let c = &i["counts"];
                object! {"fileLines"=>withheld_lines(i["withheld"].as_array().unwrap()),"counts"=>counts_text(c,i["file"].as_str().unwrap()),"nothing"=>nothing_text(c)}
            }
            "git-names" => {
                seen[2] += 1;
                #[cfg(target_os = "linux")]
                {
                    names(root, i)
                }
                #[cfg(not(target_os = "linux"))]
                {
                    continue;
                }
            }
            "end-child-start" => {
                seen[3] += 1;
                let run = Command::new(std::env::current_exe().unwrap())
                    .current_dir(root)
                    .args([
                        "--exact",
                        "ci::contracts::child_start_probe",
                        "--quiet",
                        "--nocapture",
                    ])
                    .env("SQUEAL_TEST_BAD_RELAUNCH", i["relaunch"].as_str().unwrap())
                    .output()
                    .unwrap();
                // Strip libtest's own banner, not the probe's output or errors.
                let stdout = String::from_utf8(run.stdout).unwrap();
                let (_, result) = stdout.split_once("running 1 test\n").unwrap();
                object! {"stdout"=>result,"status"=>i64::from(run.status.code().unwrap()),"stderr"=>String::from_utf8(run.stderr).unwrap()}
            }
            other => panic!("unknown vector {other}"),
        };
        assert_eq!(
            to_string(&out),
            to_string(&row["output"]),
            "{}",
            to_string(&row["name"])
        );
    }
    assert_eq!(seen, [14, 6, 7, 1]);
}
#[test]
fn utf8_and_byte_limit() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q"]).unwrap();
    fs::create_dir_all(root.join("ü/x")).unwrap();
    fs::write(root.join("ü/x/!"), "x").unwrap();
    git(root, &["add", "."]).unwrap();
    assert!(fits_pathspecs(&[format!("{}a", "ü".repeat(8191))]));
    assert!(!fits_pathspecs(&["ü".repeat(8192)]));
    assert_eq!(
        listings_below_here(root, &["ü".into()]).unwrap()("ü"),
        ["ü/", "ü/x/"]
    );
    assert_eq!(
        tracked_rewrites(root, &[vec!["ü/x/!".into(), "u".into()]]).unwrap()[0],
        ["ü/x/!"]
    );
}
#[test]
fn part_formats_and_invalid_endpoints() {
    use squeal_ci::parts::*;
    let dir = tempdir().unwrap();
    for n in 3..=6 {
        let p = object! {"format"=>format!("squeal-ci-part/{n}"),"header"=>object!{},"testFiles"=>squeal_json::array![],"projects"=>squeal_json::array![],"evidence"=>object!{}};
        let file = write_part(dir.path(), &p).unwrap();
        assert_eq!(read_part(&file).unwrap(), p);
    }
    assert_eq!(read_parts_in(&[dir.path().to_owned()]).unwrap().len(), 4);
    let bad = object! {"format"=>PART_FORMAT,"header"=>object!{},"projects"=>squeal_json::array![],"testFiles"=>squeal_json::array![],"evidence"=>object!{},"stable"=>true};
    assert!(
        read_part(&write_part(dir.path(), &bad).unwrap())
            .unwrap_err()
            .ends_with("a bad stable")
    );
}

#[test]
fn child_start_probe() {
    let Some(name) = std::env::var_os("SQUEAL_TEST_BAD_RELAUNCH") else {
        return;
    };
    let root = std::env::current_dir().unwrap();
    let error = hash_in_child(
        &root.join(name),
        &root,
        &object! {"commit"=>Value::Null},
        None,
    )
    .unwrap_err();
    std::thread::sleep(std::time::Duration::from_millis(500));
    println!("{}", to_string(&Value::from(vec![error])));
    std::process::exit(0);
}

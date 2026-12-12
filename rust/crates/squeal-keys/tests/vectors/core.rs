//! The environment hash, the check key and its parts, file and listing
//! hashes, ids, order and stat times (`test/contracts/keys/core-vectors.ts`).

use crate::Outcome;
use crate::input::{Table, bytes, int, pairs, text, texts};
use squeal_json::{Value, object};
use squeal_keys::check_key::{
    TestFile, check_key, encode_segment, key_from_segments, runtime_identity,
};
use squeal_keys::digest::hex;
use squeal_keys::environment::{
    CoreEnvironment, RunnerEnvironment, environment_hash, environment_record,
};
use squeal_keys::files::{
    ABSENT_LISTING, GitEntry, ObjectFormat, blob_hash, clone_id, git_entry_hash, names_hash,
    worktree_id,
};
use squeal_keys::js::{sort_utf16, stat_ms};

pub fn reproduce(kind: &str, input: &Value) -> Outcome {
    let output = match kind {
        "environmentHash" | "environmentRecord" => environment(kind, input),
        "checkKey" => {
            let table = Table::of(&input["hashes"]);
            let closure = texts(&input["closure"]);
            Value::from(check_key(
                text(input, "env"),
                test_file(&input["testFile"]),
                &closure,
                |p| table.hash(p),
                text(input, "dependencies"),
            ))
        }
        "encodeSegment" => Value::from(hex(encode_segment(
            text(input, "path"),
            input["hash"].as_str(),
        )
        .as_bytes())),
        "keyFromSegments" => {
            let segments: Vec<String> = texts(&input["segments"])
                .iter()
                .map(|s| String::from_utf8(bytes(s)).expect("a segment is UTF-8"))
                .collect();
            Value::from(key_from_segments(
                text(input, "env"),
                test_file(&input["testFile"]),
                &segments,
                text(input, "dependencies"),
                text(input, "runtime"),
            ))
        }
        "runtimeIdentity" => Value::from(runtime_identity(
            &texts(&input["paths"]),
            &texts(&input["missing"]),
        )),
        "blobHash" => {
            let format = match text(input, "format") {
                "sha1" => ObjectFormat::Sha1,
                "sha256" => ObjectFormat::Sha256,
                other => panic!("object format {other}"),
            };
            Value::from(blob_hash(&bytes(text(input, "bytes")), format))
        }
        "namesHash" => Value::from(names_hash(&texts(&input["names"]))),
        "constant" => Value::from(ABSENT_LISTING),
        "gitEntryByKind" => Value::from(git_entry_hash(git_entry(text(input, "kind")))),
        "worktreeId" => Value::from(worktree_id(text(input, "realPath"))),
        "cloneId" => Value::from(clone_id(text(input, "commonDir"))),
        "compare" => {
            let mut values = texts(&input["values"]);
            sort_utf16(&mut values);
            Value::from(values)
        }
        "statMs" => Value::from(stat_ms(int(input, "sec"), int(input, "nsec"))),
        _ => return None,
    };
    Some(output)
}

pub fn test_file(value: &Value) -> TestFile<'_> {
    TestFile {
        project: text(value, "project"),
        path: text(value, "path"),
    }
}

pub fn git_entry(kind: &str) -> Option<GitEntry> {
    match kind {
        "directory" => Some(GitEntry::Directory),
        "file" => Some(GitEntry::File),
        "absent" => None,
        other => panic!("git entry kind {other}"),
    }
}

pub fn environments(input: &Value) -> (CoreEnvironment, RunnerEnvironment) {
    let (c, r) = (&input["core"], &input["runner"]);
    let core = CoreEnvironment {
        node_version: text(c, "nodeVersion").to_owned(),
        platform: text(c, "platform").to_owned(),
        arch: text(c, "arch").to_owned(),
        installed_dependencies: text(c, "installedDependencies").to_owned(),
        env: pairs(&c["env"]),
    };
    let runner = RunnerEnvironment {
        project: text(r, "project").to_owned(),
        runner_name: text(r, "runnerName").to_owned(),
        runner_version: text(r, "runnerVersion").to_owned(),
        adapter_version: text(r, "adapterVersion").to_owned(),
        resolved_config: text(r, "resolvedConfig").to_owned(),
        files: texts(&r["files"]),
    };
    (core, runner)
}

fn environment(kind: &str, input: &Value) -> Value {
    let (core, runner) = environments(input);
    let table = Table::of(&input["hashes"]);
    // `hashTable` answers every path, `null` for an unlisted one.
    let hash_of = |p: &str| Some(table.hash(p));
    let format = int(input, "format");
    if kind == "environmentHash" {
        return Value::from(environment_hash(&core, &runner, hash_of, format).expect("hashed"));
    }
    let ci = input["ci"].as_bool().expect("ci is a boolean");
    let record = environment_record(&core, &runner, hash_of, ci, format).expect("hashed");
    object! { "hash" => record.hash, "descriptor" => record.descriptor.to_json() }
}

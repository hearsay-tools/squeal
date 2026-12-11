//! The lint key and its parts, the line, body and lint fingerprint hashes,
//! and the walk hash and view (`test/contracts/keys/lint-vectors.ts`).

use crate::Outcome;
use crate::core::git_entry;
use crate::input::{Table, bytes, int, pairs, text, texts};
use squeal_json::Value;
use squeal_keys::files::{GIT_ENTRY_PATH, git_entry_hash};
use squeal_keys::lint::{
    FileInputs, KeyBasis, LintKeyer, lint_environment, lint_key, program_segment,
};
use squeal_keys::text_hash::{Finding, body_hash, line_hash, lint_fingerprint};
use squeal_keys::walk::{ViewRead, walk_hash, walk_view};

pub fn reproduce(kind: &str, input: &Value) -> Outcome {
    let output = match kind {
        "programSegment" => {
            let listing: Vec<(String, String)> = input["listing"]
                .as_array()
                .expect("a listing")
                .iter()
                .map(|e| (text(e, "path").to_owned(), text(e, "hash").to_owned()))
                .collect();
            let outside = Table::of(&input["outside"]);
            Value::from(program_segment(
                &listing,
                &texts(&input["program"]),
                &texts(&input["extensions"]),
                text(input, "installed"),
                |p| outside.hash(p),
            ))
        }
        "lintEnvironment" => {
            let blobs = Table::of(&input["blobs"]);
            let lint = &input["lint"];
            Value::from(lint_environment(
                &basis(&input["basis"]),
                &texts(&lint["include"]),
                &texts(&lint["exclude"]),
                |p| blobs.hash(p),
            ))
        }
        "lintKey" => {
            let blobs = Table::of(&input["blobs"]);
            Value::from(lint_key(
                text(input, "path"),
                file_inputs(&input["inputs"]),
                &basis(&input["basis"]),
                |p| blobs.hash(p),
                text(input, "segment"),
            ))
        }
        "createLintKeyer" => {
            let blobs = Table::of(&input["blobs"]);
            let basis = basis(&input["basis"]);
            let mut keyer = LintKeyer::new(&basis, |p: &str| blobs.hash(p));
            let files = input["files"].as_array().expect("files");
            let keys: Vec<String> = files
                .iter()
                .map(|f| {
                    keyer.key(
                        text(f, "path"),
                        file_inputs(&f["inputs"]),
                        text(input, "segment"),
                    )
                })
                .collect();
            Value::from(keys)
        }
        "lineHash" => Value::from(line_hash(text(input, "line"))),
        "bodyHash" => {
            let offset = |field| usize::try_from(int(input, field)).expect("an offset");
            Value::from(body_hash(text(input, "text"), offset("from"), offset("to")))
        }
        "lintFingerprint" => {
            let findings: Vec<Finding<'_>> = input["findings"]
                .as_array()
                .expect("findings")
                .iter()
                .map(|f| Finding {
                    rule: f["rule"].as_str(),
                    message: text(f, "message"),
                })
                .collect();
            Value::from(lint_fingerprint(&findings))
        }
        "walkView" => view(input),
        "walkHash" => Value::from(walk_hash(&bytes(text(input, "bytes")))),
        _ => return None,
    };
    Some(output)
}

fn basis(value: &Value) -> KeyBasis {
    let snapshot = &value["snapshot"];
    let declaration = &snapshot["declaration"];
    KeyBasis {
        tool: text(declaration, "tool").to_owned(),
        tool_version: text(declaration, "toolVersion").to_owned(),
        provider_version: int(declaration, "providerVersion"),
        config_files: texts(&declaration["configFiles"]),
        closure: texts(&snapshot["closure"]),
        packages: texts(&snapshot["packages"]),
        env: pairs(&snapshot["env"]),
        installed: text(value, "installed").to_owned(),
        node_major: int(value, "nodeMajor"),
    }
}

fn file_inputs(value: &Value) -> FileInputs<'_> {
    FileInputs {
        config: text(value, "config"),
        whole_program: value["wholeProgram"]
            .as_bool()
            .expect("wholeProgram is a boolean"),
    }
}

/// The vector's scheduler context: fixed tables, a scratch root that holds
/// only `.git`, and no listing views.
fn view(input: &Value) -> Value {
    let table = Table::of(&input["hashes"]);
    let entry = git_entry(text(input, "gitEntry"));
    let read = |path: &str| {
        if path.ends_with('/') {
            return ViewRead::Unknown;
        }
        let hash = if path == GIT_ENTRY_PATH {
            git_entry_hash(entry)
        } else {
            // An unlisted path is no file on the scratch root: absent too.
            table.hash(path)
        };
        hash.map_or(ViewRead::Absent, ViewRead::Hash)
    };
    Value::from(walk_view(
        text(input, "environment"),
        text(input, "installed"),
        &texts(&input["list"]),
        read,
    ))
}

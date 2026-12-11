//! The lint key of a file, its environment and the whole-program segment
//! (`lint/pass/keys.ts`, spec 017 D5 and D7).

use crate::check_key::{TestFile, check_key, encode_segment, key_from_segments};
use crate::digest::sha256_text;
use crate::js::{compare_utf16, sorted_unique};
use squeal_json::{Value, to_string};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

/// Raised when what a lint key holds changes, so an old key never reads as a new one.
pub const LINT_KEY: &str = "squeal-lint-key/4";

/// The extensions whose listed files' blobs a program segment holds, beside the tool's own.
pub const MODULE_EXTENSIONS: [&str; 9] = [
    ".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx", ".json",
];

/// What every file's key holds beside its own config and bytes (`KeyBasis`).
#[derive(Clone, Debug, Default)]
pub struct KeyBasis {
    pub tool: String,
    pub tool_version: String,
    pub provider_version: i64,
    pub config_files: Vec<String>,
    /// The config files' closure.
    pub closure: Vec<String>,
    /// Packages the config loaded; with none, the install fingerprint is left out.
    pub packages: Vec<String>,
    /// The keyed variables, in any order.
    pub env: Vec<(String, String)>,
    /// The whole install fingerprint.
    pub installed: String,
    pub node_major: i64,
}

/// One file's computed config and whether its key holds the program segment.
#[derive(Clone, Copy, Debug)]
pub struct FileInputs<'a> {
    pub config: &'a str,
    pub whole_program: bool,
}

/// The parts every file shares: tool, versions, packages and keyed variables.
fn shared(basis: &KeyBasis) -> Vec<Value> {
    let mut env = basis.env.clone();
    env.sort_by(|(a, _), (b, _)| compare_utf16(a, b));
    vec![
        Value::from(&basis.tool),
        Value::from(&basis.tool_version),
        Value::from(basis.provider_version),
        Value::from(basis.node_major),
        if basis.packages.is_empty() {
            Value::Null
        } else {
            Value::from(&basis.installed)
        },
        Value::from(env),
    ]
}

/// The config files and their closure, sorted and unique.
fn config_inputs(basis: &KeyBasis) -> Vec<String> {
    sorted_unique(basis.config_files.iter().chain(&basis.closure))
}

/// Each config input with its blob, `None` for no file (`keyInputs(...).files`).
pub fn key_input_files(
    basis: &KeyBasis,
    mut blob_of: impl FnMut(&str) -> Option<String>,
) -> Vec<(String, Option<String>)> {
    config_inputs(basis)
        .into_iter()
        .map(|path| {
            let blob = blob_of(&path);
            (path, blob)
        })
        .collect()
}

/// The cursor's environment (`environmentOf`): every included file is keyed again when it moves.
pub fn lint_environment<S: AsRef<str>>(
    basis: &KeyBasis,
    include: &[S],
    exclude: &[S],
    blob_of: impl FnMut(&str) -> Option<String>,
) -> String {
    let list = |items: &[S]| Value::from(items.iter().map(AsRef::as_ref).collect::<Vec<&str>>());
    let mut encoded = vec![Value::from(LINT_KEY)];
    encoded.extend(shared(basis));
    encoded.push(Value::from(&basis.config_files));
    encoded.push(Value::from(key_input_files(basis, blob_of)));
    encoded.push(list(include));
    encoded.push(list(exclude));
    sha256_text(&to_string(&Value::Array(encoded)))
}

/// Node's `path.posix.extname`: from the last `.` of the last segment, not a leading one.
pub fn extname(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    let base = trimmed.rfind('/').map_or(trimmed, |i| &trimmed[i + 1..]);
    match base.rfind('.') {
        Some(i) if i > 0 && base != ".." => &base[i..],
        _ => "",
    }
}

/// Whether a segment holds a listed file's blob: a module extension or one the tool lints.
pub fn holds_blob<S: AsRef<str>>(path: &str, extensions: &[S]) -> bool {
    let ext = extname(path);
    MODULE_EXTENSIONS.contains(&ext) || extensions.iter().any(|e| e.as_ref() == ext)
}

/// A package's file: the install fingerprint holds its bytes.
pub fn under_modules(path: &str) -> bool {
    path.starts_with("node_modules/") || path.contains("/node_modules/")
}

/// The whole-program segment (D5): the listing's paths sorted, each with the
/// blob of a module file; then each program file outside it with its blob,
/// `package` under `node_modules` or `-` when absent; then the install
/// fingerprint. `listing` holds `(path, hash)`; `outside` reads a program
/// file not in the listing.
pub fn program_segment<P: AsRef<str>, E: AsRef<str>>(
    listing: &[(String, String)],
    program: &[P],
    extensions: &[E],
    installed: &str,
    mut outside: impl FnMut(&str) -> Option<String>,
) -> String {
    let mut sorted: Vec<&(String, String)> = listing.iter().collect();
    // TypeScript's comparator is `a < b ? -1 : 1`; with unique paths that is a stable UTF-16 sort.
    sorted.sort_by(|a, b| compare_utf16(&a.0, &b.0));
    let mut listed = HashSet::new();
    let mut lines = vec![
        LINT_KEY.to_owned(),
        "program".to_owned(),
        installed.to_owned(),
    ];
    for (path, hash) in sorted {
        listed.insert(path.as_str());
        let blob = if holds_blob(path, extensions) {
            hash.as_str()
        } else {
            ""
        };
        lines.push(format!("{path}\0{blob}"));
    }
    for path in sorted_unique(program.iter().map(AsRef::as_ref)) {
        if listed.contains(path.as_str()) {
            continue;
        }
        let blob = if under_modules(&path) {
            "package".to_owned()
        } else {
            outside(&path).unwrap_or_else(|| "-".to_owned())
        };
        lines.push(format!("{path}\0{blob}"));
    }
    sha256_text(&lines.join("\n"))
}

fn file_environment(head: &[Value], config: &str) -> String {
    let mut encoded = head.to_vec();
    encoded.push(Value::from(config));
    sha256_text(&to_string(&Value::Array(encoded)))
}

fn head(basis: &KeyBasis) -> Vec<Value> {
    let mut head = vec![Value::from(LINT_KEY)];
    head.extend(shared(basis));
    head
}

fn dependencies(inputs: FileInputs<'_>, segment: &str) -> String {
    if inputs.whole_program {
        format!("program:{segment}")
    } else {
        String::new()
    }
}

/// A file's key: `check_key` over a lint environment, the file and its config inputs as the
/// closure, and for a whole-program file `program:<segment>` as its dependencies.
pub fn lint_key(
    path: &str,
    inputs: FileInputs<'_>,
    basis: &KeyBasis,
    blob_of: impl FnMut(&str) -> Option<String>,
    segment: &str,
) -> String {
    let environment = file_environment(&head(basis), inputs.config);
    let mut paths = config_inputs(basis);
    paths.push(path.to_owned());
    let closure = sorted_unique(&paths);
    let file = TestFile {
        project: &basis.tool,
        path,
    };
    check_key(
        &environment,
        file,
        &closure,
        blob_of,
        &dependencies(inputs, segment),
    )
}

/// [`lint_key`] with what every file shares computed once (`createLintKeyer`):
/// byte-identical keys. The config segments are read at the first key.
pub struct LintKeyer<'b, F> {
    basis: &'b KeyBasis,
    blob_of: F,
    head: Vec<Value>,
    environments: HashMap<String, String>,
    config: Option<(Vec<String>, Vec<String>)>,
}

impl<'b, F: FnMut(&str) -> Option<String>> LintKeyer<'b, F> {
    pub fn new(basis: &'b KeyBasis, blob_of: F) -> Self {
        Self {
            basis,
            blob_of,
            head: head(basis),
            environments: HashMap::new(),
            config: None,
        }
    }

    /// The key of one file.
    pub fn key(&mut self, path: &str, inputs: FileInputs<'_>, segment: &str) -> String {
        let blob_of = &mut self.blob_of;
        let (paths, segments) = self.config.get_or_insert_with(|| {
            let paths = config_inputs(self.basis);
            let segments = paths
                .iter()
                .map(|p| encode_segment(p, blob_of(p).as_deref()))
                .collect();
            (paths, segments)
        });
        let at = paths.partition_point(|p| compare_utf16(p, path) == Ordering::Less);
        let own = if paths.get(at).is_some_and(|p| p == path) {
            String::new()
        } else {
            encode_segment(path, blob_of(path).as_deref())
        };
        let (before, after) = segments.split_at(at);
        let parts = [before.concat(), own, after.concat()];
        let head = &self.head;
        let environment = self
            .environments
            .entry(inputs.config.to_owned())
            .or_insert_with(|| file_environment(head, inputs.config));
        let file = TestFile {
            project: &self.basis.tool,
            path,
        };
        key_from_segments(
            environment,
            file,
            &parts,
            &dependencies(inputs, segment),
            "",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extname_as_node_reads_it() {
        let cases = [
            ("src/a.ts", ".ts"),
            ("a.d.ts", ".ts"),
            (".eslintrc", ""),
            ("dir/.eslintrc", ""),
            ("a.", "."),
            ("..", ""),
            ("...", "."),
            ("..a", ".a"),
            ("a.js/", ".js"),
            ("dir.d/file", ""),
            ("", ""),
            ("/", ""),
        ];
        for (path, ext) in cases {
            assert_eq!(extname(path), ext, "{path}");
        }
    }

    #[test]
    fn package_files_are_under_node_modules() {
        assert!(under_modules("node_modules/x/a.js") && under_modules("a/node_modules/x"));
        assert!(!under_modules("my_node_modules/x"));
    }
}

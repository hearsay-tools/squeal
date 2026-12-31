//! Version-six counter. All offsets are UTF-16 code units, even during grammar recovery.
mod parser;
mod rules;
mod walk;

use squeal_json::{Object, Value, object};
use squeal_keys::files::{ObjectFormat, blob_hash};

pub const COUNTER_VERSION: i64 = 6;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Language {
    Typescript,
    Javascript,
    Python,
}
impl Language {
    pub(crate) const ALL: [Self; 3] = [Self::Typescript, Self::Javascript, Self::Python];
    pub fn of(path: &str) -> Option<Self> {
        match std::path::Path::new(path).extension()?.to_str()? {
            "ts" | "tsx" | "mts" | "cts" => Some(Self::Typescript),
            "js" | "jsx" | "mjs" | "cjs" => Some(Self::Javascript),
            "py" => Some(Self::Python),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Typescript => "typescript",
            Self::Javascript => "javascript",
            Self::Python => "python",
        }
    }
}

/// One-based, end-exclusive coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeRange {
    pub start_line: i64,
    pub start_column: i64,
    pub end_line: i64,
    pub end_column: i64,
}
impl CodeRange {
    pub fn json(&self) -> Value {
        object! {
            "startLine" => self.start_line,
            "startColumn" => self.start_column,
            "endLine" => self.end_line,
            "endColumn" => self.end_column
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FunctionCount {
    pub qualified_name: String,
    pub occurrence: i64,
    pub range: CodeRange,
    pub body_hash: String,
    pub complexity: i64,
    pub decisions: Object,
}
impl FunctionCount {
    pub fn json(&self) -> Value {
        object! {
            "qualifiedName" => &self.qualified_name,
            "occurrence" => self.occurrence,
            "range" => self.range.json(),
            "bodyHash" => &self.body_hash,
            "complexity" => self.complexity,
            "decisions" => self.decisions.clone()
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct FileCount {
    pub blob: String,
    pub language: Language,
    pub counter_version: i64,
    pub functions: Vec<FunctionCount>,
    pub errors: Vec<CodeRange>,
}
impl FileCount {
    pub(crate) fn judged(mut self) -> Self {
        for f in &mut self.functions {
            f.decisions = Object::default();
        }
        self
    }
    pub fn json(&self) -> Value {
        object! {
            "blob" => &self.blob,
            "language" => self.language.as_str(),
            "counterVersion" => self.counter_version,
            "functions" => self.functions.iter().map(FunctionCount::json).collect::<Vec<_>>(),
            "errors" => self.errors.iter().map(CodeRange::json).collect::<Vec<_>>()
        }
    }
}

/// Count a decoded file. Pass its actual blob id when decoding changed bytes or git uses SHA-256.
pub fn count_file(text: &str, language: Language, blob: Option<&str>) -> FileCount {
    let source: Vec<_> = text.encode_utf16().collect();
    let python = language == Language::Python;
    let tree = parser::parse(&source, python);
    let (functions, errors) = walk::count(tree.root_node(), &source, python);
    FileCount {
        blob: blob.map_or_else(
            || blob_hash(text.as_bytes(), ObjectFormat::Sha1),
            str::to_owned,
        ),
        language,
        counter_version: COUNTER_VERSION,
        functions,
        errors,
    }
}

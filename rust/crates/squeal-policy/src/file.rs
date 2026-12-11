//! Reading `squeal.config.json` (`loadConfigFile` in `src/core/daemon/config-file.ts`).

use std::fs;
use std::io;
use std::path::Path;

use squeal_json::{Object, Value};

/// Spec 001 D11: the policy file at the worktree's root.
pub const POLICY_FILE: &str = "squeal.config.json";

/// What the policy file holds. Every state but [`ConfigFile::Object`] leaves the defaults in
/// place; the validator of row 032-11 words a problem for the last three.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigFile {
    /// No file: the defaults, with no problem.
    Missing,
    /// The file could not be read (a directory, no permission): the error's text.
    Unreadable(String),
    /// Not JSON, as `JSON.parse` judges it: the parser's message.
    NotJson(String),
    /// JSON, but no object (an array, a string, `null`).
    NotObject(Value),
    /// A JSON object: the keys the file sets.
    Object(Object),
}

/// Reads `<root>/squeal.config.json`. Its bytes are decoded as UTF-8 with U+FFFD for invalid
/// sequences, as `readFileSync(path, "utf8")` decodes them, then parsed as `JSON.parse` does.
pub fn read_config(root: &Path) -> ConfigFile {
    let bytes = match fs::read(root.join(POLICY_FILE)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return ConfigFile::Missing,
        Err(error) => return ConfigFile::Unreadable(error.to_string()),
    };
    match squeal_json::parse(&String::from_utf8_lossy(&bytes)) {
        Ok(Value::Object(object)) => ConfigFile::Object(object),
        Ok(other) => ConfigFile::NotObject(other),
        Err(error) => ConfigFile::NotJson(error.to_string()),
    }
}

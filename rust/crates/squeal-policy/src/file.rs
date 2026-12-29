//! Reading `squeal.config.json` (`loadConfigFile` in `src/core/daemon/config-file.ts`).

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use squeal_json::{JsString, Object, Value};

/// Spec 001 D11: the policy file at the worktree's root.
pub const POLICY_FILE: &str = "squeal.config.json";

/// What the policy file holds. Every state but [`ConfigFile::Object`] leaves the defaults in
/// place, and every state but [`ConfigFile::Missing`] and [`ConfigFile::Object`] is one problem.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigFile {
    /// No file (`isMissing`: `ENOENT`, `ENOTDIR`, or `EISDIR`, a directory in its place): the
    /// defaults, with no problem.
    Missing,
    /// The file could not be read: `String(error)` of Node's error, as
    /// `Error: EACCES: permission denied, open '<path>'`.
    Unreadable(String),
    /// Not JSON: the message `JSON.parse` throws, as V8 words it.
    NotJson(JsString),
    /// JSON, but no object (an array, a string, `null`).
    NotObject(Value),
    /// A JSON object: the keys the file sets.
    Object(Object),
}

/// Reads `<root>/squeal.config.json`. Its bytes are decoded as UTF-8 with U+FFFD for invalid
/// sequences, as `readFileSync(path, "utf8")` decodes them, then parsed as `JSON.parse` does.
pub fn read_config(root: &Path) -> ConfigFile {
    read(root).map_or_else(|file| file, |bytes| parse_config(&bytes))
}

/// Status uses the same group decisions and source locations as the daemon.
pub fn read_background(root: &Path) -> (ConfigFile, crate::LoadedPolicy) {
    match read(root) {
        Err(file) => {
            let loaded = crate::LoadedPolicy::of(&file);
            (file, loaded)
        }
        Ok(bytes) => {
            let file = parse_config(&bytes);
            let loaded = crate::LoadedPolicy::background(&file, &bytes);
            (file, loaded)
        }
    }
}

fn read(root: &Path) -> Result<Vec<u8>, ConfigFile> {
    let path = root.join(POLICY_FILE);
    let mut bytes = Vec::new();
    let read = File::open(&path)
        .map_err(|error| (error, "open"))
        .and_then(|mut file| {
            file.read_to_end(&mut bytes)
                .map_err(|error| (error, "read"))
        });
    if let Err((error, syscall)) = read {
        return Err(match error.raw_os_error() {
            Some(code) if is_missing(code) => ConfigFile::Missing,
            _ => ConfigFile::Unreadable(node_error(&error, syscall, &path)),
        });
    }
    Ok(bytes)
}

/// The daemon reads only a regular file up to 1 MiB. A missing file gives
/// defaults; malformed content keeps the same problems as [`crate::load_policy`].
pub fn load_bounded_policy(root: &Path) -> io::Result<crate::LoadedPolicy> {
    use rustix::fs::{Mode, OFlags, open};
    const LIMIT: u64 = 1 << 20;
    let path = root.join(POLICY_FILE);
    // Inspect and read the same descriptor. Even a FIFO substituted before
    // open must not block an engine or hook.
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let file = match open(&path, flags, Mode::empty()) {
        Err(rustix::io::Errno::NOENT) => return Ok(crate::LoadedPolicy::defaults()),
        Err(e) => return Err(io::Error::other(format!("{}: {e}", path.display()))),
        Ok(fd) => File::from(fd),
    };
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("expected regular squeal.config.json"));
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() > LIMIT as usize {
        return Err(io::Error::other("squeal.config.json exceeds 1 MiB"));
    }
    Ok(crate::LoadedPolicy::background(
        &parse_config(&bytes),
        &bytes,
    ))
}

pub(crate) fn parse_config(bytes: &[u8]) -> ConfigFile {
    let text = String::from_utf8_lossy(bytes);
    match squeal_json::parse(&text) {
        Ok(Value::Object(object)) => ConfigFile::Object(object),
        Ok(other) => ConfigFile::NotObject(other),
        Err(error) => {
            let units: Vec<u16> = text.encode_utf16().collect();
            // `squeal_json` refuses nesting deeper than 1,000 levels, which `JSON.parse` takes: no
            // V8 message exists for it (`test/contracts/policy/README.md`, "Left out").
            let message = crate::v8_json::parse_error(&units)
                .unwrap_or_else(|| JsString::from(error.to_string()));
            ConfigFile::NotJson(message)
        }
    }
}

/// `isMissing` (`src/core/fs/errors.ts`): `ENOENT`, `ENOTDIR`, `EISDIR`.
fn is_missing(code: i32) -> bool {
    [libc_errno::ENOENT, libc_errno::ENOTDIR, libc_errno::EISDIR].contains(&code)
}

/// `String(error)` of the error `readFileSync` throws: `Error: <CODE>: <libuv message>,
/// <syscall>`, with `'<path>'` after `open`, whose error names the path.
pub fn node_error(error: &io::Error, syscall: &str, path: &Path) -> String {
    let (code, message) = error
        .raw_os_error()
        .and_then(libc_errno::uv_name)
        .map_or_else(
            || {
                let n = error.raw_os_error().unwrap_or(0);
                let unknown = format!("Unknown system error -{n}");
                (unknown.clone(), unknown)
            },
            |(code, message)| (code.to_owned(), message.to_owned()),
        );
    let at = match syscall {
        "open" => format!("open '{}'", path.display()),
        other => other.to_owned(),
    };
    format!("Error: {code}: {message}, {at}")
}

/// The errno values of Linux and macOS that reading a file can give, with libuv's names and
/// messages (`uv_err_name`, `uv_strerror`).
mod libc_errno {
    #[cfg(target_os = "macos")]
    mod values {
        pub const ENOENT: i32 = 2;
        pub const EIO: i32 = 5;
        pub const ENXIO: i32 = 6;
        pub const ENOMEM: i32 = 12;
        pub const EACCES: i32 = 13;
        pub const EBUSY: i32 = 16;
        pub const ENODEV: i32 = 19;
        pub const ENOTDIR: i32 = 20;
        pub const EISDIR: i32 = 21;
        pub const EINVAL: i32 = 22;
        pub const ENFILE: i32 = 23;
        pub const EMFILE: i32 = 24;
        pub const ETXTBSY: i32 = 26;
        pub const EFBIG: i32 = 27;
        pub const EAGAIN: i32 = 35;
        pub const ELOOP: i32 = 62;
        pub const ENAMETOOLONG: i32 = 63;
        pub const EOVERFLOW: i32 = 84;
        pub const EPERM: i32 = 1;
    }
    #[cfg(not(target_os = "macos"))]
    mod values {
        pub const EPERM: i32 = 1;
        pub const ENOENT: i32 = 2;
        pub const EIO: i32 = 5;
        pub const ENXIO: i32 = 6;
        pub const EAGAIN: i32 = 11;
        pub const ENOMEM: i32 = 12;
        pub const EACCES: i32 = 13;
        pub const EBUSY: i32 = 16;
        pub const ENODEV: i32 = 19;
        pub const ENOTDIR: i32 = 20;
        pub const EISDIR: i32 = 21;
        pub const EINVAL: i32 = 22;
        pub const ENFILE: i32 = 23;
        pub const EMFILE: i32 = 24;
        pub const ETXTBSY: i32 = 26;
        pub const EFBIG: i32 = 27;
        pub const ENAMETOOLONG: i32 = 36;
        pub const ELOOP: i32 = 40;
        pub const EOVERFLOW: i32 = 75;
    }
    pub use values::*;

    pub fn uv_name(code: i32) -> Option<(&'static str, &'static str)> {
        let names = [
            (EPERM, "EPERM", "operation not permitted"),
            (EIO, "EIO", "i/o error"),
            (ENXIO, "ENXIO", "no such device or address"),
            (EAGAIN, "EAGAIN", "resource temporarily unavailable"),
            (ENOMEM, "ENOMEM", "not enough memory"),
            (EACCES, "EACCES", "permission denied"),
            (EBUSY, "EBUSY", "resource busy or locked"),
            (ENODEV, "ENODEV", "no such device"),
            (EINVAL, "EINVAL", "invalid argument"),
            (ENFILE, "ENFILE", "file table overflow"),
            (EMFILE, "EMFILE", "too many open files"),
            (ETXTBSY, "ETXTBSY", "text file is busy"),
            (EFBIG, "EFBIG", "file too large"),
            (ENAMETOOLONG, "ENAMETOOLONG", "name too long"),
            (ELOOP, "ELOOP", "too many symbolic links encountered"),
            (
                EOVERFLOW,
                "EOVERFLOW",
                "value too large for defined data type",
            ),
        ];
        names
            .into_iter()
            .find(|(n, _, _)| *n == code)
            .map(|(_, name, message)| (name, message))
    }
}

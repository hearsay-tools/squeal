//! Refusals (row 032-403, decision 25924): a FIFO or a device, directly or through a symlink,
//! and a file past the byte limit are errors whose text names the path, the reason and a remedy;
//! a socket stays TypeScript's read error and the defaults. Nothing blocks.

use super::test_dir::{Dir, load};
use super::*;
use std::fs;
use std::sync::mpsc;
use std::time::Duration;

/// `load_within` on another thread, which must answer within five seconds.
fn answered(path: &Path, limit: u64) -> io::Result<UserConfig> {
    let (tx, rx) = mpsc::channel();
    let path = path.to_owned();
    std::thread::spawn(move || tx.send(load_within(&path, 4, limit)).unwrap());
    rx.recv_timeout(Duration::from_secs(5))
        .expect("the read must not block")
}

fn fifo(path: &Path) {
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};

    // rustix has neither mknodat nor mkfifoat on macOS.
    let made = std::process::Command::new("mkfifo")
        .args(["-m", "600"])
        .arg(path)
        .status()
        .expect("could not run mkfifo");
    assert!(made.success(), "mkfifo {}: {made}", path.display());
    let meta = fs::symlink_metadata(path).unwrap();
    assert!(meta.file_type().is_fifo());
    assert_eq!(meta.permissions().mode() & 0o7777, 0o600);
}

/// The error's text: the path, then the reason, then why and what to do.
fn said(error: &io::Error, path: &Path, reason: &str, remedy: &str) {
    let text = error.to_string();
    let head = format!("personal settings file {} {reason}", path.display());
    assert!(text.starts_with(&head), "{text}");
    assert!(text.contains("work that needs them is refused"), "{text}");
    assert!(text.ends_with(remedy), "{text}");
}

const SPECIAL_REMEDY: &str =
    "Replace it with a regular JSON file, or remove it to use the defaults.";

#[test]
fn a_fifo_without_a_writer_is_refused_at_once_directly_and_through_a_symlink() {
    let dir = Dir::new();
    let path = dir.0.join("config.json");
    fifo(&path);
    let error = answered(&path, MAX_BYTES).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::Unsupported);
    said(
        &error,
        &path,
        "is a FIFO (named pipe), not a regular file",
        SPECIAL_REMEDY,
    );
    let link = dir.0.join("link.json");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    let error = answered(&link, MAX_BYTES).unwrap_err();
    said(
        &error,
        &link,
        "is a FIFO (named pipe), not a regular file",
        SPECIAL_REMEDY,
    );
}

#[test]
fn a_device_is_refused_where_typescript_parses_its_bytes() {
    let dev_null = Path::new("/dev/null");
    let error = answered(dev_null, MAX_BYTES).unwrap_err();
    said(
        &error,
        dev_null,
        "is a character device, not a regular file",
        SPECIAL_REMEDY,
    );
    let dir = Dir::new();
    let link = dir.0.join("config.json");
    std::os::unix::fs::symlink(dev_null, &link).unwrap();
    assert_eq!(
        answered(&link, MAX_BYTES).unwrap_err().kind(),
        io::ErrorKind::Unsupported
    );
}

#[test]
fn a_socket_is_typescripts_read_error_and_the_defaults() {
    let dir = Dir::new();
    let path = dir.0.join("config.json");
    let _listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    let config = answered(&path, MAX_BYTES).unwrap();
    assert_eq!(config.host_slots, 3);
    // Node has no name for what macOS says (EOPNOTSUPP).
    let said = if cfg!(target_os = "macos") {
        "Unknown system error -102: Unknown system error -102"
    } else {
        "ENXIO: no such device or address"
    };
    assert_eq!(
        config.problems,
        [JsString::from(format!(
            "could not be read: Error: {said}, open '{}'",
            path.display()
        ))]
    );
}

#[test]
fn the_limit_is_read_and_one_byte_more_is_refused_without_quoting_the_file() {
    let dir = Dir::new();
    let text = r#"{"capacity":{"hostSlots":2},"secret":"s3cr3t"}"#;
    let path = dir.file(text);
    let limit = text.len() as u64;
    assert_eq!(answered(&path, limit).unwrap().host_slots, 2);
    let error = answered(&path, limit - 1).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::FileTooLarge);
    said(
        &error,
        &path,
        &format!(
            "is {limit} bytes, more than the {} bytes Squeal reads",
            limit - 1
        ),
        "Make it smaller, or remove it to use the defaults.",
    );
    assert!(!error.to_string().contains("s3cr3t"));
}

#[test]
fn a_sparse_file_past_the_real_limit_is_refused_by_its_size_unread() {
    let dir = Dir::new();
    let path = dir.0.join("config.json");
    let file = fs::File::create(&path).unwrap();
    file.set_len(MAX_BYTES + 1).unwrap();
    // The size alone refuses it: a read of 512 MiB of zeros would say "not valid JSON".
    let error = answered(&path, MAX_BYTES).unwrap_err();
    said(
        &error,
        &path,
        "is 536870888 bytes, more than the 536870887 bytes Squeal reads",
        "Make it smaller, or remove it to use the defaults.",
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_file_that_grows_past_the_limit_on_the_descriptor_is_refused() {
    // A procfs file states size 0 and gives more: as a file grown after `fstat`.
    let path = Path::new("/proc/self/maps");
    let error = answered(path, 16).unwrap_err();
    said(
        &error,
        path,
        "grew while it was read, more than the 16 bytes Squeal reads",
        "Make it smaller, or remove it to use the defaults.",
    );
}

#[test]
fn a_file_within_the_limit_is_read_whole() {
    let dir = Dir::new();
    let pad = "x".repeat(2 << 20);
    let text = format!(r#"{{"pad":"{pad}","capacity":{{"hostSlots":2}}}}"#);
    let config = load(&dir.file(&text), 8);
    assert_eq!(config.host_slots, 2);
    assert_eq!(config.problems, [JsString::from("unknown key \"pad\"")]);
}

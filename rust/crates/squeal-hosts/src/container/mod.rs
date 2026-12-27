//! Native Rust container runner host (032 Wave 8a, row 032-277).
mod attach;
mod batch;
mod beside;
mod consent;
mod docker;
mod guard;
mod key;
mod leftover;
mod manager;
mod preflight;
mod runner;
mod shell;
mod verified;
mod wrapper;

pub use batch::{Batch, ContainerReport};
pub use beside::Beside;
pub use consent::ConsentSettings;
pub use docker::{Cut, DockerCall, DockerCli, RealDocker};
pub use guard::{MANAGED_LABEL, guarded};
pub use key::ContainerKey;
pub use preflight::{ImageInfo, Ready, Refusal, State};
pub use runner::{Admission, ContainerOptions, ContainerRunner};
pub use wrapper::mark;

use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

// A substituted FIFO must not turn a bounded host probe into a blocking read.
fn read_regular(path: &Path, limit: u64) -> io::Result<String> {
    read_bytes(path, limit).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}
fn read_bytes(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    use rustix::fs::{Mode, OFlags, open};
    let file = File::from(open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )?);
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("not a regular file"));
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "output exceeds byte limit",
        ));
    }
    Ok(bytes)
}

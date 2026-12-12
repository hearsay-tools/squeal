use squeal_engine::{paths::PathId, revision::*};
use squeal_keys::files::{ObjectFormat, blob_hash};
use std::{
    ffi::OsStr,
    fs, io,
    os::unix::{ffi::OsStrExt, fs::symlink},
    path::{Path, PathBuf},
};

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let path =
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn batch(id: PathId) -> Batch {
    Batch {
        head: HeadState {
            head: None,
            dirty: true,
            unmerged: None,
        },
        created_at: 3000,
        trigger: Trigger::Watch,
        candidates: vec![Candidate::file(id)],
    }
}

#[test]
fn raw_symlink_bytes_in_both_object_formats_and_two_roots() -> io::Result<()> {
    let a = Scratch::new("sha1");
    let b = Scratch::new("sha256");
    let target = OsStr::from_bytes(b"../missing-\xff");
    symlink(target, a.0.join("src"))?;
    fs::write(b.0.join("src"), b"new")?;
    symlink("src", b.0.join("alias"))?;
    let mut left = Disk::new(&a.0, ObjectFormat::Sha1, || 1000)?;
    let mut right = Disk::new(&b.0, ObjectFormat::Sha256, || 2000)?;
    assert_eq!(
        left.hash(b"src")?,
        Some(blob_hash(target.as_bytes(), ObjectFormat::Sha1))
    );
    assert_eq!(
        right.hash(b"src")?,
        Some(blob_hash(b"new", ObjectFormat::Sha256))
    );
    let mut ledger = Ledger::default();
    let id = ledger.intern(b"alias")?;
    let link = ledger.stage(&mut right, batch(id))?;
    ledger.accept(link)?;
    assert_eq!(
        ledger.hash(id),
        Content::Present(&blob_hash(b"src", ObjectFormat::Sha256))
    );
    assert_eq!(left.stat(b"src")?.unwrap().size, target.len() as u64);
    fs::remove_file(a.0.join("src"))?;
    assert_eq!(left.hash(b"src")?, None);
    assert_eq!(right.stat(b"src")?.unwrap().size, 3);
    assert!(left.stat(b"../src").is_err());
    assert!(Disk::new(Path::new("."), ObjectFormat::Sha1, || 0).is_err());
    Ok(())
}

#[test]
fn nested_links_must_stay_inside_even_when_missing() -> io::Result<()> {
    let scratch = Scratch::new("links");
    let root = scratch.0.join("root");
    fs::create_dir_all(root.join("lib"))?;
    fs::write(root.join("file"), b"yes")?;
    symlink("..", root.join("lib/up"))?;
    symlink(root.join("lib"), root.join("alias"))?;
    symlink("../..", root.join("lib/out"))?;
    symlink("loop", root.join("loop"))?;
    let mut disk = Disk::new(&root, ObjectFormat::Sha1, || 1000)?;
    assert_eq!(
        disk.hash(b"alias/up/file")?,
        Some(blob_hash(b"yes", ObjectFormat::Sha1))
    );
    assert!(disk.stat(b"lib/out/file").is_err());
    fs::write(scratch.0.join("file"), b"no")?;
    assert!(disk.hash(b"lib/out/file").is_err());
    assert!(disk.stat(b"loop/file").is_err());
    assert!(disk.stat(b"lib")?.is_none());
    assert!(disk.stat(b"file/child")?.is_none());
    Ok(())
}

#[test]
fn real_atomic_rename_during_read_retries_then_restart_and_delete() -> io::Result<()> {
    let root = Scratch::new("rename");
    let path = root.0.join("file");
    fs::write(&path, b"old")?;
    fs::write(root.0.join("swap"), b"new")?;
    let mut reads = 0;
    let mut disk = Disk::new(&root.0, ObjectFormat::Sha1, || {
        reads += 1;
        if reads == 1 {
            fs::rename(root.0.join("swap"), &path).unwrap();
        }
        3000
    })?;
    let mut ledger = Ledger::default();
    let id = ledger.intern(b"file")?;
    let stage = ledger.stage(&mut disk, batch(id))?;
    ledger.accept(stage)?;
    assert_eq!(reads, 2);
    assert_eq!(
        ledger.hash(id),
        Content::Present(&blob_hash(b"new", ObjectFormat::Sha1))
    );
    let mut restarted = Ledger::restore(
        ledger.number(),
        [(b"file", ledger.record(id).unwrap().clone())],
    )?;
    let mut disk = Disk::new(&root.0, ObjectFormat::Sha1, || 4000)?;
    let id = restarted.intern(b"file")?;
    let noop = restarted.stage(&mut disk, batch(id))?;
    assert!(noop.changes().is_empty());
    restarted.accept(noop)?;
    fs::remove_file(&path)?;
    let deletion = restarted.stage(&mut disk, batch(id))?;
    assert_eq!(deletion.number(), Some(2));
    restarted.accept(deletion)?;
    assert_eq!(restarted.hash(id), Content::Absent);
    Ok(())
}

#[test]
fn non_files_are_absent_but_io_errors_abort_the_whole_batch() -> io::Result<()> {
    let root = Scratch::new("limits");
    let mut disk = Disk::new(&root.0, ObjectFormat::Sha1, || 3000)?;
    #[cfg(target_os = "linux")]
    {
        let fifo = root.0.join("fifo");
        rustix::fs::mkfifoat(rustix::fs::CWD, &fifo, rustix::fs::Mode::RUSR)?;
        assert!(disk.stat(b"fifo")?.is_none());
        assert!(disk.hash(b"fifo")?.is_none());
    }
    symlink("..", root.0.join("escape"))?;
    let mut ledger = Ledger::default();
    let id = ledger.intern(b"escape/file")?;
    let mut input = batch(id);
    let first = ledger.intern(b"a")?;
    fs::write(root.0.join("a"), b"a")?;
    input.candidates.push(Candidate::file(first));
    let err = ledger.stage(&mut disk, input).unwrap_err();
    assert!(err.to_string().contains("escape/file"));
    assert_eq!(ledger.hash(first), Content::Unknown);
    Ok(())
}

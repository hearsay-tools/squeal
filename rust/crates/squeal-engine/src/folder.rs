//! What became of a folder that this process holds open.
use std::os::fd::AsFd;

/// Whether somebody deleted it (032-713). A renamed folder is still there, and
/// a folder that was made at its path again is another one.
pub fn deleted(dir: impl AsFd) -> bool {
    #[cfg(not(target_os = "macos"))]
    return rustix::fs::fstat(dir).is_ok_and(|own| own.st_nlink == 0);
    // macOS keeps the link count of a deleted folder. It still knows the last
    // path, and a new one after a rename: the folder is there or it is gone.
    #[cfg(target_os = "macos")]
    {
        use rustix::{fs, io::Errno};
        let Ok(own) = fs::fstat(&dir) else {
            return false;
        };
        let there = fs::getpath(&dir).and_then(|path| fs::lstat(path.as_c_str()));
        match there {
            Ok(now) => (now.st_dev, now.st_ino) != (own.st_dev, own.st_ino),
            Err(e) => matches!(e, Errno::NOENT | Errno::NOTDIR),
        }
    }
}

#[cfg(test)]
#[test]
fn a_folder_is_deleted_and_not_only_renamed() {
    use std::fs::{File, create_dir, create_dir_all, remove_dir_all, rename};
    let top = std::env::temp_dir().join(format!("squeal-folder-{}", std::process::id()));
    let (path, moved) = (top.join("one/temp"), top.join("moved"));
    create_dir_all(&path).unwrap();
    let dir = File::open(&path).unwrap();
    assert!(!deleted(&dir));
    rename(&path, &moved).unwrap();
    assert!(!deleted(&dir), "renamed");
    create_dir(&path).unwrap();
    assert!(!deleted(&dir), "renamed, with another one in its place");
    let second = File::open(&path).unwrap();
    remove_dir_all(top.join("one")).unwrap();
    assert!(deleted(&second), "deleted with the folder above it");
    assert!(!deleted(&dir));
    create_dir_all(&path).unwrap();
    assert!(deleted(&second), "made again");
    remove_dir_all(&top).unwrap();
    assert!(deleted(&dir));
}

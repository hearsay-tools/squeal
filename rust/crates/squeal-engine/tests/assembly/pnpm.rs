//! An installation as pnpm makes it, for tests with a real Vitest.
use std::{collections::HashSet, fs, os::unix::fs::symlink, path::Path};

/// Vitest and what it needs, as pnpm links them. A package outside the
/// worktree is one that nothing compares, so a link to the one of this
/// repository would share nothing. The bytes are hard links.
pub fn install(repo: &Path) {
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules");
    let new = repo.join("node_modules");
    fs::create_dir_all(new.join(".pnpm")).unwrap();
    let vitest = fs::read_link(own.join("vitest")).unwrap();
    let mut open = vec![vitest.components().nth(1).unwrap().as_os_str().to_owned()];
    let mut done = HashSet::new();
    while let Some(package) = open.pop() {
        if !done.insert(package.clone()) {
            continue;
        }
        let (from, to) = (
            own.join(".pnpm").join(&package),
            new.join(".pnpm").join(&package),
        );
        let store = own.join(".pnpm").canonicalize().unwrap();
        copy(&from, &to, &mut |link| {
            // Only what the package needs, not its own commands.
            if let Ok(real) = link.canonicalize()
                && let Ok(inside) = real.strip_prefix(&store)
            {
                open.push(inside.components().next().unwrap().as_os_str().to_owned());
            }
        });
    }
    symlink(vitest, new.join("vitest")).unwrap();
    // Without it nothing tells which packages these are.
    let lock = ".pnpm/lock.yaml";
    fs::copy(own.join(lock), new.join(lock)).unwrap();
}
fn copy(from: &Path, to: &Path, linked: &mut impl FnMut(&Path)) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let (kind, to) = (entry.file_type().unwrap(), to.join(entry.file_name()));
        if kind.is_symlink() {
            linked(&entry.path());
            symlink(fs::read_link(entry.path()).unwrap(), to).unwrap();
        } else if kind.is_dir() {
            copy(&entry.path(), &to, linked);
        } else if fs::hard_link(entry.path(), &to).is_err() {
            fs::copy(entry.path(), &to).unwrap();
        }
    }
}

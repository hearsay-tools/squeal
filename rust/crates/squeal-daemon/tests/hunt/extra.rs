//! 032-1220. A test lists folders one by one, and later all of them with one
//! recursive listing: the first run that does so finds each in its key.
use super::{Hunt, machine, steps::Step, world};
use crate::random::Random;
use std::{fs, os::unix::fs::symlink, path::Path};

pub const STEPS: &[Step] = &[
    Step {
        name: "walk",
        weight: 8,
        run: walk,
    },
    Step {
        name: "walk-tree",
        weight: 6,
        run: tree,
    },
];

fn folders(root: &Path, dir: &str, all: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(root.join(dir)) else {
        return;
    };
    all.push(dir.into());
    for entry in entries.map(Result::unwrap) {
        if entry.file_type().unwrap().is_dir() {
            let name = entry.file_name().into_string().unwrap();
            folders(root, &format!("{dir}/{name}"), all);
        }
    }
}

fn walk(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let (root, n) = (h.root(at), h.fresh());
    let mut flat = None;
    for name in world::truth(&root).into_keys() {
        let text = fs::read_to_string(root.join(&name)).unwrap();
        if name.starts_with("walk") && !text.contains("recursive") {
            flat = Some(name);
        }
    }
    let Some(name) = flat else {
        let mut all = vec![];
        folders(&root, "walk", &mut all);
        // Sometimes the key lacks one.
        if r.below(3) == 0 && !all.is_empty() {
            all.remove(r.below(all.len()));
        }
        let body = format!(
            "test('t',()=>{{for(const d of {all:?})try{{fs.readdirSync(d)}}catch{{}}}}); // {n}\n"
        );
        world::put(&root, &format!("walk{n}.test.mjs"), &world::test(&body));
        return format!("walk{n} lists {all:?} one by one");
    };
    let link = r.below(4) == 0;
    if link {
        world::put(&root, &format!("far{n}/x"), "x");
        fs::create_dir_all(root.join("walk/a")).unwrap();
        symlink(format!("../../far{n}"), root.join(format!("walk/a/l{n}"))).unwrap();
        for _ in 0..r.below(400) {
            h.trees[at].turn();
        }
    }
    let body = format!(
        "test('t',()=>even(fs.readdirSync('walk',{{recursive:true}}).length)); // {n}\n"
    );
    world::put(&root, &name, &world::test(&body));
    for _ in 0..r.below(1500) {
        h.trees[at].turn();
    }
    if link {
        fs::remove_dir_all(root.join(format!("far{n}"))).unwrap();
    } else if r.below(3) == 0 {
        return format!("{name} lists all at once, then {}", change(&root, r));
    }
    format!("{name} lists all at once, with a link {link}")
}

fn toggle(path: &Path, folder: bool) -> &'static str {
    if path.exists() {
        if folder {
            fs::remove_dir(path).unwrap();
        } else {
            fs::remove_file(path).unwrap();
        }
        return "goes";
    }
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    if folder {
        fs::create_dir(path).unwrap();
    } else {
        fs::write(path, "x").unwrap();
    }
    "comes"
}

fn change(root: &Path, r: &mut Random) -> String {
    let dir = root.join("walk");
    // Another machine gets no empty folder.
    let kind = r.below(if machine::asked() { 3 } else { 7 });
    let did = match kind {
        0 => toggle(&dir.join(format!("a/f{}", r.below(3))), false),
        1 | 2 => {
            fs::create_dir_all(dir.join("a")).unwrap();
            if kind == 1 {
                fs::write(dir.join("a/once"), "x").unwrap();
                fs::remove_file(dir.join("a/once")).unwrap();
            } else {
                fs::rename(dir.join("a"), root.join("away")).unwrap();
                fs::rename(root.join("away"), dir.join("a")).unwrap();
            }
            "is as before"
        }
        3 => toggle(&dir.join(format!("b/f{}", r.below(2))), false),
        4 => toggle(&dir.join("b/empty"), true),
        5 => toggle(&dir.join(format!("a/c{}", r.below(2))), true),
        _ => toggle(&dir.join("cache/i"), false),
    };
    format!("change {kind} {did}")
}

fn tree(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    change(&h.root(at), r)
}

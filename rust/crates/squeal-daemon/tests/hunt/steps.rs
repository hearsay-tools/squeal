//! What can happen to a worktree. Each step says in words what it did.
//! Add your own in `extra.rs`.
use super::{Hunt, known, life::Life, lists, walks, world};
use crate::{common::git, hunt_engine::journal::Repo, random::Random};
use squeal_ci::{endpoints::blobs_of, transfer};
use squeal_keys::digest::sha256_hex;
use squeal_store::StoreKind;
use std::{fs, path::Path, process::Command};

/// So begins what a step says that found nothing to do.
pub const NOTHING: &str = "nothing";

pub struct Step {
    pub name: &'static str,
    /// How often it comes, against the others.
    pub weight: usize,
    /// The hunt, which of its worktrees, and the choices of this seed.
    pub run: fn(&mut Hunt, usize, &mut Random) -> String,
}

const fn step(
    name: &'static str,
    weight: usize,
    run: fn(&mut Hunt, usize, &mut Random) -> String,
) -> Step {
    Step { name, weight, run }
}

pub const STEPS: &[Step] = &[
    step("edit", 6, edit),
    step("build", 3, build),
    step("folder", 4, folder),
    step(known::SHADOW, 3, shadow),
    step("walk", 4, walks::walk),
    step("walk-tree", 3, walks::tree),
    step("commit", 3, commit),
    step("checkout", 2, checkout),
    step("new-file", 2, new_file),
    step("new-source", 4, new_source),
    step("deleted-file", 2, deleted_file),
    step("config", 1, config),
    step("lockfile", 1, lockfile),
    step("withdrawal", 2, withdrawal),
    step("import", 1, import),
    step("restart", 2, restart),
    step("foreign-writer", 2, foreign_writer),
];

fn value(r: &mut Random) -> usize {
    r.of(&[2, 4, 6, 8, 3, 5])
}

fn edit(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let (module, value, note) = (r.below(world::MODULES), value(r), h.fresh());
    let text = format!("export default {value}; // {note}\n");
    world::put(&h.root(at), &format!("src/m{module}.mjs"), &text);
    format!("m{module}={value}")
}

/// An ignored output, with the bytes it had or with others.
fn build(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let to = h.root(at).join(".build/out.txt");
    let old = fs::read_to_string(&to).unwrap();
    let was = old.clone();
    let text = if r.below(2) == 0 {
        old
    } else {
        value(r).to_string()
    };
    fs::write(to, &text).unwrap();
    format!("out={text} was {was}")
}

fn toggle(root: &Path, path: &str, text: &str) -> &'static str {
    if root.join(path).exists() {
        fs::remove_file(root.join(path)).unwrap();
        "removes"
    } else {
        world::put(root, path, text);
        "adds"
    }
}

/// A name in an ignored folder that a test lists.
fn folder(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let name = r.of(&["e0", "e1", "e2"]);
    let path = format!("{}/{name}", world::LISTED);
    format!("{} {name}", toggle(&h.root(at), &path, "2"))
}

/// The same folder, a name that an import takes before the one it has now.
fn shadow(h: &mut Hunt, at: usize, _: &mut Random) -> String {
    let did = known::toggle(&h.root(at));
    h.known.shadowed.insert(at);
    h.known.restarted.remove(&at);
    format!("{did} vx.mjs beside vx.js")
}

fn commit(h: &mut Hunt, at: usize, _: &mut Random) -> String {
    let root = h.root(at);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "--allow-empty", "-m", "step"]);
    let head = said(&root, &["rev-parse", "HEAD"]);
    h.heads.push(String::from_utf8(head).unwrap().trim().into());
    "all of it".into()
}

fn checkout(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    commit(h, at, r);
    let to = h.heads[r.below(h.heads.len())].clone();
    git(&h.root(at), &["checkout", "-qf", &to]);
    to
}

fn new_file(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let (name, module) = (format!("n{}.test.mjs", h.fresh()), r.below(world::MODULES));
    world::put(&h.root(at), &name, &world::imports(module));
    format!("{name} of m{module}")
}

/// No test: one that an import takes before its present one, or that nothing
/// reads. All keys go, and the listing gives back the ones that are the same.
fn new_source(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let near = format!("export default {};\n", value(r));
    let (path, text) = r.of(&[
        ("src/near.mjs", near.as_str()),
        ("src/far.mjs", near.as_str()),
        ("src/unread.mjs", "1;\n"),
        ("deep/er/unread.mjs", "1;\n"),
    ]);
    format!("{} {path}", toggle(&h.root(at), path, text))
}

fn deleted_file(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let root = h.root(at);
    let names: Vec<_> = world::truth(&root).into_keys().collect();
    // The special ones stay, or the steps for them do nothing.
    let plain = |n: &&String| n[1..2].parse::<u8>().is_ok();
    let names: Vec<_> = names.iter().filter(plain).collect();
    if names.len() < world::MODULES / 2 {
        return format!("{NOTHING}: few are left");
    }
    let name = names[r.below(names.len())];
    fs::remove_file(root.join(name)).unwrap();
    name.clone()
}

pub fn config(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let value = value(r);
    let text = format!("{}// {}\n", world::config(value), h.fresh());
    world::put(&h.root(at), "vitest.config.mjs", &text);
    format!("define {value}")
}

fn lockfile(h: &mut Hunt, at: usize, _: &mut Random) -> String {
    let text = format!(r#"{{"lockfileVersion":3,"name":"n{}"}}"#, h.fresh());
    world::put(&h.root(at), "package-lock.json", &text);
    text
}

/// A run here reads a file for the first time. What it read counts for all
/// worktrees, so the others lose the key of that test.
fn withdrawal(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let (root, n, value) = (h.root(at), h.fresh(), value(r));
    world::put(&root, &format!(".build/d{n}.txt"), &value.to_string());
    world::put(&root, "src/pick.txt", &n.to_string());
    format!("reads d{n}={value}")
}

fn restart(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let (killed, name) = (r.below(2) == 0, format!("life{}", h.fresh()));
    let rested = lists::asked() && !killed && lists::rest(&mut h.trees[at]);
    // What nobody saw: the next engine has only the files to tell (032-1413).
    let (root, n, mut did) = (h.root(at), h.fresh(), "nothing");
    let away = r.of(&["", "", "src/near.mjs", "src/far.mjs", "src/far.mjs"]);
    let text = format!("export default {}; // {n}\n", value(r));
    h.trees[at].restart(&h.repo, &name, killed, || {
        if !away.is_empty() {
            did = toggle(&root, away, &text);
        }
    });
    h.known.restarted.insert(at);
    if !away.is_empty() {
        h.count("changes while no engine ran");
    }
    format!("killed {killed}, rested {rested}, meanwhile {did} {away}")
}

/// Another process takes a key away and gives it back. The readers of this
/// one have to see both.
fn foreign_writer(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    h.trees[at].save();
    let id = h.trees[at].id.clone();
    let db = h.repo.fault_db();
    let files = world::truth(&h.root(at)).len();
    h.trees[at].settle(files); // Or there can be no key to take.
    let rows: Vec<(String, String)> = {
        let sql = "SELECT path,key FROM test_file_keys WHERE worktree_id=? AND key IS NOT NULL";
        let mut q = db.prepare(sql).unwrap();
        let rows = q.query_map([&id], |r| Ok((r.get(0)?, r.get(1)?)));
        rows.unwrap().map(Result::unwrap).collect()
    };
    if rows.is_empty() {
        return format!("{NOTHING}: no file has a key");
    }
    let (path, key) = &rows[r.below(rows.len())];
    let set = |key: Option<&str>| {
        let sql = "UPDATE main.test_file_keys SET key=? WHERE worktree_id=? AND path=?";
        assert_eq!(db.execute(sql, (key, &id, path)).unwrap(), 1);
    };
    h.news("before another process writes");
    set(None);
    h.news("after another process took a key");
    set(Some(key));
    h.news("after another process gave it back");
    format!("the key of {path}")
}

fn said(root: &Path, args: &[&str]) -> Vec<u8> {
    let out = Command::new("/usr/bin/git")
        .args(args)
        .current_dir(root)
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    out.stdout
}

/// An edit and its commit, whose results another clone has: what CI publishes.
/// They come in as `squeal import` brings them, from another connection.
fn import(h: &mut Hunt, at: usize, r: &mut Random) -> String {
    let what = edit(h, at, r);
    commit(h, at, r);
    let (root, n) = (h.root(at), h.fresh());
    let donor = Repo::init(world::create);
    git(
        &donor.root,
        &["fetch", "-q", root.to_str().unwrap(), "HEAD"],
    );
    git(&donor.root, &["checkout", "-qf", "FETCH_HEAD"]);
    fs::remove_dir_all(donor.root.join(".build")).unwrap();
    let copy = Command::new("cp")
        .arg("-a")
        .args([root.join(".build"), donor.root.join(".build")])
        .status();
    assert!(copy.unwrap().success());
    let mut life = Life::new(&donor, &donor.root, &format!("donor{n}"), None);
    let whole = life.settle(world::truth(&donor.root).len());
    let id = life.id.clone();
    life.end();
    let now = super::life::epoch();
    let header = transfer::export_header(&donor.root, now).unwrap();
    let store = donor.scratch.database(StoreKind::Main).unwrap();
    let bundle = transfer::export_at(&store, &id, &header).unwrap().bundle;
    donor.close().unwrap();

    let hash = sha256_hex(&[squeal_json::to_string(&bundle).as_bytes()]);
    let blobs = said(&root, &["ls-tree", "-r", "-z", "--full-tree", "HEAD"]);
    let blobs = blobs_of(&blobs).unwrap();
    let here = transfer::Rekeying::new(&h.trees[at].id, &root, Some(&blobs));
    let options = transfer::ImportOptions {
        import_id: &hash[..16],
        file_hash: &hash,
        now,
        dry_run: false,
    };
    let store = h.repo.scratch.database(StoreKind::Main).unwrap();
    let counts = transfer::import_at(&store, &bundle, options, &here).unwrap();
    format!("{what}, all run there {whole}, {counts:?}")
}

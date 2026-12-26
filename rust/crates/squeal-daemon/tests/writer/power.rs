//! What a loss of power can leave of three new stores (032-703). The creation
//! runs once and its file calls are written down. Then each round cuts them off
//! at some moment and keeps, drops or zeroes every write that no sync covers.
use super::creation::{asked, child, has, live, works};
use super::*;
use crate::disk::{self, Act};
use std::collections::BTreeMap;

/// A file from its creation to its deletion.
#[derive(Default)]
struct Life {
    synced: Vec<u8>,
    /// The folder keeps its name.
    named: bool,
    later: Vec<Act>,
    deleted: bool,
}

fn apply(file: &mut Vec<u8>, act: &Act, zero: bool) {
    match act {
        Act::Write(at, bytes) => {
            let end = at + bytes.len();
            file.resize(file.len().max(end), 0);
            if zero {
                file[*at..end].fill(0);
            } else {
                file[*at..end].copy_from_slice(bytes);
            }
        }
        Act::Cut(len) => file.resize(*len, 0),
        Act::Sync | Act::Delete => unreachable!(),
    }
}

/// The folder after the loss, without the shared memory of the logs.
fn left(acts: &[(String, Act)], below: &mut dyn FnMut(usize) -> usize) -> Vec<(String, Vec<u8>)> {
    let mut files: BTreeMap<String, Vec<Life>> = BTreeMap::new();
    for kind in StoreKind::ALL {
        // The client made them empty before it launched the daemon.
        let empty = Life {
            named: true,
            ..Life::default()
        };
        files.insert(kind.file_name().into(), vec![empty]);
    }
    for (name, act) in acts {
        let lives = files.entry(name.clone()).or_default();
        if lives.last().is_none_or(|l| l.deleted) {
            lives.push(Life::default());
        }
        let life = lives.last_mut().unwrap();
        match act {
            Act::Delete => life.deleted = true,
            Act::Sync => {
                for act in life.later.drain(..) {
                    apply(&mut life.synced, &act, false);
                }
                // SQLite syncs the folder with the first sync of a log.
                if !std::mem::replace(&mut life.named, true) && name.contains('-') {
                    for lives in files.values_mut() {
                        lives.retain(|l| !l.deleted);
                        lives.iter_mut().for_each(|l| l.named = true);
                    }
                }
            }
            act => life.later.push(act.clone()),
        }
    }
    let mut out = vec![];
    for (name, lives) in files {
        // The newest one of the name that is there. A deletion can be lost too.
        let there = |l: &&Life| (l.named && !l.deleted) || below(2) == 0;
        let Some(life) = lives.iter().rev().find(there) else {
            continue;
        };
        let mut file = life.synced.clone();
        for act in &life.later {
            match below(3) {
                0 => (),
                n => apply(&mut file, act, n == 1 && matches!(act, Act::Write(..))),
            }
        }
        out.push((name, file));
    }
    out
}

#[test]
fn a_new_store_syncs_its_first_page_and_nothing_else() {
    let Some(scratch) = asked() else {
        let (_tmp, root) = live();
        return child(&root, None).ok();
    };
    let writers = Writers::open(&scratch).unwrap();
    let acts = disk::acts();
    let synced: Vec<_> = (acts.iter().filter(|a| a.1 == Act::Sync).map(|a| &a.0)).collect();
    let expected = ["store", "code", "lint"]
        .map(|s| [format!("{s}.sqlite-journal"), format!("{s}.sqlite")])
        .concat();
    assert_eq!(synced, expected.iter().collect::<Vec<_>>());
    for kind in StoreKind::ALL {
        let of = |a: &&(String, Act)| a.0 == kind.file_name() && a.1 != Act::Sync;
        let page: Vec<_> = acts.iter().filter(of).collect();
        assert!(matches!(&page[..], [(_, Act::Write(0, p))] if p.len() == 4096));
    }
    writers.close().unwrap();
}

#[test]
fn a_loss_of_power_leaves_stores_that_the_next_start_takes() {
    let Some(scratch) = asked() else {
        let (_tmp, root) = live();
        return child(&root, None).ok();
    };
    let writers = Writers::open(&scratch).unwrap();
    let job = insert("A", Priority::Edit, "first");
    committed(writers.writer(StoreKind::Main).submit(job).unwrap());
    writers.close().unwrap();
    let acts = disk::acts();
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut below = |n: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as usize % n
    };
    let (mut unmade, mut cut) = (0, 0);
    for round in 0..500 {
        // Every fifth loss comes after the stores were closed.
        let closed = round % 5 == 0;
        let at = if closed {
            acts.len()
        } else {
            below(acts.len())
        };
        let files = left(&acts[..at], &mut below);
        let (_tmp, root) = live();
        for (name, bytes) in &files {
            let path = root.join(".git/squeal").join(name);
            fs::write(&path, bytes).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
            unmade += usize::from(bytes.len() == 4096);
            cut += usize::from(name.ends_with("-wal") && !bytes.is_empty());
        }
        let sizes: Vec<_> = files.iter().map(|f| (&f.0, f.1.len())).collect();
        assert!(works(&root), "round {round}, cut at {at}: {sizes:?}");
        // What a checkpoint has synced is never made again.
        assert!(!closed || has(&root, StoreKind::Main, "first"), "{round}");
    }
    assert!(unmade > 100 && cut > 100, "{unmade} {cut}");
}

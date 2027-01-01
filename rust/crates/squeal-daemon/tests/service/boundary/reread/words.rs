//! 032-706: every word that the hooks of seeded sessions say, while the lists
//! of inputs are replaced before a hook, between its read and its last look,
//! and between its answer and its vote. It prints them: two builds that run the
//! same seeds are compared by what they print.
use super::quiet::turn::says;
use super::*;
use rusqlite::{Connection, params};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// Small, no dependency: the same steps in each build.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// From another process, as far as the store can tell.
#[derive(Clone)]
struct Lists {
    store: PathBuf,
    own: String,
    peer: String,
}

const KINDS: [&str; 8] = [
    "as they are",
    "as they are",
    "a peer's, other key",
    "a peer's, same key",
    "a peer's, no key",
    "none",
    "its own, over the limit",
    "its own, short",
];

impl Lists {
    fn replace(&self, kind: usize) {
        if kind < 2 {
            return;
        }
        let mut db = Connection::open(&self.store).unwrap();
        db.busy_timeout(Duration::from_secs(5)).unwrap();
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .unwrap();
        let key = "SELECT key FROM test_file_keys WHERE worktree_id=? AND path='x.test.mjs'";
        let key: Option<String> = tx.query_row(key, [&self.own], |r| r.get(0)).unwrap();
        let peer = match kind {
            2 => Some("another".into()),
            3 => key,
            _ => None,
        };
        tx.execute(
            "INSERT OR REPLACE INTO test_file_keys(worktree_id,project,path,key,revision,pending)
             SELECT ?1,project,path,?2,revision,NULL FROM test_file_keys WHERE worktree_id=?3",
            params![self.peer, peer, self.own],
        )
        .unwrap();
        tx.execute("DELETE FROM test_files", []).unwrap();
        let list = match kind {
            6 => format!(
                "[{}\"x.test.mjs\"]",
                "\"src/deep/module.mjs\",".repeat(250_000)
            ),
            7 => r#"["other.mjs","x.test.mjs"]"#.into(),
            _ => r#"["new.mjs","x.test.mjs"]"#.into(),
        };
        if kind != 5 {
            tx.execute(
                "INSERT INTO test_files SELECT project,path,?1,1,'static imports plus declared inputs',1,?2
                 FROM test_file_keys WHERE worktree_id=?3",
                params![
                    list,
                    if kind > 5 { &self.own } else { &self.peer },
                    self.own
                ],
            )
            .unwrap();
        }
        tx.commit().unwrap();
    }
}

fn hook(p: &Pair, kind: u64) -> (&'static str, Hook) {
    let (name, now) = match kind {
        0..=2 => ("tool", Event::PostToolBatch { edited: false }),
        3..=5 => ("tool after an edit", Event::PostToolBatch { edited: true }),
        6 | 7 => ("prompt", Event::Prompt { interactive: true }),
        8..=10 => {
            let (active, guarded) = (false, false);
            ("stop", Event::Stop { active, guarded })
        }
        _ => return ("start", p.start()),
    };
    (name, event(Harness::ClaudeCode, "main", None, now))
}

fn session(seed: u64, code: bool) {
    let p = Pair::with(code);
    // It would write its own list at any time.
    p.retire_peer();
    let id = |root: &std::path::Path| {
        squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap())
    };
    let root = p.f.settings.root.clone();
    let lists = Lists {
        store: p.f.service.scratch.database(StoreKind::Main).unwrap(),
        own: id(&root),
        peer: id(&p.peer),
    };
    let mut r = Seeded(seed);
    let (mut text, mut edits) = (PASS.to_owned(), 0);
    for step in 0..STEPS {
        let change = if step == 0 { 9 } else { r.below(6) };
        match change {
            0 | 1 => {
                let broken = text.starts_with(FAIL);
                text = format!("{}// {step}", if broken { PASS } else { FAIL });
                run(&p.f, &p.id, &text);
            }
            2 => {
                edits += 1;
                let name = if r.below(2) == 0 {
                    "other.mjs"
                } else {
                    "new.mjs"
                };
                p.edit(name, &format!("export default {edits};"));
            }
            _ => (),
        }
        p.settled(&root, &p.id);
        let [before, during, after] = [r.below(8), r.below(8), r.below(8)].map(|k| k as usize);
        // Before the open of a start: that saves what the start confirms.
        lists.replace(before);
        let (name, hook) = hook(&p, if step == 0 { 11 } else { r.below(12) });
        let (reached, l) = (Arc::new(AtomicBool::new(false)), lists.clone());
        let at = reached.clone();
        BEFORE_CONFIRM.set(Some(Box::new(move || {
            l.replace(during);
            at.store(true, Ordering::SeqCst);
        })));
        let mut refused = 0;
        let reply = loop {
            match p.here(&hook) {
                Ok(reply) => break reply,
                Err(_) if refused < 20 => refused += 1,
                Err(e) => panic!("{seed}/{step} {name}: {e:?}"),
            }
        };
        BEFORE_CONFIRM.take();
        let Reply::Answer { answer, report, .. } = reply else {
            panic!("expected an answer")
        };
        lists.replace(after);
        if let Some(report) = report {
            vote(&p.f, &p.id, &hook, report, true);
        }
        let (how, words) = match answer {
            Answer::Context(text) => ("context", text.as_str().unwrap().to_owned()),
            Answer::Block(text) => ("block", text.as_str().unwrap().to_owned()),
            _ => ("silent", String::new()),
        };
        let words = words.replace(root.to_str().unwrap(), "<root>");
        let reached = reached.load(Ordering::SeqCst);
        println!(
            "CASE {seed}/{step} {name} | {} | {} {reached} | {} | refused {refused}",
            KINDS[before], KINDS[during], KINDS[after]
        );
        println!("WORDS {seed}/{step} {name} {how} {words:?}");
    }
    // Nothing that was owed is lost: what is left comes now, and once.
    let batch = || {
        event(
            Harness::ClaudeCode,
            "main",
            None,
            Event::PostToolBatch { edited: false },
        )
    };
    for step in ["rest", "again"] {
        println!("WORDS {seed}/{step} {:?}", says(&p, "s", batch()));
    }
}

const STEPS: u64 = 16;

#[test]
#[ignore = "prints for a comparison of two builds"]
fn the_words_of_seeded_sessions() {
    let seeds = std::env::var("SQUEAL_TEST_SEEDS").map_or(2, |n| n.parse().unwrap());
    for seed in 1..=seeds {
        println!("SESSION {seed}, reads lists: {}", seed % 3 != 0);
        session(seed, seed % 3 != 0);
    }
}

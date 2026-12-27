//! 032-1034. A run that has ended can wait for others, so that one look judges
//! them all. Until then it is a run that goes on: no count has its result, and
//! none says that the file has the one of before.
use super::*;
use crate::socket::{Checkpoint, Explicit};
use squeal_json::Value;
use squeal_store::repos::TestFileRef;
use std::sync::atomic::AtomicBool;

const FILES: usize = 8;

/// Each says that it runs, goes on when `go-<n>` is there, and fails if
/// `bad-<n>` is.
fn test(n: usize) -> String {
    format!(
        "import test from 'node:test';import {{existsSync as is,appendFileSync}} from 'node:fs';
import {{tmpdir}} from 'node:os';import {{setTimeout}} from 'node:timers/promises';
test('works',async()=>{{const dir=tmpdir();appendFileSync(dir+'/began','{n}\\n');
for(const end=Date.now()+20000;!is(dir+'/go-{n}');await setTimeout(5))if(Date.now()>end)throw Error('gate');
if(is(dir+'/bad-{n}'))throw Error('bad');}});"
    )
}
fn name(n: usize) -> String {
    format!("t{n}.test.mjs")
}

/// All have passed once, and all run again at the same keys, two at a time.
/// `first` have ended since, `hold` keeps them from being judged.
struct Held {
    h: Handle,
    hold: Arc<AtomicBool>,
    first: [usize; 2],
    _pool: Owners,
    repo: Repo,
}
impl Held {
    fn began(h: &Handle) -> Vec<usize> {
        let text = fs::read_to_string(h.temp().join("began")).unwrap_or_default();
        text.lines().map(|n| n.parse().unwrap()).collect()
    }
    fn go(h: &Handle, n: usize) {
        fs::write(h.temp().join(format!("go-{n}")), "").unwrap();
    }
    /// The runs of `first`, and what they say of the one that `bad` selects.
    fn new(bad: Option<usize>) -> Self {
        let repo = Repo::live(&test(0), true);
        fs::remove_file(repo.root.join("x.test.mjs")).unwrap();
        (0..FILES).for_each(|n| fs::write(repo.root.join(name(n)), test(n)).unwrap());
        let config = repo.root.join("squeal.config.json");
        let text = fs::read_to_string(&config).unwrap();
        let text = text.replacen('{', r#"{"runner":{"tierSize":2},"#, 1);
        fs::write(config, text).unwrap();
        let mut pool = Owners::new(
            repo.scratch.clone(),
            repo.writer.clone(),
            Capacity::new(2.try_into().unwrap(), 2.try_into().unwrap()),
            temp(&repo),
            Duration::from_secs(30),
        )
        .unwrap();
        let hold = Arc::new(AtomicBool::new(false));
        let waits = Arc::new(AtomicUsize::new(0));
        let (held, seen) = (hold.clone(), waits.clone());
        install(&mut pool, move |cut, j| {
            if matches!(cut, Cut::BeforePoll) {
                let least = Duration::from_secs(60 * u64::from(held.load(Ordering::SeqCst)));
                j.engine_mut().gather_for(least, 1 << 30);
                let (e, c) = (j.engine(), j.engine().control());
                let ended = e.active_tiers().count() - e.charged_tiers().count();
                let ended = if c.judging { 0 } else { ended };
                seen.store(ended, Ordering::SeqCst);
            }
        });
        let h = pool.start(settings(&repo.root)).unwrap();
        (0..FILES).for_each(|n| Self::go(&h, n));
        wait(|| ask(&h, &[])["passed"] == FILES as i64);
        for n in 0..FILES {
            fs::remove_file(h.temp().join(format!("go-{n}"))).unwrap();
        }
        fs::write(h.temp().join("began"), "").unwrap();
        hold.store(true, Ordering::SeqCst);
        let all = (0..FILES).map(|n| TestFileRef::new("app", name(n)));
        h.explicit(Explicit::Force(all.collect()), end()).unwrap();
        wait(|| Self::began(&h).len() == 2);
        let first: [usize; 2] = Self::began(&h).try_into().unwrap();
        if let Some(at) = bad {
            fs::write(h.temp().join(format!("bad-{}", first[at])), "").unwrap();
        }
        let held = Self {
            h,
            hold,
            first,
            _pool: pool,
            repo,
        };
        Self::go(&held.h, first[0]);
        if bad.is_none() {
            // Two that end while nothing else runs wait for nothing.
            wait(|| Self::began(&held.h).len() == 3);
            Self::go(&held.h, first[1]);
            wait(|| waits.load(Ordering::SeqCst) == 2);
        } else {
            wait(|| waits.load(Ordering::SeqCst) == 1);
        }
        held
    }
    /// How often a run of this file is saved.
    fn saved(&self, n: usize) -> i64 {
        let sql = "SELECT count(*) FROM runs WHERE ended_at IS NOT NULL AND test_files LIKE ?";
        let file = format!("%{}%", name(n));
        self.repo
            .read(|tx| tx.query_row(sql, [&file], |r| r.get(0)))
    }
    fn ends(self) {
        self.hold.store(false, Ordering::SeqCst);
        (0..FILES).for_each(|n| Self::go(&self.h, n));
        wait(|| self.h.last().is_ok_and(|o| o.ready && !o.running));
        assert!(!self.h.retire(end()).unwrap().failed);
    }
}

/// The count that a wait takes as its proof. Without names, of all files.
fn ask(h: &Handle, files: &[usize]) -> Value {
    let files = files.iter().map(|&n| name(n)).collect();
    let query = Checkpoint {
        files,
        ..Default::default()
    };
    h.checkpoint(query, end()).unwrap()
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_file_whose_run_is_held_has_no_result_not_even_the_one_of_before() {
    let held = Held::new(None);
    let [a, b] = held.first;
    assert_eq!((held.saved(a), held.saved(b)), (1, 1));
    let v = ask(&held.h, &[a]);
    assert_eq!(v["passed"], 0, "{v:?}");
    assert_eq!((&v["unknown"], &v["pending"]), (&1.into(), &true.into()));
    assert_eq!(v["result"], "unknown", "{v:?}");
    let files = held.h.status(true, end()).unwrap().detail.unwrap().files;
    let row = files.iter().find(|f| f.file.path == name(a)).unwrap();
    assert!(!row.current && row.known.is_some(), "{row:?}");
    // A wait asks for it by its name, and only then has it one: the new one.
    let asked = vec![(row.file.clone(), row.key.clone())];
    let revision = v["revision"].as_i64().unwrap();
    let action = Explicit::Holding {
        revision,
        files: asked,
    };
    held.h.explicit(action, end()).unwrap();
    wait(|| {
        let v = ask(&held.h, &[a]);
        let passed = v["passed"] == 1;
        assert!(!passed || held.saved(a) == 2, "{v:?}");
        passed
    });
    held.ends();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_wait_for_several_or_all_ends_after_the_held_ones_are_judged() {
    let held = Held::new(None);
    let [a, b] = held.first;
    for files in [&[a, b][..], &[]] {
        let v = ask(&held.h, files);
        assert_eq!((&v["passed"], &v["result"]), (&0.into(), &"unknown".into()));
        assert_eq!(v["pending"].as_bool(), Some(true), "{v:?}");
    }
    held.hold.store(false, Ordering::SeqCst);
    wait(|| {
        let v = ask(&held.h, &[a, b]);
        let saved = held.saved(a) + held.saved(b);
        assert!(v["result"] != "pass" || saved == 4, "{saved}: {v:?}");
        v["result"] == "pass"
    });
    (0..FILES).for_each(|n| Held::go(&held.h, n));
    wait(|| {
        let v = ask(&held.h, &[]);
        let saved: i64 = (0..FILES).map(|n| held.saved(n)).sum();
        let all = 2 * FILES as i64;
        assert!(v["result"] != "pass" || saved == all, "{saved}: {v:?}");
        v["result"] == "pass"
    });
    held.ends();
}

/// One is held, and the next one fails. It ends the hold, and up to its save
/// it is one of those without a result.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_beside_a_held_run_is_unknown_until_it_is_told_and_never_passed() {
    let held = Held::new(Some(1));
    let [a, b] = held.first;
    Held::go(&held.h, b);
    wait(|| {
        let v = ask(&held.h, &[b]);
        let count = |k: &str| v[k].as_i64().unwrap();
        assert_eq!(count("passed"), 0, "{v:?}");
        // While results are judged the answer is of all files, all unknown.
        assert_eq!(count("failed") + count("unknown"), count("total"), "{v:?}");
        assert!(v["result"] != "pass", "{v:?}");
        let all = ask(&held.h, &[]);
        let count = |k: &str| all[k].as_i64().unwrap();
        let sum = count("passed") + count("failed") + count("unknown");
        assert_eq!(sum, FILES as i64, "{all:?}");
        // Of all, only the held one can have passed by now.
        assert!(count("passed") <= 1, "{all:?}");
        v["failed"] == 1
    });
    // Nothing more had to end for that, and the held one is judged with it.
    wait(|| ask(&held.h, &[a])["passed"] == 1);
    fs::remove_file(held.h.temp().join(format!("bad-{b}"))).unwrap();
    held.ends();
}

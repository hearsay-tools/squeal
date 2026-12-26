//! Files and folders come and go while tests list them, in an order that the
//! seed names. After each round, what a stored result saw must be what a direct
//! look sees now. The engine may refuse as much as it likes, but not everything.
//!
//! Only first runs are asked for: each round has a test of a new name. Three
//! things no key holds, with or without listings, and no round makes them: an
//! empty folder that a test asks for by name, a file that was away only while
//! its whole folder was, and a name that comes and goes again when the key held
//! it before the run, if the watcher tells of it after the run was judged.
use super::*;

/// Also run by itself, as the judge: it prints what each test would see.
const LOOK: &str = r#"import fs from 'node:fs';import {createHash} from 'node:crypto';
export const look=({dir,recursive,ask})=>{let v;
try{v=fs.readdirSync(dir,{recursive}).sort().join()}catch(e){v=e.code}
v+='|'+ask.map(f=>fs.existsSync(f)).join();return createHash('sha1').update(v).digest('hex').slice(0,16)};
if(process.argv[2]==='judge')for(const f of fs.readdirSync('.'))if(f.endsWith('.test.mjs'))
console.log(f,look(JSON.parse(/^\/\/(.*)$/m.exec(fs.readFileSync(f,'utf8'))[1])));"#;
const DIRS: [&str; 6] = ["f0", "f1", "f1/sub", "f2", "f3/deep/er", "f3"];
/// Moved away and back whole, so they are listed and nothing in them is asked for.
const MOVED: [&str; 3] = ["m0", "m1/sub", "m1"];
/// So many of the last tests stay, and are judged again after each round.
const TESTS: u64 = 6;

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
    fn pause(&mut self, ms: usize) {
        std::thread::sleep(Duration::from_micros(self.below(ms * 1000) as u64));
    }
    fn name(&mut self) -> String {
        let end = ["", "", "", ".out"][self.below(4)];
        format!("{}/n{}{end}", DIRS[self.below(DIRS.len())], self.below(3))
    }
    fn dir(&mut self) -> &'static str {
        let all = DIRS.len() + MOVED.len();
        let n = self.below(all);
        DIRS.iter().chain(&MOVED).nth(n).unwrap()
    }
}

/// One change, or one that is taken back a moment later.
/// Every second one is where the test of this round looks.
fn change(rng: &mut Rng, repo: &Path, dir: &str, asked: &[String; 2]) {
    let name = repo.join(match rng.below(6) {
        0 | 1 => format!("{dir}/n{}", rng.below(3)),
        2 => asked[rng.below(2)].clone(),
        _ => rng.name(),
    });
    let there = name.exists();
    let flip = |there: bool| {
        if there {
            let _ = fs::remove_file(&name);
        } else {
            fs::write(&name, "").unwrap();
        }
    };
    match rng.below(8) {
        0..=2 => flip(there),
        3..=5 => {
            flip(there);
            rng.pause(40);
            flip(!there);
        }
        6 => {
            let dir = repo.join(["m0", "m1"][rng.below(2)]);
            let aside = repo.join("../aside");
            fs::rename(&dir, &aside).unwrap();
            fs::create_dir_all(dir.join("sub/deep")).unwrap();
            rng.pause(40);
            fs::remove_dir_all(&dir).unwrap();
            fs::rename(&aside, &dir).unwrap();
        }
        _ if !there => {
            let made = name.with_file_name(format!("d{}", rng.below(2)));
            if fs::create_dir(&made).is_err() {
                fs::remove_dir(&made).unwrap();
            }
        }
        _ => {
            let away = repo.join("../away");
            fs::rename(&name, &away).unwrap();
            rng.pause(40);
            fs::rename(&away, &name).unwrap();
        }
    }
}

/// An ignored file or an empty folder refuses each run that lists it, so they
/// do not stay for long.
fn tidy(repo: &Path) {
    for dir in DIRS.iter().chain(&MOVED) {
        for n in 0..3 {
            let _ = fs::remove_file(repo.join(format!("{dir}/n{n}.out")));
            let _ = fs::remove_dir(repo.join(format!("{dir}/d{n}")));
        }
    }
}

fn number(name: &str, default: u64) -> u64 {
    std::env::var(name).map_or(default, |n| n.parse().unwrap())
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_a_stored_result_saw_is_what_a_direct_look_sees() {
    let (rounds, seed) = (number("SQUEAL_ROUNDS", 25), number("SQUEAL_SEED", 1));
    let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let t = Scratch::new("rounds");
    project(&t);
    let repo = t.0.join("repo");
    for dir in DIRS.iter().chain(&MOVED) {
        fs::create_dir_all(repo.join(dir)).unwrap();
        t.write(&format!("{dir}/kept"), "");
    }
    t.write("look.mjs", LOOK);
    fs::remove_file(repo.join(TEST)).unwrap();
    commit(&repo);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    // First runs that were stored, and those that were not.
    let (mut kept, mut again, mut judged) = (0, 0, 0);
    // The time that a file waits after refused runs, which nobody waits for here.
    let mut skipped = 0;
    for round in 1..=rounds {
        let test = format!("r{round}.test.mjs");
        if round > TESTS {
            fs::remove_file(repo.join(format!("r{}.test.mjs", round - TESTS))).unwrap();
        }
        if rng.below(3) > 0 {
            tidy(&repo);
        }
        let (dir, asked) = (rng.dir(), [rng.name(), rng.name()]);
        let spec = format!(
            r#"{{"dir":"{dir}","recursive":{},"ask":{asked:?},"round":{round}}}"#,
            rng.below(2) == 0,
        );
        let text = format!(
            "//{spec}
import {{it}} from 'vitest';import fs from 'node:fs';import {{look}} from './look.mjs';
const wait=(ms)=>new Promise(r=>setTimeout(r,ms));
it('t',async()=>{{fs.writeFileSync('../at','');await wait({});const v=look({spec});await wait({});throw Error('saw '+v)}});",
            rng.below(50),
            rng.below(50),
        );
        let _ = fs::remove_file(t.0.join("at"));
        t.write(&test, &text);
        e.reconcile();
        let first = std::cell::Cell::new(None);
        let note = |batch: Option<ResultBatch>| {
            for f in batch.iter().flat_map(|b| &b.files) {
                if f.file.path == test && first.get().is_none() {
                    first.set(Some(f.decision));
                }
            }
        };
        until(|| {
            note(pump(&mut e, now() + skipped));
            t.0.join("at").exists()
        });
        // Told of nothing, the engine judges the run by what the disk says.
        let silent = rng.below(2) == 0;
        for _ in 0..rng.below(4) {
            rng.pause(20);
            change(&mut rng, &repo, dir, &asked);
            if !silent && rng.below(3) == 0 {
                e.reconcile();
                note(pump(&mut e, now() + skipped));
            }
        }
        until(|| {
            note(pump(&mut e, now() + skipped));
            !silent || first.get().is_some()
        });
        let (start, mut quiet) = (Instant::now(), 0);
        // Nothing moves any more. A file that rests has no result, and says so.
        e.reconcile();
        until(|| {
            note(pump(&mut e, now() + skipped));
            let s = e.status();
            let waits = |f: &FileStatus| f.phase == Some(Phase::Queued);
            let open = s.running || !s.ready || s.files.iter().any(waits);
            let idle = !s.running && s.ready && open;
            quiet = if idle { quiet + 1 } else { 0 };
            if quiet > 50 {
                skipped += 1_000;
            }
            let ended = !open && e.confirm_inputs(1000).unwrap();
            assert!(
                ended || start.elapsed() < Duration::from_secs(11),
                "round {round}, seed {seed}: open {open}, {s:?}"
            );
            ended
        });
        match first.get().expect("the test ran") {
            Decision::Accepted => kept += 1,
            _ => again += 1,
        }
        let node = std::env::var_os("SQUEAL_NODE").unwrap();
        let judge = Command::new(node)
            .args(["look.mjs", "judge"])
            .current_dir(&repo)
            .output()
            .unwrap();
        assert!(judge.status.success(), "{judge:?}");
        let judge = String::from_utf8(judge.stdout).unwrap();
        for line in judge.lines() {
            let (test, sees) = line.split_once(' ').unwrap();
            let files = e.status().files;
            let file = files.iter().find(|f| f.file.path == test).unwrap();
            if !file.current {
                continue;
            }
            let saw = format!("{:?}", file.known.as_ref().unwrap().states);
            assert!(
                saw.contains(&format!("saw {sees}")),
                "round {round}, seed {seed}: {test} sees {sees}, stored {saw}\n{}",
                fs::read_to_string(repo.join(test)).unwrap(),
            );
            judged += 1;
        }
    }
    eprintln!(
        "{rounds} rounds, seed {seed}: {kept} first runs stored, {again} not, {judged} results judged"
    );
    let some = rounds as usize / 10;
    assert!(kept >= some && again >= some && judged >= rounds as usize);
    e.shutdown().unwrap();
}

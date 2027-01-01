//! 032-981. An edit while Jest looks again at a new failure. A cut takes Jest's
//! warm worker along, so a run that is about to end ends by itself, and what it
//! says counts for nothing that is on the disk now.
use super::lanes::{FAIL, PASS, Watched};
use super::*;
use squeal_engine::outcomes::State;
use std::path::Path;

/// One Jest file that takes `n.js` before or after it waits for `../gate`.
struct Bed {
    t: Scratch,
    w: Watched,
}
impl Bed {
    fn new(kit: &Path, late: bool) -> Self {
        let t = Scratch::new("jest-looks");
        cancel::link(&t, "jest", kit.into());
        fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
        t.write("package.json", r#"{"name":"kit","private":true}"#);
        t.write("squeal.config.json", r#"{"jest":[{"name":"kit","config":"jest.config.js"}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
        t.write(
            "jest.config.js",
            "module.exports={testEnvironment:'node',testMatch:['<rootDir>/a.test.js']};",
        );
        t.write("n.js", "module.exports=1;");
        let (first, last) = match late {
            true => ("", "const n=require('./n.js');"),
            false => ("const n=require('./n.js');", ""),
        };
        t.write(
            "a.test.js",
            &format!(
                "const fs=require('fs');
test('works',async()=>{{{first}
fs.appendFileSync(__dirname+'/../ran',process.pid+'\\n');
for(let i=0;i<6000&&fs.existsSync(__dirname+'/../gate');++i)await new Promise(r=>setTimeout(r,5));
{last}if(n!==1)throw Error('n is '+n);}},60000);"
            ),
        );
        let w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
        let mut bed = Self { t, w };
        bed.w.settled();
        assert_eq!(bed.w.said("a.test.js"), [PASS]);
        bed
    }
    /// The worker of each run.
    fn ran(&self) -> Vec<String> {
        lanes::ran(&self.t)
    }
    fn hold(&self) {
        self.t.write("../gate", "");
    }
    fn release(&self) {
        fs::remove_file(self.t.0.join("gate")).unwrap();
    }
    fn n(&self, n: u8) {
        self.t.write("n.js", &format!("module.exports={n};"));
    }
    /// `n.js` is 2, that is told, and the second look runs up to the gate.
    fn looking(&mut self, takes: u64) {
        if takes > 0 {
            self.hold();
        }
        self.n(2);
        self.w.until("the edit runs", |w| w.e.control().executing);
        if takes > 0 {
            self.pause(takes);
            self.release();
        }
        let told = self.w.batches.len() + 1;
        self.w.until("a failure", |w| w.batches.len() == told);
        self.w.settled();
        assert_eq!(self.w.said("a.test.js").last(), Some(&FAIL));
        let failed = &self.w.batches.last().unwrap().files[0];
        let look = (failed.file.clone(), failed.key.clone());
        self.hold();
        let ran = self.ran().len();
        self.w.e.owe_second_looks(vec![look]);
        let t = &self.t;
        self.w.until("a second look", |_| lanes::ran(t).len() > ran);
    }
    fn pause(&mut self, ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        self.w.until("a pause", |_| Instant::now() > end);
    }
    fn why(&self) -> String {
        let file = &self.w.batches.last().unwrap().files[0];
        format!("{:?}", file.failures)
    }
}
pub(super) fn kit() -> (Scratch, PathBuf) {
    let home = Scratch::new("jest-looks-kit");
    let install =
        "import {installJest} from './test/helpers/jest-env.ts'; console.log(installJest(30));";
    let kit = PathBuf::from(cancel::fixture(&home, install)).join("node_modules/jest");
    (home, kit)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_during_a_second_look_keeps_the_worker_and_gets_its_own_result() {
    let (_home, kit) = kit();
    for late in [false, true] {
        // A repair, a second break, and a repair that is taken back.
        for edits in [&[1][..], &[3], &[1, 2]] {
            println!("late {late}, {edits:?}");
            let mut bed = Bed::new(&kit, late);
            bed.looking(0);
            for &n in edits {
                bed.n(n);
                bed.pause(200);
            }
            bed.release();
            bed.w.settled();
            let said = bed.w.said("a.test.js");
            // The look of the time before says nothing.
            assert_eq!(said[..2], [PASS, FAIL]);
            assert_ne!(said[2].0, Decision::Accepted, "{said:?}");
            let last = edits[edits.len() - 1];
            let file = bed.w.e.status().files.remove(0);
            let fails = |s: &State| s.outcome == Outcome::Fail;
            assert_eq!(file.known.unwrap().states.iter().any(fails), last != 1);
            // Taken back, the failure from before is what stands.
            if last != 2 {
                assert_eq!(said[3..], [if last == 1 { PASS } else { FAIL }]);
            }
            if last == 3 {
                assert!(bed.why().contains("n is 3"), "{}", bed.why());
            }
            let ran = bed.ran();
            assert!(ran.len() > 2 && ran.iter().all(|w| *w == ran[0]), "{ran:?}");
            bed.w.e.shutdown().unwrap();
        }
    }
}

/// The edit does not wait for a long run, nor for one that hangs.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_second_look_that_goes_on_is_cut_by_an_edit() {
    let (_home, kit) = kit();
    for takes in [3_000, 0] {
        let mut bed = Bed::new(&kit, false);
        bed.looking(takes);
        bed.n(1);
        let edited = Instant::now();
        bed.w
            .until("a cut", |w| w.batches.last().unwrap().end == End::Cancelled);
        let after = edited.elapsed();
        // One that hangs gets a second to end. A slow Mac needed 0.89 for the other.
        assert_eq!(takes == 0, after > Duration::from_secs(1), "{after:?}");
        bed.release();
        bed.w.settled();
        assert_eq!(bed.w.said("a.test.js").last(), Some(&PASS));
        bed.w.e.shutdown().unwrap();
    }
}

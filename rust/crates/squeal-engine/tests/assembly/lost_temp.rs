//! 032-713. The temporary folder of the worktree is deleted under a run. A
//! test can fail for that alone, so nothing that it says is a result.
use super::*;

/// It fails only because its temporary folder is gone.
const NEEDS: &str = "const p=process.env.TMPDIR;fs.writeFileSync('../entered','');
while(fs.existsSync(p))await new Promise(r=>setTimeout(r,10));
fs.writeFileSync('../left','');fs.mkdtempSync(p+'/x')";

fn no_result_and_still_owed(t: &Scratch) {
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        assert!(pump(&mut e, 0).is_none(), "{:?}", e.status());
        t.0.join("entered").exists()
    });
    let temp = t.0.join("tmp");
    fs::remove_dir_all(&temp).unwrap();
    until(|| t.0.join("left").exists());
    // A runner's coverage can make the folder again. It is another one.
    fs::create_dir(&temp).unwrap();
    let end = Instant::now() + Duration::from_millis(2500);
    while Instant::now() < end {
        let said = pump(&mut e, 0);
        assert!(said.is_none(), "{said:?}");
        std::thread::sleep(Duration::from_millis(4));
    }
    let file = e.status().files.remove(0);
    assert!(file.known.is_none());
    // A stop has nothing to wait for (032-739).
    assert!(!e.has_unsaved_runs());
    let handed = e.handover();
    let claimed: Vec<_> = handed.claimed.iter().map(|c| (&c.file, &c.key)).collect();
    assert_eq!(claimed, [(&file.file, &file.key)], "{handed:?}");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_node_run_without_its_temp_folder_says_nothing_and_stays_owed() {
    let t = Scratch::new("temp-node");
    t.write("a.test.mjs", &format!("import test from 'node:test';import fs from 'node:fs';test('works',async()=>{{{NEEDS}}});"));
    no_result_and_still_owed(&t);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_vitest_run_without_its_temp_folder_says_nothing_and_stays_owed() {
    let t = Scratch::new("temp-vitest");
    scratch::project(&t, "", &[], &[], NEEDS);
    no_result_and_still_owed(&t);
}

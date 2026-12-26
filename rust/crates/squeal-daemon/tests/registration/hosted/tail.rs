//! 032-777: a run gives its permits back as its files end, not at its end.
use super::*;
use crate::engine::wait;

const FILES: [&str; 3] = ["a", "b", "c"];

/// Three Vitest files, each of which runs until `go-<name>` is there.
fn gated(gate: &Path) -> Repo {
    let gate = format!("{:?}", gate.to_str().unwrap());
    Repo::init(|root| {
        fs::write(root.join("package.json"), r#"{"type":"module"}"#).unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        let vitest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest");
        let link = root.join("node_modules/vitest");
        std::os::unix::fs::symlink(vitest.canonicalize().unwrap(), link).unwrap();
        let policy = r#"{"baseline":{"onStart":"lookup-then-run-missing"},
            "coverage":{"enabled":false},"lint":{"enabled":false}}"#;
        fs::write(root.join("squeal.config.json"), policy).unwrap();
        let config = "export default {test:{include:['*.spec.mjs'],maxWorkers:3}};";
        fs::write(root.join("vitest.config.mjs"), config).unwrap();
        for name in FILES {
            let test = format!(
                "import {{it}} from 'vitest';import {{existsSync,writeFileSync}} from 'node:fs';
const gate={gate};
it('works',{{timeout:60000}},async()=>{{
 writeFileSync(gate+'/on-{name}','');
 while(!existsSync(gate+'/go-{name}'))await new Promise((r)=>setTimeout(r,10));
}});"
            );
            fs::write(root.join(format!("{name}.spec.mjs")), test).unwrap();
        }
    })
}

#[test]
#[ignore = "requires paired Node executables"]
fn the_permits_of_ended_files_are_free_while_the_last_one_runs() {
    let gate = tempfile::tempdir().unwrap();
    let gate = gate.path().canonicalize().unwrap();
    let h = Hosted::new(Store::dev(gated(&gate)), "tail", 8);
    h.user_config(r#"{"capacity":{"hostSlots":3}}"#);
    let root = h.repo.root.clone();
    let a = h.start(&root).unwrap();
    let held = || hp::busy_elsewhere(&h.dir, &[0, 1, 2]).len();
    wait(|| (FILES.iter()).all(|name| gate.join(format!("on-{name}")).exists()));
    assert_eq!(held(), 3);
    for (name, left) in [("a", 2), ("b", 1)] {
        fs::write(gate.join(format!("go-{name}")), "").unwrap();
        wait(|| held() == left);
        assert_eq!(h.runtime.capacity().usage().local, left);
    }
    // The run goes on with the last one, and takes nothing back.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(held(), 1);
    fs::write(gate.join("go-c"), "").unwrap();
    wait(|| {
        let files = a.status(true, end()).unwrap().detail.unwrap().files;
        files.len() == FILES.len() && files.iter().all(|f| f.current)
    });
    wait(|| held() == 0);
    assert!(!retire(&a).failed);
    assert_eq!(h.finish(), Health::Ended);
}

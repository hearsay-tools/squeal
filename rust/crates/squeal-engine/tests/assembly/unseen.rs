//! 032-566. A test reads what is there only for a moment, and nobody else
//! looks at the disk meanwhile. If the key did not name it, the run is refused.
use super::grown::runs_at;
use super::scratch::{paused, start};
use super::*;

/// The test looks between two gates, and passes on what is there then only.
const BETWEEN: &str = "await pause();const got=fs.readFileSync(NAME,'utf8');
fs.writeFileSync('../read','');while(fs.existsSync('../hold'))await new Promise(r=>setTimeout(r,10));
if(got!=='flash')throw Error(got);";

/// `flash` puts it there and `back` takes it away, all without one step of the
/// engine. The run is refused, and the next one says what is true.
fn told(t: &Scratch, e: &mut WorktreeEngine, flash: impl FnOnce(), back: impl FnOnce()) {
    let _ = fs::remove_file(t.0.join("entered"));
    let _ = fs::remove_file(t.0.join("read"));
    t.write("../gate", "");
    t.write("../hold", "");
    paused(t, e);
    flash();
    fs::remove_file(t.0.join("gate")).unwrap();
    until(|| {
        std::thread::sleep(Duration::from_millis(5));
        t.0.join("read").exists()
    });
    back();
    fs::remove_file(t.0.join("hold")).unwrap();
    let seen = runs_at(e, 20);
    let first = &seen[0].files[0];
    assert_ne!(first.decision, Decision::Accepted, "{first:?}");
    let known = e.status().files[0].known.clone().unwrap();
    assert_eq!(known.states[0].outcome, Outcome::Fail);
}

fn reads(t: &Scratch, name: &str, tracked: &[&str]) -> WorktreeEngine {
    start(
        t,
        "",
        tracked,
        &[],
        &BETWEEN.replace("NAME", &format!("'{name}'")),
    )
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_known_to_be_absent_that_came_and_went() {
    let t = Scratch::new("unseen-absent");
    let mut e = reads(&t, "nope.json", &["nope.json"]);
    // Staged, so the ledger asks for it, but not there.
    let name = t.0.join("repo/nope.json");
    fs::remove_file(&name).unwrap();
    let flash = || fs::write(&name, "flash").unwrap();
    told(&t, &mut e, flash, || fs::remove_file(&name).unwrap());
    e.shutdown().unwrap();
}

#[derive(Clone, Copy, Debug)]
enum Swap {
    InPlace,
    File,
    Folder,
    FolderAbove,
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_known_file_that_was_another_for_a_moment() {
    for swap in [Swap::InPlace, Swap::File, Swap::Folder, Swap::FolderAbove] {
        let t = Scratch::new(&format!("unseen-{swap:?}").to_lowercase());
        let mut e = reads(&t, "up/dir/data.txt", &["up/dir/data.txt"]);
        let file = t.0.join("repo/up/dir/data.txt");
        let was = fs::metadata(&file).unwrap().modified().unwrap();
        let moved = match swap {
            Swap::InPlace => None,
            Swap::File => Some(file.clone()),
            Swap::Folder => Some(t.0.join("repo/up/dir")),
            Swap::FolderAbove => Some(t.0.join("repo/up")),
        };
        let aside = t.0.join("aside");
        let flash = || {
            if let Some(moved) = &moved {
                fs::rename(moved, &aside).unwrap();
                fs::create_dir_all(file.parent().unwrap()).unwrap();
            }
            fs::write(&file, "flash").unwrap();
        };
        let back = || match &moved {
            None => {
                fs::write(&file, "old").unwrap();
                let file = fs::File::options().write(true).open(&file).unwrap();
                file.set_modified(was).unwrap();
            }
            Some(moved) => {
                if moved.is_dir() {
                    fs::remove_dir_all(moved).unwrap();
                } else {
                    fs::remove_file(moved).unwrap();
                }
                fs::rename(&aside, moved).unwrap();
            }
        };
        told(&t, &mut e, flash, back);
        e.shutdown().unwrap();
    }
}

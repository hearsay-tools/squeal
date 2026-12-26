//! 032-784. A test that asks for other missing names each time does not fill
//! the store, and what is forgotten takes the old results with it.
use super::scratch::start;
use super::*;

/// Until the file has a result again: how many names this taught, and how many
/// were forgotten meanwhile.
fn runs(e: &mut WorktreeEngine) -> (usize, usize) {
    let (mut taught, mut forgotten, mut last) = (0, 0, String::new());
    until(|| {
        let seen = e.learned().map(|l| (l.to_string(), l.clone()));
        if let Some((text, learned)) = seen.filter(|(text, _)| *text != last) {
            let row = &learned["observed"][0];
            let count = |v: &squeal_json::Value| v.as_array().map_or(0, |v| v.len());
            taught = taught.max(count(&row["paths"]));
            forgotten += count(&row["forgotten"]["paths"]);
            last = text;
        }
        pump(e, 0);
        e.status().ready && e.status().files[0].current
    });
    (taught, forgotten)
}

const NAMES: &str = "const [f,n]=fs.readFileSync('flag','utf8').split(' ');\
for(let i=0;i<Number(n??0);i++)if(fs.existsSync('tmp/'+f+i))throw Error('found');";

fn turn(t: &Scratch, e: &mut WorktreeEngine, flag: &str) {
    t.write("flag", flag);
    e.reconcile();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn names_that_the_last_run_did_not_ask_for_do_not_pile_up() {
    let t = Scratch::new("many-names");
    let mut e = start(&t, "tmp/\n", &["flag"], &["tmp/old"], NAMES);
    runs(&mut e);
    let forgotten = ["v", "w", "x", "y", "z"].map(|flag| {
        turn(&t, &mut e, &format!("{flag} 150"));
        let (taught, forgotten) = runs(&mut e);
        assert!((150..200).contains(&taught), "{flag} {taught}");
        forgotten
    });
    // The third run finds the names of two others, and so does the fifth.
    assert_eq!(forgotten, [0, 0, 300, 0, 300]);
    e.shutdown().unwrap();
}

/// A result for the same text is in the store, and one of these names can come
/// before the test asks for it again.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn no_result_of_before_is_at_a_key_of_after() {
    let t = Scratch::new("many-names-back");
    let mut e = start(&t, "tmp/\n", &["flag"], &["tmp/old"], NAMES);
    runs(&mut e);
    turn(&t, &mut e, "x 300");
    assert_eq!(runs(&mut e).1, 0);
    let key = e.status().files[0].key.clone();
    turn(&t, &mut e, "y 1");
    assert_eq!(runs(&mut e).1, 300);
    turn(&t, &mut e, "x 300");
    assert_eq!(runs(&mut e).1, 0);
    assert_ne!(e.status().files[0].key, key);
    e.shutdown().unwrap();
}

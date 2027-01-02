//! 032-1356. Edits that keep coming, each before the tests of the one before
//! it have all ended.
use super::*;

#[path = "steady/day.rs"]
mod day;
use day::{Day, held};

/// `t05.test.mjs` is the source's own test, the first five import the source
/// themselves, and the others through `via.mjs`.
fn near_and_far(name: &str, takes: fn(usize) -> u64) -> Day {
    let (t, seed) = stopped(&format!("steady-{name}"), 0);
    let config = t.0.join("repo/squeal.config.json");
    let text = fs::read_to_string(&config).unwrap();
    println!("{text}");
    let text = text.replace(r#""tierSize":2"#, r#""tierSize":4"#);
    fs::write(&config, text).unwrap();
    t.write("via.mjs", "export {default} from './t05.mjs';");
    for n in 0..14 {
        let text = held(n, "true");
        let text = if n > 5 {
            text.replace("./t05.mjs", "./via.mjs")
        } else {
            text
        };
        t.write(&test(n), &text);
    }
    Day::of_engine(t, seed, takes, test)
}

/// The source and its own test by turns, as an agent works.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_near_tests_run_again_after_each_edit_of_their_source() {
    let mut day = near_and_far("near", |n| match n {
        0..5 => 300,
        5 => 2_500,
        _ => 6_000,
    });
    let start = day.now;
    for n in 0..12 {
        if n % 2 == 0 {
            day.source(100 + n);
        } else {
            day.edit("t05.test.mjs");
        }
        day.until(start + (n as u64 + 1) * 4_000);
    }
    for l in &day.lists {
        println!(
            "{:6} {} {:?}",
            l.0 - start,
            l.1,
            if l.2.len() > 10 {
                vec![l.2.len().to_string()]
            } else {
                l.2.clone()
            }
        );
    }
    for n in 0..14 {
        println!(
            "{n} began {} told {:?}",
            day.runs(n),
            day.of(n).iter().map(|t| t.0 - start).collect::<Vec<_>>()
        );
    }
    day.open_all();
    day.end();
}

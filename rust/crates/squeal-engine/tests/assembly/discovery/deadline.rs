use super::*;

const BUDGET: Duration = Duration::from_secs(2);

fn delayed(t: &Scratch, delay_ms: u64) -> WorktreeEngine {
    install(t);
    t.write("squeal.config.json", r#"{"coverage":{"enabled":false}}"#);
    t.write(
        "vitest.config.mjs",
        &r#"
import {appendFileSync} from 'node:fs';
export default {
  test: {cache:false,include:['*.test.mjs']},
  plugins: [{name:'delay', async transform(_, id) {
    if (!id.endsWith('.test.mjs')) return;
    appendFileSync('../started', id+'\n');
    await new Promise(resolve => setTimeout(resolve, DELAY));
  }}]
};"#
        .replace("DELAY", &delay_ms.to_string()),
    );
    for i in 1..=32 {
        t.write(
            &format!("{i}.test.mjs"),
            "import {it} from 'vitest'; it('pass',()=>{});",
        );
    }
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    let mut reg = t.reg();
    reg.call_timeout = BUDGET;
    WorktreeEngine::start(reg, Seed::default(), 0).unwrap()
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn queued_closures_do_not_spend_their_budget_waiting_in_line() {
    let t = Scratch::new("steady");
    let mut e = delayed(&t, 100);
    ready(&mut e);
    assert_eq!(e.status().files.len(), 32);
    assert_eq!(
        fs::read_to_string(t.0.join("started"))
            .unwrap()
            .lines()
            .count(),
        32
    );
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn stalled_head_still_times_out_in_one_budget() {
    let t = Scratch::new("stall");
    let mut e = delayed(&t, 10_000);
    until(|| {
        pump(&mut e, 0);
        assert!(e.control().problem.is_none());
        t.0.join("started").exists()
    });
    let start = Instant::now();
    until(|| {
        pump(&mut e, 0);
        e.control().problem.is_some()
    });
    let elapsed = start.elapsed();
    let problem = e.control().problem.unwrap();
    assert!(
        problem.contains("closure") && problem.contains("timed out"),
        "{problem}"
    );
    assert!(elapsed > BUDGET / 2 && elapsed < BUDGET * 3, "{elapsed:?}");
    e.shutdown().unwrap();
}

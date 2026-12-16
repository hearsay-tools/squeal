use super::*;

// Import from the test tree so tsx resolves the same way as for the TS hosts,
// not from the throwaway checkout used as cwd by Pair::js.
const SERVE: &str = r#"
import { pathToFileURL } from "node:url";
await import(pathToFileURL(process.argv[1] + "/../crates/squeal-daemon/tests/hook_process/opencode/serve.mjs"));
"#;

pub(super) fn run() {
    for scenario in ["before", "after", "early", "late", "refuse"] {
        sample(scenario, 1500);
    }
    if !cfg!(debug_assertions) {
        for _ in 0..3 {
            for wait in [0, 1500] {
                sample("timing", wait);
            }
        }
    }
}

fn sample(scenario: &str, wait: i64) {
    fixture::with_clone(|pair| {
        policy(pair, "stop", object! {"waitMs"=>wait});
        let d = empty_start(pair);
        let home = layout::home(&pair.roots[1]);
        let input = object! {
            "home"=>home.to_str().unwrap(), "scenario"=>scenario,
            "wait"=>wait,
            "binding"=>pair.shim_facts(&d,0,OpenCode,"chat","main")
        };
        thread::scope(|scope| {
            let js = scope.spawn(|| pair.js(1, SERVE, &input));
            let mut initial = None;
            for gate in ["active", "blocked", "heard"] {
                if gate == "blocked" && !matches!(scenario, "before" | "after") {
                    continue;
                }
                while !home.join(gate).exists() && !js.is_finished() {
                    thread::sleep(Duration::from_millis(5));
                }
                if js.is_finished() {
                    break;
                }
                let session = fs::read_to_string(home.join(gate)).unwrap();

                if gate == "active" {
                    initial = Some(view(pair, &session, "main", 0, 0));
                    pair.roots[0].edit("broken", "first");
                    pair.produced(&d, 0, 1, 1);
                } else {
                    let seen = if scenario == "timing" {
                        writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                            let pin = initial.as_ref().unwrap();
                            Ok(pin
                                .read(tx, Slot::Revision)?
                                .stored()
                                .unwrap()
                                .as_i64()
                                .unwrap())
                        })
                        .unwrap()
                    } else {
                        i64::from(gate == "heard" || scenario != "before")
                    };
                    let pin = view(pair, &session, "main", seen, usize::try_from(seen).unwrap());
                    if scenario == "timing" {
                        eprintln!("timing/{wait} writer revision={seen}");
                    }
                    assert!(initial.as_ref() == Some(&pin));
                }
                fs::write(home.join(format!("{gate}.done")), []).unwrap();
            }
            let result = js.join().unwrap();
            eprintln!("{scenario}/{wait} {}", squeal_json::to_string(&result));
            assert!(result["error"].is_null());
            assert!(home.join("heard.done").exists());
        });
        pair.shutdown(d);
    });
}

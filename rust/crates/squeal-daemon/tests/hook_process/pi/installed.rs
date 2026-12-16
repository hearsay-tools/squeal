//! Off by default in the Rust-only job, which has no pnpm install.
use super::*;

pub(super) fn rpc(mode: &str) {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        let dir = home(&pair.roots[1]);
        let input = object! {
            "facts"=>pair.shim_facts(&d,0,Pi,"pi","main"), "mode"=>mode,
            "release"=>home(&pair.roots[0]).join("release").to_str().unwrap()
        };
        let stale = mode == "stale";
        std::thread::scope(|scope| {
            let js = scope.spawn(|| pair.js(1, include_str!("rpc.mjs"), &input));
            let mut active = None;
            for gate in ["registered", "active", "wake"] {
                while !dir.join(gate).exists() && !js.is_finished() {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                if js.is_finished() {
                    break;
                }
                let session = fs::read_to_string(dir.join(gate)).unwrap();
                let key = pair.key(0, &session, "main");
                if gate == "registered" && stale {
                    debt(pair, &key, Pi, false, true);
                } else {
                    let pin = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                        let pin = key.resolve(tx)?.unwrap();
                        assert!(
                            pin.read(tx, Slot::RegistrationOwed)?.stored().is_none(),
                            "{gate} {mode}"
                        );
                        Ok(pin)
                    })
                    .unwrap();
                    if gate == "active" {
                        active = Some(pin);
                        pending(pair, &d);
                    } else if gate == "wake" {
                        assert!(active.as_ref() == Some(&pin));
                        pair.produced(&d, 0, 1, 1);
                        if stale {
                            let unpaid = state(pair, &pin, 0, Pass);
                            assert!(unpaid.delivered.is_none());
                            assert_eq!(unpaid.idle.unwrap().files, ["app\0x.test.mjs"]);
                        } else {
                            assert!(state(pair, &pin, 1, Fail).delivered.is_some());
                        }
                    }
                }
                fs::write(dir.join(format!("{gate}.done")), []).unwrap();
            }
            let a = js.join().unwrap();
            assert!(a["error"].is_null(), "{mode}: {a:?}");
            let shown = mode != "async";
            assert_eq!(
                a["requests"],
                array![array![shown, false], array![shown, shown]]
            );
            let pin = active.unwrap();
            assert!(state(pair, &pin, 1, Fail).delivered.is_some());
            eprintln!("Pi RPC {mode}: {:?}", a["requests"]);
        });
        pair.shutdown(d);
    });
}

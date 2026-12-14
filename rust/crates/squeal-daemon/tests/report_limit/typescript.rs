use super::*;
use squeal_json::parse;
use std::path::Path;
use std::process::Command;

#[test]
#[ignore = "needs pnpm install and an explicit SQUEAL_NODE, see delivery/NOTES.md"]
fn full_utf16_reports_match_the_production_typescript_formatters() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let node = std::env::var_os("SQUEAL_NODE").unwrap();
    assert!(Path::new(&node).is_absolute());
    let out = Command::new(node)
        .current_dir(root)
        .env_clear()
        .args([
            "--import",
            "tsx",
            "rust/crates/squeal-daemon/tests/report_limit/oracle.mjs",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let cases = parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
    let compare = |id: &str, text: J| {
        let expected = cases[id].as_js_str().unwrap();
        if expected != &text {
            let at = expected
                .units()
                .zip(text.units())
                .take_while(|(a, b)| a == b)
                .count();
            panic!(
                "{id} first differs at UTF-16 unit {at}, TS {}, Rust {}",
                expected.len_utf16(),
                text.len_utf16()
            );
        }
    };
    let [intact, cut] = ordinary();
    compare("ordinary", intact);
    compare("ordinaryCut", cut);
    for primer in [false, true] {
        for size in [9_999, 10_000, 10_001] {
            compare(
                &format!("reg{primer}{size}"),
                registration::head(primer, size),
            );
        }
    }
    compare("disclosed", registration::disclosure(true));
    compare("clipped", registration::disclosure(false));
    for pad in [41, 42, 43] {
        let r = Rig::new();
        let (p, c) = failures(&r, 21, pad);
        for (key, event) in [("tool", Event::Tool), ("stop", Event::Stop)] {
            let lease = r.book.reserve(&p, end()).unwrap();
            let d = history(&r, &c, event, display().command, false).unwrap();
            compare(&format!("{key}{pad}"), d.prepared.text.unwrap());
            r.book.release(lease).unwrap();
        }
        r.writers.close().unwrap();
    }
    let r = Rig::new();
    let (p, c) = failures(&r, 40, 0);
    for (key, edited) in [("overflow", false), ("warning", true)] {
        let lease = r.book.reserve(&p, end()).unwrap();
        let d = history(&r, &c, Event::Tool, display().command, edited).unwrap();
        compare(key, d.prepared.text.unwrap());
        r.book.release(lease).unwrap();
    }
    let cut = cases["cut"].as_str().unwrap();
    assert_eq!(cut.encode_utf16().count(), 10_000);
    assert!(cut.contains("ccc...\n\nFull output:"));
    let lease = r.book.reserve(&p, end()).unwrap();
    assert!(history(&r, &c, Event::Tool, &"c".repeat(700).into(), false).is_err());
    r.book.release(lease).unwrap();
    r.writers.close().unwrap();
}

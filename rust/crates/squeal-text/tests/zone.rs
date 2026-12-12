//! Row 032-17, review Wave 3 B3: the production zone ([`Local`], `squeal-zone`'s ICU
//! resolution of `TZ`) gives the clock texts Node's `Date` gives under the same `TZ`.
//!
//! The parent test starts this test binary again for each `TZ`, running only `zone_child`, and
//! `node` with the same `TZ`; each prints the offset and the `HH:MM:SS` text at the same
//! instants. Neither the parent nor `cargo test` sets a process-wide `TZ`. Node is `node` on
//! `PATH`, or `SQUEAL_NODE`; the test fails without one.

use std::process::Command;

use squeal_text::zone::{Local, Zone, time_text};

/// Set in the children this test starts.
const CHILD: &str = "SQUEAL_TEXT_ZONE_CHILD";

/// Instants (whole milliseconds): Warsaw's 2026 changes, St. John's 2026 changes, the epoch,
/// local mean time in 1900, past 2038, a negative fraction of a second, and the range's ends.
const INSTANTS: [f64; 16] = [
    1_774_745_999_000.0,
    1_774_746_000_000.0,
    1_792_889_999_000.0,
    1_792_890_000_000.0,
    1_772_947_799_000.0,
    1_772_947_800_000.0,
    1_793_507_399_000.0,
    1_793_507_400_000.0,
    0.0,
    -1.0,
    -2_208_988_800_000.0,
    2_208_988_800_000.0,
    4_102_444_800_123.0,
    -86_399_999.0,
    8.64e15,
    -8.64e15,
];

/// The six named zones of row 032-17, then the review's POSIX rules and ICU's other spellings.
/// Unset is checked apart.
const ZONES: [&str; 14] = [
    "UTC",
    "Europe/Warsaw",
    "Asia/Kolkata",
    "America/St_Johns",
    "Squeal/No_Such_Zone",
    "",
    "EST5EDT,M3.2.0,M11.1.0",
    "XXX-2YYY,M3.1.0,M10.1.0",
    ":Europe/Warsaw",
    "EST5EDT",
    "posix/Europe/Warsaw",
    "right/Europe/Warsaw",
    "UTC0",
    "GMT+5",
];

/// Node's offset and text at each instant, one `offset text` line each, from the local getters
/// as `test/contracts/status-text/case.ts` reads them.
const NODE_SCRIPT: &str = r#"
const days = (y, m, d) => {
  const year = m <= 2 ? y - 1 : y;
  const era = Math.floor(year / 400);
  const yoe = year - era * 400;
  const doy = Math.floor((153 * (m + (m > 2 ? -3 : 9)) + 2) / 5) + d - 1;
  return era * 146097 + yoe * 365 + Math.floor(yoe / 4) - Math.floor(yoe / 100) + doy - 719468;
};
const pad = (n) => String(n).padStart(2, "0");
for (const at of JSON.parse(process.argv[1])) {
  const d = new Date(at);
  const local = days(d.getFullYear(), d.getMonth() + 1, d.getDate()) * 86400000 +
    ((d.getHours() * 60 + d.getMinutes()) * 60 + d.getSeconds()) * 1000 + d.getMilliseconds();
  console.log(`${local - d.getTime()} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`);
}
"#;

fn instants_json() -> String {
    let all: Vec<String> = INSTANTS.iter().map(|t| squeal_json::number(*t)).collect();
    format!("[{}]", all.join(","))
}

/// In a child: prints this crate's offset and text at each instant.
#[test]
fn zone_child() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    for t in INSTANTS {
        let offset = Local.offset_ms(t);
        println!(
            "zone-line {} {}",
            squeal_json::number(offset),
            time_text(t, &Local)
        );
    }
}

/// `TZ` set to `tz`, or removed for `None`.
fn with_tz<'a>(command: &'a mut Command, tz: Option<&str>) -> &'a mut Command {
    match tz {
        Some(tz) => command.env("TZ", tz),
        None => command.env_remove("TZ"),
    }
}

fn rust_lines(tz: Option<&str>) -> Vec<String> {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", "zone_child", "--nocapture", "--test-threads=1"])
        .env(CHILD, "1");
    let out = with_tz(&mut command, tz)
        .output()
        .expect("the test binary starts");
    assert!(out.status.success(), "child failed: {out:?}");
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        // The harness writes `test zone_child ... ` before the first line, without a newline.
        .filter_map(|l| l.split_once("zone-line ").map(|(_, rest)| rest.to_owned()))
        .collect()
}

fn node_lines(tz: Option<&str>) -> Vec<String> {
    let node = std::env::var("SQUEAL_NODE").unwrap_or_else(|_| "node".to_owned());
    let mut command = Command::new(&node);
    command.args(["-e", NODE_SCRIPT, &instants_json()]);
    let out = with_tz(&mut command, tz)
        .output()
        .unwrap_or_else(|e| panic!("this test needs Node (`{node}`, or SQUEAL_NODE): {e}"));
    assert!(out.status.success(), "node failed: {out:?}");
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn local_offsets_agree_with_node_under_each_tz() {
    for tz in ZONES.iter().map(|z| Some(*z)).chain([None]) {
        let rust = rust_lines(tz);
        let node = node_lines(tz);
        assert_eq!(rust.len(), INSTANTS.len(), "TZ={tz:?}: {rust:?}");
        for ((t, r), n) in INSTANTS.iter().zip(&rust).zip(&node) {
            assert_eq!(r, n, "TZ={tz:?} at {t}: Rust {r}, Node {n}");
        }
    }
}

#[test]
fn a_child_reads_its_own_tz() {
    // The children's `TZ` reaches the zone: Warsaw's offset moves at its spring change.
    let warsaw = rust_lines(Some("Europe/Warsaw"));
    assert!(warsaw[0].starts_with("3600000 "), "{warsaw:?}");
    assert!(warsaw[1].starts_with("7200000 "), "{warsaw:?}");
    assert!(rust_lines(Some("Asia/Kolkata"))[8].starts_with("19800000 "));
    let st_johns = rust_lines(Some("America/St_Johns"));
    assert!(st_johns[4].starts_with("-12600000 ") && st_johns[5].starts_with("-9000000 "));
}

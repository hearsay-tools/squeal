//! Review Wave 3 B3: [`Local`] agrees with Node's `Date` under the same `TZ`, both ways.
//!
//! For each `TZ` (and unset) the test starts this test binary again, running only
//! `zone_child`, and `node` with the same environment. Each prints, per instant, the offset the
//! local getters read, and, per local field set, the instant `new Date(y, m, d, h, mi, s)` gives
//! with its `getDate()` and `getMonth()`. Neither the parent nor `cargo test` sets a
//! process-wide `TZ`. Node is `node` on `PATH`, or `SQUEAL_NODE`; the test fails without one.

use std::process::Command;

use squeal_zone::{Local, Zone, local_time_ms};

const CHILD: &str = "SQUEAL_ZONE_CHILD";

/// Instants (whole milliseconds): the 2026 changes of Warsaw, St. John's and New York, the
/// epoch, 1900 (local mean time), 2040 and 2100 (footer rules only), a negative fraction of a
/// day, and the range's ends.
const INSTANTS: [f64; 18] = [
    1_774_745_999_000.0,
    1_774_746_000_000.0,
    1_792_889_999_000.0,
    1_792_890_000_000.0,
    1_772_947_799_000.0,
    1_772_947_800_000.0,
    1_793_507_399_000.0,
    1_793_507_400_000.0,
    1_772_953_200_000.0,
    1_793_512_800_000.0,
    0.0,
    -1.0,
    -2_208_988_800_000.0,
    2_208_988_800_000.0,
    4_102_444_800_123.0,
    -86_399_999.0,
    8.64e15,
    -8.64e15,
];

/// Local fields `[year, month (0 to 11), day, hours, minutes, seconds]`: gaps and overlaps of
/// Warsaw, New York and St. John's in 2026, a plain day, a day overflow, 1900 and 2100.
const FIELDS: [[f64; 6]; 12] = [
    [2026.0, 2.0, 29.0, 2.0, 30.0, 0.0],
    [2026.0, 9.0, 25.0, 2.0, 30.0, 0.0],
    [2026.0, 2.0, 8.0, 2.0, 30.0, 0.0],
    [2026.0, 10.0, 1.0, 1.0, 30.0, 0.0],
    [2026.0, 2.0, 8.0, 2.0, 15.0, 0.0],
    [2026.0, 10.0, 1.0, 0.0, 45.0, 0.0],
    [2026.0, 6.0, 1.0, 12.0, 34.0, 56.0],
    [2026.0, 1.0, 30.0, 1.0, 0.0, 0.0],
    [1900.0, 0.0, 1.0, 0.0, 0.0, 0.0],
    [2100.0, 6.0, 1.0, 3.0, 0.0, 0.0],
    [2026.0, 11.0, 31.0, 23.0, 59.0, 59.0],
    [2026.0, 9.0, 4.0, 2.0, 30.0, 0.0],
];

/// The review's POSIX rules, ICU's other spellings, the six named zones of row 032-17 and
/// zones whose rules stress the reader (half-hour daylight, +12:45, +14, southern, a
/// two-hour change, no daylight since 2019). Unset is checked apart.
const ZONES: [&str; 30] = [
    "EST5EDT,M3.2.0,M11.1.0",
    "XXX-2YYY,M3.1.0,M10.1.0",
    "CET-1CEST",
    ":Europe/Warsaw",
    ":",
    "EST5EDT",
    "posix/Europe/Warsaw",
    "right/Europe/Warsaw",
    "/usr/share/zoneinfo/Asia/Kolkata",
    "UTC0",
    "Foo5",
    "GMT+5",
    "IST",
    "PST",
    "UTC",
    "Europe/Warsaw",
    "Asia/Kolkata",
    "America/St_Johns",
    "Squeal/No_Such_Zone",
    "",
    "America/New_York",
    "Australia/Sydney",
    "Australia/Lord_Howe",
    "Pacific/Chatham",
    "Pacific/Kiritimati",
    "America/Sao_Paulo",
    "Antarctica/Troll",
    "Etc/GMT+12",
    "Etc/GMT-14",
    "Asia/Calcutta",
];

const NODE_SCRIPT: &str = r#"
const days = (y, m, d) => {
  const year = m <= 2 ? y - 1 : y;
  const era = Math.floor(year / 400);
  const yoe = year - era * 400;
  const doy = Math.floor((153 * (m + (m > 2 ? -3 : 9)) + 2) / 5) + d - 1;
  return era * 146097 + yoe * 365 + Math.floor(yoe / 4) - Math.floor(yoe / 100) + doy - 719468;
};
const [instants, fields] = JSON.parse(process.argv[1]);
for (const at of instants) {
  const d = new Date(at);
  const local = days(d.getFullYear(), d.getMonth() + 1, d.getDate()) * 86400000 +
    ((d.getHours() * 60 + d.getMinutes()) * 60 + d.getSeconds()) * 1000 + d.getMilliseconds();
  console.log(`offset ${at} ${local - d.getTime()}`);
}
for (const f of fields) {
  const d = new Date(...f);
  console.log(`local ${f.join(",")} ${d.getTime()} ${d.getDate()} ${d.getMonth()}`);
}
"#;

fn n(x: f64) -> String {
    squeal_json::number(x)
}

/// What this crate gives, in the lines `NODE_SCRIPT` prints.
fn lines() -> Vec<String> {
    let mut out = Vec::new();
    for at in INSTANTS {
        out.push(format!("offset {} {}", n(at), n(Local.offset_ms(at))));
    }
    for f in FIELDS {
        let (t, day, month) = local_time_ms(&Local, f);
        let joined: Vec<String> = f.iter().map(|x| n(*x)).collect();
        out.push(format!(
            "local {} {} {} {}",
            joined.join(","),
            n(t),
            n(day),
            n(month)
        ));
    }
    out
}

/// In a child: prints [`lines`].
#[test]
fn zone_child() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    for line in lines() {
        println!("zone-line {line}");
    }
}

fn with_tz(command: &mut Command, tz: Option<&str>) {
    match tz {
        Some(tz) => command.env("TZ", tz),
        None => command.env_remove("TZ"),
    };
}

fn rust_lines(tz: Option<&str>) -> Vec<String> {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", "zone_child", "--nocapture", "--test-threads=1"])
        .env(CHILD, "1");
    with_tz(&mut command, tz);
    let out = command.output().expect("the test binary starts");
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
    let instants: Vec<String> = INSTANTS.iter().map(|t| n(*t)).collect();
    let fields: Vec<String> = FIELDS
        .iter()
        .map(|f| format!("[{}]", f.map(n).join(",")))
        .collect();
    let arg = format!("[[{}],[{}]]", instants.join(","), fields.join(","));
    let mut command = Command::new(&node);
    command.args(["-e", NODE_SCRIPT, &arg]);
    with_tz(&mut command, tz);
    let out = command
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
fn local_agrees_with_node_under_each_tz_both_ways() {
    let mut differ = Vec::new();
    for tz in ZONES.iter().map(|z| Some(*z)).chain([None]) {
        let rust = rust_lines(tz);
        let node = node_lines(tz);
        assert_eq!(rust.len(), INSTANTS.len() + FIELDS.len(), "TZ={tz:?}");
        assert_eq!(node.len(), rust.len(), "TZ={tz:?}: {node:?}");
        for (r, n) in rust.iter().zip(&node) {
            if r != n {
                differ.push(format!("TZ={tz:?}: Rust `{r}`, Node `{n}`"));
            }
        }
    }
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

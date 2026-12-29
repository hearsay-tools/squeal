//! Release-only component benchmark. See `collect_bench.md` for paired reproduction.
use squeal_json::{JsString, Object, Value, object, parse, to_string};
use std::{hint::black_box, time::Instant};

fn main() {
    if cfg!(debug_assertions) {
        eprintln!("run with --release");
        std::process::exit(2);
    }
    assert_eq!(size_of::<Object>(), size_of::<Vec<(JsString, Value)>>());
    let args: Vec<_> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("oxlint");
    let n: usize = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(20_000);
    let distinct: usize = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(n);
    let keys: Vec<String> = (0..n)
        .map(|i| match mode {
            "numeric" => (n - i - 1).to_string(),
            _ => format!("src/components/module_{:06}/index.ts", i % distinct.max(1)),
        })
        .collect();
    let build = || {
        let pairs = keys.iter().map(|p| (p.as_str(), true));
        if mode == "unknown" {
            let mut pairs = pairs;
            std::iter::from_fn(|| pairs.next()).collect()
        } else {
            pairs.collect()
        }
    };
    let payload = |linted: Object| {
        object! {"key" => "sha256-synthetic-config-key", "config" => Value::Null,
        "linted" => linted}
    };
    let expected = if mode.ends_with("_control") {
        // Independent inputs: do not warm or fragment the allocator with FromIterator.
        // All generated keys are ASCII paths without JSON escapes.
        let linted = keys
            .iter()
            .map(|key| format!("\"{key}\":true"))
            .collect::<Vec<_>>()
            .join(",");
        parse(&format!(
            "{{\"key\":\"sha256-synthetic-config-key\",\"config\":null,\"linted\":{{{linted}}}}}"
        ))
        .unwrap()
    } else {
        payload(build())
    };
    let raw = to_string(&expected);
    assert_eq!(parse(&raw).unwrap(), expected);
    let count = if n < 1_000 {
        (500_000 / (n + 1)).max(500)
    } else {
        1
    };
    let start = Instant::now();
    for _ in 0..count {
        match mode {
            "write" | "write_control" => drop(black_box(to_string(black_box(&expected)))),
            "parse" | "parse_control" => drop(black_box(parse(black_box(&raw)).unwrap())),
            "oxlint" => drop(black_box(to_string(&payload(build())))),
            _ => drop(black_box(build())),
        }
    }
    let ms = start.elapsed().as_secs_f64() * 1_000.0 / count as f64;
    // Validate the same public path after timing, including numeric ordering and duplicates.
    assert_eq!(to_string(&payload(build())), raw);
    println!("{mode},{n},{distinct},{},{count},{ms:.9}", raw.len());
}

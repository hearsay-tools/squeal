//! Public import timing without allocator instrumentation. See import_validation.md.
#[path = "../tests/support/import_bundle.rs"]
mod fixture;

use squeal_ci::{
    codec::parse_bundle,
    transfer::{ImportOptions, ScratchStore, import_results},
};
use squeal_json::{object, to_string};
use std::{hint::black_box, time::Instant};

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    assert_eq!(args.len(), 4, "FILES PATHS MODE REPEATS");
    let files: usize = args[0].parse().unwrap();
    let paths: usize = args[1].parse().unwrap();
    let mode = &args[2];
    let repeats: usize = args[3].parse().unwrap();
    let mut bundle = fixture::bundle(files, paths);
    let expected_error = match mode.as_str() {
        "valid" | "dry" | "parse" => None,
        "early" => {
            fixture::set(&mut bundle, &["format"], "future".into());
            Some("unknown format future; this Squeal reads squeal-results/1")
        }
        "late" => {
            fixture::set(&mut bundle, &["projectDiscovery"], object! {"unit"=>false});
            Some("its projectDiscovery is malformed")
        }
        "carry" => {
            fixture::set(&mut bundle, &["header", "carry"], true.into());
            Some(
                "it is a carry export (ci export --carry or --select), a pull request's partial results; squeal import takes no carry export, and has no option to",
            )
        }
        "key" => {
            fixture::set(&mut bundle, &["header", "keyFormat"], 20.into());
            Some("the export's key format is 20; this Squeal's is 21")
        }
        _ => panic!("unknown mode {mode}"),
    };
    let encoded = to_string(&bundle);
    println!("mode,files,paths,bundle_bytes,repeat,elapsed_ns");
    for repeat in 0..repeats {
        let store = ScratchStore::new().unwrap();
        let options = ImportOptions {
            import_id: "i",
            file_hash: "h",
            now: 1,
            dry_run: mode == "dry",
        };
        let started = Instant::now();
        let result = if mode == "parse" {
            // Unchanged owned API, a negative control; include clone and drop.
            parse_bundle(black_box(bundle.clone())).map(|v| {
                black_box(v);
                Default::default()
            })
        } else {
            import_results(&store, black_box(&bundle), options, None).map_err(|e| e.to_string())
        };
        let elapsed = started.elapsed().as_nanos();
        match expected_error {
            Some(message) => assert_eq!(result.unwrap_err(), message),
            None => {
                let counts = result.unwrap();
                if mode != "parse" {
                    assert_eq!(counts.results, files * 18);
                    assert_eq!(counts.closures, files);
                }
            }
        }
        let rows: i64 = store
            .connection()
            .query_row("SELECT count(*) FROM results", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            rows,
            if mode == "valid" {
                (files * 18) as i64
            } else {
                0
            },
            "rejection and dry runs must leave no results"
        );
        assert_eq!(to_string(&bundle), encoded, "input changed");
        println!(
            "{mode},{files},{paths},{},{repeat},{elapsed}",
            encoded.len()
        );
    }
}

//! Release-only probe of the public tree and command paths. See `examples/children.md`.
#![forbid(unsafe_code)]

use std::cell::Cell;
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

use squeal_ps::model::measure::below;
use squeal_ps::{
    CpuTimes, HostReading, LockEntry, MemoryKind, ProcessMemory, ProcessRow, ProcessTable,
    PsPlatform, PsSource, TableError, UnixListener,
};

struct Source(ProcessTable);

impl PsSource for Source {
    fn platform(&self) -> PsPlatform {
        PsPlatform::Linux
    }
    fn memory_kind(&self) -> MemoryKind {
        MemoryKind::Private
    }
    fn reads_marks(&self) -> bool {
        true
    }
    fn clock_ticks(&self) -> f64 {
        100.0
    }
    fn boot_time(&self) -> Option<f64> {
        Some(0.0)
    }
    fn process_table(
        &self,
        _: Option<&[f64]>,
        _: Option<&ProcessTable>,
    ) -> Result<ProcessTable, TableError> {
        Ok(self.0.clone())
    }
    fn cmdline(&self, _: f64) -> Option<Vec<String>> {
        Some(vec!["node".into(), "ordinary.js".into()])
    }
    fn mark_of(&self, _: f64) -> Option<String> {
        None
    }
    fn memory(&self, _: f64) -> Option<ProcessMemory> {
        Some(ProcessMemory {
            bytes: 1024.0,
            swap_bytes: Some(0.0),
        })
    }
    fn fds(&self, _: f64) -> Option<Vec<String>> {
        Some(vec![])
    }
    fn locks(&self) -> Option<Vec<LockEntry>> {
        Some(vec![])
    }
    fn file_key(&self, _: &Path) -> Option<String> {
        None
    }
    fn unix_listeners(&self) -> Option<Vec<UnixListener>> {
        Some(vec![])
    }
    fn pid_namespace(&self) -> Option<String> {
        Some("isolated".into())
    }
    fn host(&self) -> HostReading {
        HostReading {
            load: Some([0.0; 3]),
            cpu_pressure: Some(0.0),
            memory_pressure: None,
            mem_total: Some(8e9),
            mem_available: Some(7e9),
            swap_total: Some(0.0),
            swap_used: Some(0.0),
            cpu_time: Some(CpuTimes {
                busy: 0.0,
                total: 100.0,
            }),
            cpus: 4.0,
        }
    }
}

fn command(source: &Source, root: &str) -> Vec<u8> {
    let clock = Cell::new(0.0);
    let mut out = vec![];
    let mut err = vec![];
    let env = |k: &str| (k == "HOME").then(|| root.to_owned());
    let mut io = squeal_ps::command::PsIo {
        stdout: &mut out,
        stderr: &mut err,
        cwd: root,
        env: &env,
        now: &|| 1_800_000_000_000.0,
    };
    let checkouts = squeal_ps::model::checkouts::CheckoutReads {
        xdg_cache_home: Some(root),
        home_dir: &String::new,
        compare: &str::cmp,
        host: squeal_ps::model::checkouts::marker::LeaseHost {
            namespace: None,
            stat: &|_| Ok(None),
            signal: &|_| unreachable!(),
        },
    };
    let code = squeal_ps::command::ps_command(
        &["--full".into()],
        &mut io,
        squeal_ps::command::PsCommandOptions {
            platform: "linux",
            source: Some(source),
            mono: &|| clock.get(),
            wait: &|ms| clock.set(ms),
            temp_dir: root,
            uid: 1000.0,
            home_dir: &String::new,
            containers: None,
            checkouts: &checkouts,
            node: &|| None,
        },
    );
    assert!(code < 2, "{}", String::from_utf8_lossy(&err));
    out
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    assert_eq!(
        args.len(),
        7,
        "children below|command siblings|typical|chain N repeats iterations isolated-root"
    );
    let mode = &args[1];
    let shape = &args[2];
    let n: u32 = args[3].parse().unwrap();
    let repeats: u32 = args[4].parse().unwrap();
    let iterations: u32 = args[5].parse().unwrap();
    let root = &args[6];
    assert!(Path::new(root).is_dir());
    let source = Source(
        (0..n)
            .map(|i| ProcessRow {
                pid: f64::from(i + 2),
                ppid: f64::from(match shape.as_str() {
                    "siblings" => 1,
                    "typical" => i / 10 + 1,
                    "chain" => i + 1,
                    _ => panic!("unknown shape"),
                }),
                comm: "node".into(),
                state: Some("S".into()),
                start_ticks: 100.0,
                cpu_ticks: 10.0,
                child_ticks: Some(0.0),
                nice: 0.0,
                uid: Some(1000.0),
            })
            .collect(),
    );
    println!("mode,shape,n,iterations,ns_per_call,output_len,checksum");
    for _ in 0..repeats {
        let start = Instant::now();
        let mut len = 0;
        let mut checksum = 0;
        for _ in 0..iterations {
            if mode == "below" {
                let out = black_box(below(black_box(&source.0), &[1.0]));
                len = out.len();
                checksum = out
                    .iter()
                    .fold(0_u64, |a, v| a.wrapping_mul(31).wrapping_add(v.to_bits()));
                black_box(out);
            } else {
                assert_eq!(mode, "command");
                let out = black_box(command(black_box(&source), root));
                len = out.len();
                checksum = out
                    .iter()
                    .fold(0_u64, |a, v| a.wrapping_mul(31).wrapping_add(u64::from(*v)));
                black_box(out);
            }
        }
        println!(
            "{mode},{shape},{n},{iterations},{},{len},{checksum}",
            start.elapsed().as_nanos() / u128::from(iterations)
        );
    }
}

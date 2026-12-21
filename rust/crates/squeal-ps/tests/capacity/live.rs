//! The windows on the machine itself: a real child's CPU reaped by its parent on Linux, no
//! tree on macOS, and what one read costs.

// The helpers serve the Linux tests only.
#![cfg_attr(not(target_os = "linux"), allow(dead_code, unused_imports))]

use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use squeal_ps::capacity::CloneCpu;

pub fn is_root() -> bool {
    Command::new("id")
        .arg("-u")
        .output()
        .is_ok_and(|o| o.stdout.trim_ascii() == b"0")
}

/// A shell kept alive by the test, killed with its children on drop.
struct Shell(Child);

impl Drop for Shell {
    fn drop(&mut self) {
        for pid in children(self.0.id()) {
            let _ = Command::new("kill").arg(pid.to_string()).status();
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn shell(script: &str) -> Shell {
    Shell(
        Command::new("sh")
            .args(["-c", script])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    )
}

/// `pid`'s children now, from its threads' `children` files.
fn children(pid: u32) -> Vec<u32> {
    let Ok(tasks) = std::fs::read_dir(format!("/proc/{pid}/task")) else {
        return Vec::new();
    };
    tasks
        .flatten()
        .filter_map(|t| std::fs::read_to_string(t.path().join("children")).ok())
        .flat_map(|text| {
            text.split_whitespace()
                .filter_map(|p| p.parse().ok())
                .collect::<Vec<u32>>()
        })
        .collect()
}

/// `comm` of `pid`.
fn comm(pid: u32) -> String {
    std::fs::read_to_string(format!("/proc/{pid}/comm"))
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// `utime + stime` and `cutime + cstime` of `pid`, in ticks.
fn ticks(pid: u32) -> (f64, f64) {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let rest = &stat[stat.rfind(')').unwrap() + 2..];
    let f: Vec<f64> = rest
        .split(' ')
        .map(|x| x.parse().unwrap_or(f64::NAN))
        .collect();
    (f[11] + f[12], f[13] + f[14])
}

fn clock() -> squeal_ps::capacity::Clock {
    let start = Instant::now();
    Box::new(move || start.elapsed().as_secs_f64() * 1000.0)
}

/// A shell waits for a line, runs a CPU-bound subshell to its end, reaps it and sleeps. The
/// window across it counts the subshell's CPU through the shell's children's times: the
/// subshell is gone at the second read.
#[cfg(target_os = "linux")]
#[test]
fn a_reaped_child_is_counted_once_on_linux() {
    let mut sh =
        shell("read x; ( i=0; while [ $i -lt 300000 ]; do i=$((i+1)); done ); exec sleep 30");
    let pid = sh.0.id();
    let at = Instant::now();
    let now = clock();
    let mut cpu = CloneCpu::open(std::path::Path::new("/"), pid, now).expect("a tree");
    assert!(cpu.has_host());
    let first = cpu.read();
    assert_eq!((first.tree, first.host), (None, None));
    let before = ticks(pid);
    let read_at = at.elapsed();
    writeln!(sh.0.stdin.as_mut().unwrap()).unwrap();
    // `exec sleep` replaces the shell once it reaped the subshell.
    let deadline = Instant::now() + Duration::from_secs(60);
    while comm(pid) != "sleep" {
        assert!(Instant::now() < deadline, "the loop did not end");
        std::thread::sleep(Duration::from_millis(20));
    }
    let after = ticks(pid);
    let second = cpu.read();
    let window_ms = (at.elapsed() - read_at).as_secs_f64() * 1000.0;
    let reaped_ms = (after.1 - before.1) * 10.0;
    let own_ms = (after.0 - before.0) * 10.0;
    let tree_ms = second.tree.expect("a tree window") * window_ms;
    eprintln!(
        "reaped {reaped_ms} ms, own {own_ms} ms, tree {tree_ms:.1} ms over {window_ms:.1} ms, \
         host {:?} cores",
        second.host
    );
    assert!(reaped_ms >= 100.0, "the subshell used {reaped_ms} ms");
    assert_eq!(second.processes, 1);
    // The windows' clocks differ from this test's by the reads' own time: a few ms of the
    // window, and one tick of rounding either side.
    let truth = reaped_ms + own_ms;
    assert!(
        (tree_ms - truth).abs() <= 20.0 + truth * 0.05,
        "tree {tree_ms} ms, reaped plus own {truth} ms"
    );
    assert!(second.host.is_some_and(|h| h > 0.0));
}

/// On macOS `/proc` does not exist: no tree, no CPU gate (TypeScript `createTreeCpu` gives
/// `null` there too).
#[cfg(target_os = "macos")]
#[test]
fn no_tree_on_macos() {
    assert!(CloneCpu::this_process().is_none());
}

/// What one paired read costs: a daemon alone, and with 50 children. Prints the mean and the
/// slowest of 200 reads. `cargo test -p squeal-ps --test capacity -- --ignored --nocapture
/// sample_cost`
#[cfg(target_os = "linux")]
#[test]
#[ignore = "a measurement: run alone on a quiet host"]
fn sample_cost() {
    for (label, script) in [
        ("1 process", "exec sleep 60"),
        (
            "51 processes",
            "for i in $(seq 50); do sleep 60 & done; wait",
        ),
    ] {
        let sh = shell(script);
        let pid = sh.0.id();
        std::thread::sleep(Duration::from_millis(300));
        let mut cpu = CloneCpu::open(std::path::Path::new("/"), pid, clock()).unwrap();
        let mut times = Vec::new();
        let mut processes = 0;
        for _ in 0..200 {
            let at = Instant::now();
            processes = cpu.read().processes;
            times.push(at.elapsed().as_secs_f64() * 1e6);
        }
        times.sort_by(f64::total_cmp);
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        eprintln!(
            "sample cost, {label}: {processes} listed, mean {mean:.0} us, median {:.0} us, \
             max {:.0} us",
            times[times.len() / 2],
            times[times.len() - 1]
        );
        drop(sh);
    }
}

use super::*;
use squeal_remote::{
    disk_check::*,
    settings::{DiskCheck, OnSlowDisk},
};

pub(super) const CHECK: DiskCheck = DiskCheck {
    enabled: true,
    max_write_ms: 10.,
    on_slow_disk: OnSlowDisk::Refuse,
};
pub(super) fn disk(ms: f64) -> DiskProbe {
    DiskProbe {
        median_ms: ms,
        samples_ms: vec![ms],
    }
}

#[test]
fn timed_writes_in_relative_and_absolute_caches_leave_no_file_and_keep_existing_contents() {
    let l = login("exec /bin/sh -c \"$7\"");
    let mut p = places();
    assert_eq!((DISK_WRITES, DISK_BLOCK, DISK_PROBE_MS), (20, 4096, 60_000));
    let run = |p: &_| probe_disk(&l.env, &l.target, p, RunOptions::new(DISK_PROBE_MS)).unwrap();
    let result = run(&p);
    assert_eq!(result.samples_ms.len(), DISK_WRITES);
    assert!(result.samples_ms.iter().all(|n| n.is_finite() && *n >= 0.));
    assert_eq!(result.median_ms, median_of(&result.samples_ms));
    assert_eq!(
        fs::read_dir(l.root.path().join(&p.cache).join("squeal"))
            .unwrap()
            .count(),
        0
    );
    p.cache = l.root.path().join("absolute").to_str().unwrap().into();
    run(&p);
    let dir = Path::new(&p.cache).join("squeal");
    fs::write(dir.join("kept"), "x").unwrap();
    run(&p);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    assert_eq!(fs::read_to_string(dir.join("kept")).unwrap(), "x");
    p.node = "/srv/none/node".into();
    assert!(
        probe_disk(&l.env, &l.target, &p, RunOptions::new(5000))
            .unwrap_err()
            .starts_with("could not measure the disk of box:")
    );
}

#[test]
fn reject_wrong_shape_count_type_negative_and_nonfinite() {
    let l = login("cat answer");
    let p = places();
    for value in ["no JSON", "{}", "[1,2]", "-1", "null", "\"2\"", "1e500"] {
        let answer = if value.starts_with(['[', '{', 'n']) && value != "null" {
            value.to_string()
        } else {
            format!("[{}{value}]", "1,".repeat(19))
        };
        fs::write(l.root.path().join("answer"), &answer).unwrap();
        assert_eq!(
            probe_disk(&l.env, &l.target, &p, RunOptions::new(5000)).unwrap_err(),
            format!(
                "could not measure the disk of box: its Node printed {}",
                squeal_json::quote(&answer)
            )
        );
    }
}

#[test]
fn median_threshold_rounding_and_uncertainty() {
    assert_eq!(median_of(&[]), 0.);
    assert_eq!(median_of(&[5., 1., 3.]), 3.);
    assert_eq!(median_of(&[4., 1., 3., 2.]), 2.5);
    assert_eq!(
        judge_disk(
            DiskCheck {
                enabled: false,
                ..CHECK
            },
            || panic!()
        ),
        DiskVerdict::Skipped
    );
    assert_eq!(
        judge_disk(CHECK, || Ok(disk(10.))),
        DiskVerdict::Healthy(disk(10.))
    );
    assert_eq!(
        judge_disk(CHECK, || Ok(disk(34.4))),
        DiskVerdict::Slow {
            probe: disk(34.4),
            text: "degraded disk: 34 ms/sync, limit 10 ms".into()
        }
    );
    assert_eq!(
        judge_disk(CHECK, || Err("no ssh".into())),
        DiskVerdict::Unmeasured("no ssh".into())
    );
    assert_eq!(
        degraded_text(2.46, 1.5),
        "degraded disk: 2.5 ms/sync, limit 1.5 ms"
    );
    assert_eq!(
        degraded_text(123.4, 10.),
        "degraded disk: 123 ms/sync, limit 10 ms"
    );
}

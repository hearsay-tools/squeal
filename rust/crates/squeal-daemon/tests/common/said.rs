/// What a hook said on stderr itself. A development layout has no log file, so
/// what a slow disk writes to the log comes out there too (`src/scratch/slow.rs`).
pub fn said(stderr: &[u8]) -> String {
    let slow = |line: &str| {
        line.strip_prefix("squeal daemon: ").is_some_and(|l| {
            [
                "long write: ",
                "long clean-up: ",
                "slow start: ",
                "slow stop: ",
            ]
            .iter()
            .any(|p| l.starts_with(p))
        })
    };
    let all = std::str::from_utf8(stderr).unwrap();
    all.split_inclusive('\n').filter(|l| !slow(l)).collect()
}

use super::*;
use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

// Insert the barrier before registration without moving the producer diagnostic.
// Markers in the synthetic home cannot trigger a new worktree revision.
const BARRIER: &str = r#"
async function gate() {
  if (value !== 'broken') return;
  const dir = process.env.HOME;
  fs.appendFileSync(dir+'/entered', 'x');
  const deadline = Date.now()+20000;
  while (!fs.existsSync(dir+'/go')) {
    if (Date.now() > deadline) throw Error('producer gate timeout');
    await setTimeout(10);
  }
}
"#;

pub(super) fn until(mut check: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(8);
    while !check() {
        assert!(
            Instant::now() < end,
            "producer or hook never reached barrier"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

pub(super) struct Gate(PathBuf);
impl Gate {
    pub fn install(pair: &Pair<'_>, policy: &str) -> Self {
        let root = &pair.roots[0];
        let path = root.path.join("x.test.mjs");
        let orig = fs::read_to_string(&path).unwrap();
        let gated = orig.replacen("test('linked'", "test.before(gate); test('linked'", 1);
        assert_ne!(gated, orig);
        fs::write(path, gated + BARRIER).unwrap();
        let config = root.path.join("squeal.config.json");
        let orig = fs::read_to_string(&config).unwrap();
        fs::write(config, orig.replacen('{', &format!("{{{policy},"), 1)).unwrap();
        Self(layout::home(root))
    }
    pub fn entered(&self) {
        until(|| self.0.join("entered").try_exists().unwrap());
    }
    pub fn release(&self) {
        fs::write(self.0.join("go"), "").unwrap();
    }
    pub fn once(&self) {
        assert_eq!(fs::read(self.0.join("entered")).unwrap(), b"x");
    }
}

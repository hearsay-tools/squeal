//! 032-371 r4: one admission ask is sized from one view of the local widths.
//! A deterministic writer swaps the table between the `want` pass and the
//! `least` pass of `ask_for` (its first call at a grant of 1). No sleeps.
use super::*;

/// Every file runs at exactly this many workers (floor = ceiling).
type Table = Arc<usize>;

struct Widths {
    table: Mutex<Table>,
    next: Mutex<Option<Table>>,
}
impl Widths {
    fn new(width: usize) -> Self {
        Self {
            table: Mutex::new(Arc::new(width)),
            next: Mutex::default(),
        }
    }
    /// The concurrent writer, landing as sizing turns to `least`. A sizer
    /// that held the table lock would make this fail, not hang.
    fn write_at(&self, grant: usize) {
        if grant == 1
            && let Some(next) = self.next.lock().unwrap().take()
        {
            *self.table.try_lock().expect("no lock held while sizing") = next;
        }
    }
    fn current(&self) -> Table {
        self.table.lock().unwrap().clone()
    }
}

/// The r4 shape: one snapshot for the whole ask.
struct Snapshot(Widths);
/// The pre-r4 shape, a fresh read per file and grant, as the control.
struct PerCall(Widths);
/// An adapter that does not size: the trait default.
struct Plain;

fn unused<T>() -> Result<T> {
    Err("not called by sizing".into())
}
impl Adapter for Snapshot {
    fn call(&self, _: Method, _: Vec<Value>) -> Result<Value> {
        unused()
    }
    fn run(&self, _: &[Value], _: &RunRequest) -> Result<Value> {
        unused()
    }
    fn tier_sizer(&self) -> TierSizer<'_> {
        let view = self.0.current();
        Box::new(move |_, grant| {
            self.0.write_at(grant);
            *view
        })
    }
}
impl Adapter for PerCall {
    fn call(&self, _: Method, _: Vec<Value>) -> Result<Value> {
        unused()
    }
    fn run(&self, _: &[Value], _: &RunRequest) -> Result<Value> {
        unused()
    }
    fn tier_sizer(&self) -> TierSizer<'_> {
        Box::new(|_, grant| {
            self.0.write_at(grant);
            *self.0.current()
        })
    }
}
impl Adapter for Plain {
    fn call(&self, _: Method, _: Vec<Value>) -> Result<Value> {
        unused()
    }
    fn run(&self, _: &[Value], _: &RunRequest) -> Result<Value> {
        unused()
    }
}

fn files() -> Vec<Value> {
    ["a", "b", "c", "d"]
        .map(|p| object! {"project"=>"", "path"=>format!("{p}.test.mjs")})
        .to_vec()
}
fn ask(local: &dyn Adapter) -> (f64, f64) {
    let a = sized_ask(local, &files(), true, "run:1".into());
    (a.want, a.least)
}
fn update(w: &Widths, width: usize) {
    *w.next.lock().unwrap() = Some(Arc::new(width));
}

#[test]
fn a_write_between_want_and_least_mixes_per_call_reads() {
    let w = PerCall(Widths::new(1));
    update(&w.0, 2);
    assert_eq!(ask(&w), (1., 2.), "the hazard the snapshot removes");
}

#[test]
fn one_ask_reads_one_view_and_the_next_ask_sees_the_update() {
    let w = Snapshot(Widths::new(1));
    update(&w.0, 2);
    assert_eq!(ask(&w), (1., 1.), "both from the table at sizing start");
    assert!(w.0.next.lock().unwrap().is_none(), "the writer did land");
    assert_eq!(ask(&w), (2., 2.), "a new ask takes a new view");
    update(&w.0, 1);
    assert_eq!(ask(&w), (2., 2.));
    assert_eq!(ask(&w), (1., 1.));
}

#[test]
fn the_default_sizes_at_the_grant_as_before() {
    assert_eq!(ask(&Plain), (4., 1.));
    let one = sized_ask(&Plain, &files()[..1], false, "run:2".into());
    assert_eq!((one.want, one.least), (1., 1.));
    assert!(matches!(
        one.kind,
        Some(crate::connect::PoolTierKind::Checkpoint)
    ));
    assert_eq!(one.token, Some(JsString::from("run:2")));
}

#[cfg(test)]
pub(super) mod r2_pipe {
    use super::*;
    use std::process::{Command, Stdio};
    use std::sync::atomic::AtomicUsize;
    thread_local!(static T: std::cell::RefCell<Option<Arc<AtomicUsize>>> = const { std::cell::RefCell::new(None) });
    pub fn turn() { T.with_borrow(|t| if let Some(t) = t { t.fetch_add(1, Ordering::Relaxed); }); }
    struct G { c: Channel, told: Arc<AtomicUsize>, turns: Arc<AtomicUsize>, ended: mpsc::Receiver<Instant> }
    fn guest(script: &str, deadlines: Deadlines) -> G {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", script]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let child = crate::ssh::r2_child(&mut cmd);
        let (send, recv) = mpsc::channel();
        let (end, done) = mpsc::channel();
        let (gone, ended) = mpsc::channel();
        let force = Force { hook: Arc::new(|_, _, _| ()), send: send.clone() };
        INIT_STATE
        let state = Arc::new(state);
        let shared = state.clone();
        let turns = Arc::new(AtomicUsize::new(0));
        let count = turns.clone();
        thread::spawn(move || {
            T.set(Some(count));
            pump(child, recv, WAKE_ARG shared, deadlines, Arc::new(|_| ()), force);
            let _ = gone.send(Instant::now());
            let _ = end.send(());
        });
        let c = Channel { next: AtomicI64::new(1), send: Some(send), done: Mutex::new(done), state, deadlines };
        let told = Arc::new(AtomicUsize::new(0));
        let t = told.clone();
        c.state.started(Arc::new(move |_| { t.fetch_add(1, Ordering::Relaxed); }));
        G { c, told, turns, ended }
    }
    fn class(r: &Result<Value>) -> String {
        match r {
            Ok(_) => "ok".into(),
            Err(Error::Lost { reason, timed_out }) => format!("lost(timed_out={timed_out},{})", reason.to_string().replace("the vitest runner host ", "")),
            Err(e) => format!("err({e})"),
        }
    }
    /// Answers every line, `pause` before each answer.
    #[allow(dead_code)]
    fn answers(pause: &str) -> String {
        let reply = encode_line(Message::Reply { id: 77, result: Ok(Value::Null) }).unwrap().replace("77", "'$id'");
        format!(r#"while read -r line; do id=${{line#*'"id":'}}; id=${{id%%[!0-9]*}}; {pause} printf '%s\n' '{}'; done"#, reply.trim_end())
    }
    fn stats(mut v: Vec<u128>) -> String { v.sort(); format!("n={} min={} med={} max={}", v.len(), v[0], v[v.len() / 2], v[v.len() - 1]) }
    fn tally(all: Vec<String>) -> String {
        let mut m = std::collections::BTreeMap::new();
        for a in all { *m.entry(a).or_insert(0) += 1; }
        format!("{m:?}")
    }
    fn many(name: &str, n: usize, script: &str, method: Method, ms: u64, d: Deadlines) {
        let (mut took, mut classes, mut turns, mut told, mut spin) = (vec![], vec![], vec![], vec![], 0f64);
        for _ in 0..n {
            let g = guest(script, d);
            let t0 = Instant::now();
            let r = g.c.submit(method, vec![], ms, false).unwrap().wait();
            took.push(t0.elapsed().as_millis());
            classes.push(class(&r));
            // The loss comes after an answer, or not at all.
            let end = g.ended.recv_timeout(Duration::from_millis(400)).is_ok();
            let n = g.turns.load(Ordering::Relaxed) as u128;
            spin = spin.max(n as f64 / t0.elapsed().as_millis().max(1) as f64);
            turns.push(n);
            told.push(format!("told={} ended={end}", g.told.load(Ordering::Relaxed)));
            drop(g);
        }
        println!("R2PIPE {name}: ms {} | turns {} per_ms={spin:.2} | {} | {}", stats(took), stats(turns), tally(classes), tally(told));
    }
    #[test]
    fn r2_pipe() {
        let d = Deadlines::default();
        let alive = Deadlines { alive_ms: 75, ..d };
        for early in [60, 110, 150, 200, 250, 300, 340, 400, 480] {
            let s = format!("read a; sleep 0.{:03}; sleep 2 & exit 7", 600 - early);
            many(&format!("fixed call of 600, open-pipes exit {early} before"), 6, &s, Method::Environment, 600, d);
        }
        println!("R2PIPE done");
    }
}

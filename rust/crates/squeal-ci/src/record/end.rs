//! A stat signature certifies bytes only when the endpoint child read that
//! same settled file, on a wall clock consistent with the monotonic clock.
use super::*;
use std::collections::HashMap;
use std::time::Duration;
const SETTLED: f64 = 2000.;
pub(super) struct Taken {
    pub recorded: Value,
    pub fields: Option<(Object, Vec<String>, Duration)>,
    pub error: Option<String>,
    pub command_end: Instant,
}
fn difference(before: &Value, after: &Value) -> (Object, Vec<String>) {
    let mut stable = Object::new();
    let mut unstable = vec![];
    for (i, p) in strings(&before["paths"]).into_iter().enumerate() {
        let hash = &before["hashes"][i];
        if hash != &after["hashes"][i] {
            unstable.push(p);
        } else if hash != &before["committed"][i] {
            stable.insert(p, hash.clone());
        }
    }
    (stable, unstable)
}
pub(super) struct StartedAt {
    pub wall: i64,
    pub mono: Instant,
    pub before: Result<Value, String>,
    pub elapsed: Duration,
}
// An unavailable commit allows a separate end read. A failed or timed-out
// child does not: any further checkout read may hang too (018 D20.2).
fn hashing_failure(why: String) -> String {
    if why.starts_with("hashing the checkout ") {
        why
    } else {
        format!("hashing the checkout failed ({why})")
    }
}
impl StartedAt {
    pub fn before(root: &Path, exe: &Path) -> Self {
        let t = Instant::now();
        let before = endpoints::endpoints_before(exe, root);
        Self {
            wall: wall(),
            mono: Instant::now(),
            elapsed: t.elapsed(),
            before,
        }
    }
    pub fn finish(
        self,
        started: &start::Started,
        exe: &Path,
        err: &mut String,
    ) -> Result<Taken, String> {
        let root = &started.root;
        let mut evidence = read_evidence(&started.temp.0.join("evidence"))?;
        evidence.settle_tops(root)?;
        let signed = evidence.signed_paths();
        let t = Instant::now();
        let result = self.before.and_then(|before| {
            endpoints::endpoints_after(exe, root, &before, &signed).map(|after| (before, after))
        });
        let command_end = Instant::now();
        let elapsed = self.elapsed + t.elapsed();
        let (ends, fields, error) = match result {
            Ok((before, after)) => {
                let (stable, unstable) = difference(&before, &after);
                (after, Some((stable, unstable, elapsed)), None)
            }
            Err(why) => {
                let unavailable = why.starts_with("HEAD moved during the command (")
                    || why.starts_with("the checkout has no commit,");
                let why = if unavailable {
                    why
                } else {
                    hashing_failure(why)
                };
                let reads = if signed.is_empty() || !unavailable {
                    Value::Null
                } else {
                    endpoints::hash_in_child(exe, root, &object! {"reads"=>signed}, None)
                        .unwrap_or_else(|e| {
                            say(err, &format!("no end reads: {}", hashing_failure(e)));
                            Value::Null
                        })
                };
                (reads, None, Some(why))
            }
        };
        let index = items(&ends["paths"])
            .iter()
            .enumerate()
            .map(|(i, p)| (text(p), i))
            .collect::<HashMap<_, _>>();
        let to = wall();
        let apart = ((to - self.wall) as f64 - self.mono.elapsed().as_secs_f64() * 1000.).abs();
        if apart > SETTLED {
            say(
                err,
                &format!(
                    "the system clock moved {:.1} s apart from elapsed time during the command, so no file read is certified by its times",
                    apart / 1000.
                ),
            );
        }
        let raw = env::var("SQUEAL_TEST_SETTLED_MS").unwrap_or_default();
        let settled = raw
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|n| !n.is_nan())
            .unwrap_or(SETTLED);
        if settled < SETTLED {
            say(
                err,
                &format!(
                    "SQUEAL_TEST_SETTLED_MS={raw} is set, which is for Squeal's own tests: it takes a file read as unchanged sooner than 2000 ms after the file last changed; unset it in CI"
                ),
            );
        }
        let recorded = evidence.recorded(|p, s| {
            let i = *index.get(p)?;
            let (sig, at) = s.strip_prefix("s:")?.rsplit_once('@')?;
            let at = at.parse::<f64>().ok()?;
            let mut times = sig.split(':').skip(3);
            let m = times.next()?.parse::<f64>().ok()?;
            let c = times.next()?.parse::<f64>().ok()?;
            (apart <= SETTLED
                && at >= self.wall as f64
                && at <= to as f64
                && at - m.max(c) > settled
                && ends["signatures"][i] == sig)
                .then(|| ends["hashes"][i].clone())
        });
        Ok(Taken {
            recorded,
            fields,
            error,
            command_end,
        })
    }
}

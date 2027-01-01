"""PROBE BRANCH ONLY (032-706). keep.py <crates>: how long the decoded results of a worktree stay is a setting. PROBE_UNREAD: seconds without a read.
PROBE_REST: seconds after the turn of an agent has ended, where no hook has read them since."""
import re, sys
d = sys.argv[1] + '/squeal-daemon/src/'
p = d + 'test_news/images.rs'; s = open(p).read()
head, body = s.split('#[derive(Default)]\npub(crate) struct Images', 1)
n = len(re.findall(r'\bUNREAD\b', body)); assert n >= 4, n
body = re.sub(r'\bUNREAD\b', 'unread()', body)
head += '''fn secs(name: &str) -> Option<Duration> {
    let dir = std::path::Path::new("/home/runner/keep-settings");
    let value: f64 = std::fs::read_to_string(dir.join(name)).ok()?.trim().parse().ok()?;
    let _ = std::fs::write(dir.join(format!("seen-{name}")), value.to_string());
    Some(Duration::from_secs_f64(value))
}
fn unread() -> Duration { static S: std::sync::OnceLock<Duration> = std::sync::OnceLock::new(); *S.get_or_init(|| secs("PROBE_UNREAD").unwrap_or(UNREAD)) }
fn rest() -> Option<Duration> { static S: std::sync::OnceLock<Option<Duration>> = std::sync::OnceLock::new(); *S.get_or_init(|| secs("PROBE_REST")) }
static ENDED: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
pub(crate) fn ended(wt: &str) { if rest().is_some() { let mut e = ENDED.lock().unwrap(); e.retain(|(w, _)| w != wt); e.push((wt.to_owned(), Instant::now())); } }

'''
s = head + '#[derive(Default)]\npub(crate) struct Images' + body
a = '        let before = kept(&lines);\n'; assert s.count(a) == 1
s = s.replace(a, a + '''        if let Some(rest) = rest() {
            ENDED.lock().unwrap().retain(|(wt, at)| {
                if at.elapsed() < rest { return true; }
                if let Some(line) = lines.get_mut(wt.as_str()) && line.image.as_ref().is_some_and(|i| i.read <= *at) { line.image = None; }
                false
            });
        }
''')
open(p, 'w').write(s)
p = d + 'test_news/mod.rs'; s = open(p).read(); assert re.search(r'^(pub\S* )?mod images;', s, re.M)
open(p, 'w').write(s + '\npub(crate) fn turn_ended(wt: &str) { images::ended(wt) }\n')
p = d + 'settlement/turn.rs'; s = open(p).read(); a = '            Self::End { idle, at_revision } => {\n'; assert s.count(a) == 1
open(p, 'w').write(s.replace(a, a + '                crate::test_news::turn_ended(&c.key().identity().worktree_id);\n'))

"""PROBE BRANCH ONLY (032-1376). why.py <crates>: what the report of a commit waits for, in ms, written when it is stored."""
import re, sys
d = sys.argv[1] + '/squeal-daemon/src/registration/'
p = d + 'analysis/commit/mod.rs'; s = open(p).read()
i = s.index('    pub(in crate::registration) fn report('); j = s.index('    /// The first comparison of this HEAD can still request', i)
body, n = s[i:j], 0
def mark(m):
    global n; n += 1
    return '{ WHY.set(%d); return Ok(()); }' % n
body = re.sub(r'return Ok\(\(\)\);', mark, body); assert n >= 8, n
body = body.replace('        self.reports.poll(pool)?;\n', '        WHY.set(0); self.reports.poll(pool)?;\n', 1)
tell = """    pub(in crate::registration) fn tell_why(&self, e: &WorktreeEngine) {
        let (env, _) = e.analysis_environment();
        let Ok(Some(head)) = squeal_presence::read_git_head(env.root()) else { return };
        WAITED.with_borrow_mut(|(last, map)| {
            let now = Instant::now();
            let ms = last.replace(now).map_or(0, |at| (now - at).as_micros() as u64);
            let c = e.control();
            if self.reports.seen.as_ref() != Some(&head) {
                let known = e.ledger().head().and_then(|h| h.head.as_ref()) == Some(&head);
                let key = format!("{}at {}{}{}{}{}{}{}", if self.reports.observations.contains(&head) { "staged, " } else if known { "listed, not staged, " } else { "not listed, " }, WHY.get(),
                    if c.ready { "" } else { " not-ready" }, if c.running { " running" } else { "" }, if c.quiet { " quiet" } else { "" }, if self.dirty { " dirty" } else { "" },
                    if self.token.is_some() { " token" } else { "" }, if self.pace.waits { " pace" } else { "" });
                *map.entry(key).or_default() += ms;
            } else if !map.is_empty() {
                use std::io::Write;
                let text: Vec<String> = map.iter().map(|(k, v)| format!("{k}: {}", v / 1000)).collect();
                let all: u64 = map.values().sum();
                map.clear();
                if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open("/home/runner/work/_temp/why.txt") { let _ = writeln!(f, "{} {} ms | {}", &head[..7], all / 1000, text.join(" | ")); }
            }
        });
    }

"""
s = s[:i] + body + tell + s[j:]
s = s.replace('#[derive(Default)]\npub(super) struct Releases', 'type Waited = (Option<Instant>, std::collections::BTreeMap<String, u64>);\nthread_local! { static WHY: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; static WAITED: std::cell::RefCell<Waited> = const { std::cell::RefCell::new((None, std::collections::BTreeMap::new())) }; }\n#[derive(Default)]\npub(super) struct Releases', 1)
assert 'type Waited' in s; open(p, 'w').write(s)
p = d + 'drive.rs'; s = open(p).read(); a = '                analysis.report(&self.pool, j.engine_mut(), false)?;\n'; assert s.count(a) == 1
open(p, 'w').write(s.replace(a, a + '                analysis.tell_why(j.engine());\n'))
for k, l in enumerate(body.split('\n')):
    if 'WHY.set' in l: print(l.strip(), '<-', ' '.join(x.strip() for x in body.split('\n')[max(0, k - 4):k])[-150:])

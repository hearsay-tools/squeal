from pathlib import Path
p=Path('rust/crates/squeal-policy/src/glob_match.rs');s=p.read_text();s=s.replace('use squeal_json::JsString;','use squeal_json::JsString;\nstatic REVIEW_GLOBS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);\nimpl InputMatcher { pub fn review_globs() -> u64 { REVIEW_GLOBS.swap(0, std::sync::atomic::Ordering::Relaxed) } }')
# Count actual automaton evaluations, not paths or cache lookups.
old='fn matches(&self, ';start=s.index(old,s.index('impl Automaton'));pos=s.index('{',start)+1;s=s[:pos]+'\nREVIEW_GLOBS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);'+s[pos:];p.write_text(s)
p=Path('rust/crates/squeal-engine/src/keying/policy.rs');s=p.read_text();old='        let mut runtime = vec![];';assert old in s;s=s.replace(old,'        eprintln!("REVIEW_GLOBS {}", InputMatcher::review_globs());\n'+old);p.write_text(s)

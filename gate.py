from pathlib import Path
import sys
p=Path('rust/crates/squeal-daemon/src/journal/mod.rs');s=p.read_text();before='        if stamp < self.stamp {';assert before in s
s=s.replace(before,'''        let env=self.engine.analysis_environment().0;
        let home=env.root().parent().unwrap();
        let gate=home.join("hold");
        if env.root().ends_with("two") && gate.exists() && restore.as_ref().is_some_and(|r|!r.is_empty()) {
            let start=Instant::now();std::fs::write(home.join("arrived"),"yes")?;
            while gate.exists() && start.elapsed()<Duration::from_secs(8) {std::thread::sleep(Duration::from_millis(2));}
        }
'''+before)
if sys.argv[1]=='head':
 marker='        let changed = self.engine.take_news(&news, restore.as_deref(), imported)?;'
 s=s.replace(marker, marker+'''\n        if env.root().ends_with("two") && home.join("arrived").exists() && matches!(self.engine.pending(),Some((_,squeal_engine::assembly::Write::Kept(..)))) {std::fs::write(home.join("kept"),"yes")?;}''')
p.write_text(s)

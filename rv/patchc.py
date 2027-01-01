# Review probe: one line for each look, on both sides alike.
import sys
from pathlib import Path
r=Path(sys.argv[1])/'rust/crates'; kind=sys.argv[2]
LOG='''
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(env!("RV_LOOKS")) { let _ = f.write_all(line.as_bytes()); }
'''
p=r/'squeal-engine/src/assembly/writer.rs'; s=p.read_text()
a='''        self.listing.set_moving(self.folders_move());
'''; assert s.count(a)==1
s=s.replace(a,a+'        let (rv_at, rv_moving) = (std::time::Instant::now(), self.folders_move());\n')
a='''        let pass = self.looked(pass)?;
        let impact'''; assert s.count(a)==1
s=s.replace(a,'''        rv_log(&format!("LOOK\\t{}\\t{}\\t{}\\t{}\\t{}\\n", self.now, pass.as_ref().map_or_else(|e| format!("{:?}:{}", e.kind(), e.to_string().split(':').next_back().unwrap_or("")), |_| "ok".into()).replace(['\\t', '\\n'], " "), batch.reconcile, rv_moving, rv_at.elapsed().as_micros()));
'''+a)
s+='\nfn rv_log(line: &str) {'+LOG+'}\n'
p.write_text(s)
if kind=='head':
    p=r/'squeal-watch/src/standing.rs'; s=p.read_text()
    a='''        told && !moved.lost && !moved.folders.iter().any(theirs)'''; assert s.count(a)==1
    s=s.replace(a,'''        let yes = told && !moved.lost && !moved.folders.iter().any(theirs);
        if !yes { rv_log(&format!("STOOD more={more} pending={} told={told} lost={} in={:?}\\n", self.feed.pending.len() / 512 * 512, moved.lost, moved.folders.iter().filter(|p| theirs(p)).min())); }
        yes''')
    s+='\nfn rv_log(line: &str) {'+LOG+'}\n'
    p.write_text(s)

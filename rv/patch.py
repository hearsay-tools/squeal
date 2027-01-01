# Review probe: count what the watch answered (head), or make it answer always (mut).
import sys
from pathlib import Path
r=Path(sys.argv[1])/'rust/crates'; kind=sys.argv[2]
t=(Path(__file__).parent/'rv1326.rs').read_text()
if kind!='base':
    t=t.replace('//HEAD ','')
    p=r/'squeal-watch/src/standing.rs'; s=p.read_text()
    s=s.replace('    pub fn standing(&mut self) -> Option<Standing> {','''    pub fn standing(&mut self) -> Option<Standing> {
        let all = self.standing_();
        RV.with(|x| { let mut n = x.get(); n[usize::from(all.is_some())] += 1; x.set(n); });
        all
    }
    fn standing_(&mut self) -> Option<Standing> {''',1)
    s=s.replace('    pub fn stood(&mut self, folders: &HashSet<PathBuf>) -> bool {','''    pub fn stood(&mut self, folders: &HashSet<PathBuf>) -> bool {
        let yes = self.stood_(folders)%s;
        RV.with(|x| { let mut n = x.get(); n[2 + usize::from(!yes)] += 1; x.set(n); });
        yes
    }
    fn stood_(&mut self, folders: &HashSet<PathBuf>) -> bool {'''%(' || true' if kind=='mut' else ''),1)
    s+='\nthread_local! { pub static RV: std::cell::Cell<[u32; 4]> = const { std::cell::Cell::new([0; 4]) }; }\n'
    p.write_text(s)
    p=r/'squeal-watch/src/lib.rs'; s=p.read_text(); assert 'pub use standing::Standing;' in s
    p.write_text(s.replace('pub use standing::Standing;','pub use standing::{RV, Standing};'))
(r/'squeal-engine/tests/rv1326.rs').write_text(t)

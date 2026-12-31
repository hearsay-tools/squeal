#!/bin/sh
# install.sh <rust folder> <commit of the base>: the old keying beside the new one, in a tree with the head
set -eu
R=$(cd "$1" && pwd); E=$R/crates/squeal-engine/src; T=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$E/old_keying"
git archive "$2" rust/crates/squeal-engine/src/keying | tar x --strip-components=5 -C "$E/old_keying"
for K in keying old_keying; do
  cp "$T/dump_index.rs" "$E/$K/index/dump1313.rs"; cp "$T/dump_keying.rs" "$E/$K/dump1313.rs"
  grep -q dump1313 "$E/$K/index.rs" || sed -i 's/^mod first;$/mod first;\n#[cfg(test)]\nmod dump1313;/' "$E/$K/index.rs"
  grep -q dump1313 "$E/$K/mod.rs" || sed -i 's/^mod forget;$/mod forget;\n#[cfg(test)]\nmod dump1313;/' "$E/$K/mod.rs"
done
cp "$T/compare.rs" "$E/compare1313.rs"
python3 - "$E" <<'P'
import re, sys, pathlib
E = pathlib.Path(sys.argv[1])
lib = E / 'lib.rs'; s = lib.read_text()
if 'old_keying' not in s: lib.write_text(s + '\n#[cfg(test)]\n#[allow(dead_code, unused_imports)]\nmod old_keying;\n#[cfg(test)]\nmod compare1313;\n')
paths = E / 'paths.rs'; s = paths.read_text()
if 'resolve_at' not in s: paths.write_text(s.replace('    pub fn resolve(&self', '    #[cfg(test)]\n    pub(crate) fn resolve_at(&self, at: usize) -> Option<&[u8]> {\n        self.names.get(at).map(AsRef::as_ref)\n    }\n\n    pub fn resolve(&self', 1))
for f in (E / 'old_keying').rglob('*.rs'):
    s = re.sub(r'(?<!\w)keying(?=::| \{)', 'old_keying', f.read_text()).replace('in crate::keying', 'in crate::old_keying')
    # The outcomes know only the keys of the new one, and nothing here asks them.
    if f.name == 'index.rs':
        for name in ('selection', 'remote_current', 'current', 'finishing'):
            s = re.sub(r'(?:    ///[^\n]*\n)*    pub(?:\(crate\))? fn ' + name + r'\(.*?\n    }\n', '', s, count=1, flags=re.S)
    s = re.sub(r'#\[cfg\(test\)\]\nmod (tests|differential)(;\n)', '', s)
    f.write_text(s)
P
# Avoid comparing the candidate with itself at changed boundaries outside keying.
python3 - "$R" "$2" <<'PY'
import sys, pathlib, subprocess
crates = pathlib.Path(sys.argv[1]) / 'crates'
e = crates/'squeal-engine/src'
def base(f): return subprocess.check_output(['git','show',sys.argv[2]+':rust/crates/'+f],text=True)
def append(p,s): p.write_text(p.read_text()+'\n'+s+'\n')
leads=base('squeal-engine/src/listing/leads.rs')
append(e/'listing/leads.rs','impl Leads {\n'+leads[leads.index('    pub fn place('):leads.index('    /// Those that git tells')].replace('fn place(', 'fn old_place(')+'}')
f=e/'old_keying/linked.rs'; f.write_text(f.read_text().replace('leads.place(', 'leads.old_place('))
for src,name in [('check_key','key_from_segments'),('walk','walk_view')]:
    p='squeal-keys/src/'+src+'.rs'; s=base(p); start=s.index('pub fn '+name+'<'); end=s.index('\n}',start)+2
    append(crates/p, ('use sha2::{Digest,Sha256};\n' if src=='walk' else '')+s[start:end].replace('fn '+name,'fn old_'+name))
    r=e/'old_keying/reads.rs'; s=r.read_text(); assert name in s; r.write_text(s.replace(name,'old_'+name+' as '+name,1))
PY
cat >> "$E/keying/ids.rs" <<'RS'
#[test]
#[ignore]
fn distribution_review() {
    use std::hash::BuildHasher;
    use std::time::Instant;
    let h=BuildHasherDefault::<Mix>::default();
    for step in [1_u64,16,48,4096,65536,1<<21,1<<28,1<<32,1<<36] {
        let at=Instant::now(); let mut slots=vec![0usize;65536]; let mut tags=[0usize;128]; let mut map=IdMap::default();
        for i in 0..40000 {let v=0x7f12_3456_7000+i*step;let x=h.hash_one(v);slots[x as usize%65536]+=1;tags[(x>>57) as usize]+=1;map.insert(v,i);}
        for i in 0..40000 {assert_eq!(map[&(0x7f12_3456_7000+i*step)],i);}
        println!("MIX {step} {} slots {} max {} tags {:?}",slots.iter().filter(|&&s|s!=0).count(),slots.iter().max().unwrap(),tags.iter().filter(|&&s|s!=0).count(),at.elapsed());
    }
}
RS

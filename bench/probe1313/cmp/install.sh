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

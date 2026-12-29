from pathlib import Path
import shutil
root=Path('.probe')
base=Path('rust/crates/squeal-engine/tests/assembly/discovery')
for name in ['review_b1_two','review_late_two','review_multi_two']:
 shutil.copyfile(root/base/(name+'.rs'),base/(name+'.rs'))
 with Path('rust/crates/squeal-engine/tests/assembly/discovery.rs').open('a') as f:f.write(f'\n#[path = "discovery/{name}.rs"]\nmod {name};\n')
shutil.copyfile(root/'scripts/review-1110/random.rs','rust/crates/squeal-engine/src/assembly/host/facts/tests/review_random.rs')
with Path('rust/crates/squeal-engine/src/assembly/host/facts/tests.rs').open('a') as f:f.write('\nmod review_random;\n')

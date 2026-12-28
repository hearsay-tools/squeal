"""Time the exact candidate comparison expression at 3k/30k listed paths.

The expression is extracted verbatim from the pinned production source. This
isolates the O(n) comparison from export, disk reads, map cloning and the mutex.
The injected Rust test lives only in this disposable runner's working tree.
"""
import os
from pathlib import Path
import subprocess as sp

os.environ['GIT_NO_REPLACE_OBJECTS'] = '1'
proof = Path('rust/crates/squeal-engine/src/assembly/remote/proof.rs').read_text()
begin = proof.index('            listing.members().all(|id| {')
end = proof.index('\n        })', begin)
expression = proof[begin:end].strip()
p = Path('rust/crates/squeal-engine/src/listing/scratch/tests.rs')
original = p.read_text()
test = r'''
#[test]
fn review1108_comparison_cost() {
    use crate::revision::Content;
    use std::str;
    for count in [3000_usize, 30000_usize] {
        let files = (0..count).map(|i| format!("d{:04}/f{i:05}", i / 100)).collect::<Vec<_>>();
        let refs = files.iter().map(String::as_str).collect::<Vec<_>>();
        let t = Tree::new(&format!("review1108-perf-{count}"), "", &refs);
        let listing = &t.listing;
        let ledger = &t.ledger;
        let mut template = squeal_remote::tree::Blobs::new();
        for id in listing.members() {
            if let Content::Present(hash) = ledger.hash(id) {
                template.insert(std::str::from_utf8(ledger.paths().resolve(id).unwrap()).unwrap().to_string(), (hash.to_string(), listing.mode(id)));
            } else {
                panic!("a present fixture member must be hashed");
            }
        }
        let listed = template.len();
        let mut samples = vec![];
        for _ in 0..31 {
            let mut sent = template.clone();
            let start = std::time::Instant::now();
            let equal = EXPRESSION;
            let milliseconds = start.elapsed().as_secs_f64() * 1000.;
            assert!(equal);
            samples.push(milliseconds);
        }
        let raw = samples.clone();
        samples.sort_by(f64::total_cmp);
        println!("PERF1108 requestedFiles={count} listedFiles={listed} samples=31 medianMs={} p95Ms={} maxMs={} rawMs={raw:?}", samples[15], samples[29], samples[30]);
    }
}
'''.replace('EXPRESSION', expression)
try:
    p.write_text(original + test)
    command = ['cargo', 'test', '--locked', '-j', '4', '-p', 'squeal-engine', '--lib', 'review1108_comparison_cost', '--', '--nocapture', '--test-threads=1']
    print('PERF1108_COMMAND', ' '.join(command), flush=True)
    sp.run(command, cwd='rust', timeout=240, check=True)
finally:
    p.write_text(original)

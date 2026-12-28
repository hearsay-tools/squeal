"""Review-only mutation witnesses. Run on exact head on a disposable Linux runner.

Every source is restored, even after timeout. GREEN_GAP means this focused test
cannot distinguish the fault; it is never counted as a mutation killed.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import time

os.environ['GIT_NO_REPLACE_OBJECTS'] = '1'
os.environ['SQUEAL_NODE'] = shutil.which('node') or '/no/node'
engine = Path('rust/crates/squeal-engine')
remote = Path('rust/crates/squeal-remote')
proof = engine / 'src/assembly/remote/proof.rs'
drive = engine / 'src/assembly/drive.rs'
attempt = engine / 'src/assembly/host/attempt.rs'
tree = remote / 'src/tree/mod.rs'
sources = {p: p.read_text() for p in (proof, drive, attempt, tree)}
test = 'edits_between_export_and_first_discovery_reach_the_guest'

# A deterministic export-walk witness: the initial manifest names old bytes,
# while the later Write carries new bytes, then a later Write carries removal.
receipt_test = r'''
#[test]
fn review1108_receipt_follows_later_writes() {
    let root = std::env::temp_dir().join(format!("review1108-writes-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let path: squeal_json::JsString = "data".into();
    std::fs::write(root.join("data"), "old").unwrap();
    let entry = read_entry(&root, &path).unwrap().0;
    let mut manifest = Manifest::default();
    manifest.wire(&entry);
    std::fs::write(root.join("data"), "new").unwrap();
    let writes = export_writes(&root, std::slice::from_ref(&path), std::slice::from_ref(&path), WRITE_BYTES, Some(&mut manifest));
    assert!(!writes.is_empty());
    assert_eq!(manifest.blobs.get("data"), Some(&(tree_blob(b"new"), TreeMode::Plain)), "receipt must name bytes actually carried by the later write");
    std::fs::remove_file(root.join("data")).unwrap();
    let writes = export_writes(&root, std::slice::from_ref(&path), std::slice::from_ref(&path), WRITE_BYTES, Some(&mut manifest));
    assert!(!writes.is_empty());
    assert!(!manifest.blobs.contains_key("data"), "receipt must remove a path deleted by the later write");
    std::fs::remove_dir(&root).unwrap();
}
'''

def restore():
    for path, source in sources.items():
        path.write_text(source)


def run(name, selected=test, unit=False):
    package = 'squeal-remote' if unit else 'squeal-engine'
    command = ['cargo', 'test', '--locked', '-j', '4', '-p', package]
    command += ['--lib'] if unit else ['--test', 'assembly']
    command += [selected, '--', '--nocapture', '--test-threads=1']
    if not unit:
        command += ['--ignored']
    started = time.monotonic()
    print('MUTATION_COMMAND', json.dumps(dict(name=name, command=command)), flush=True)
    try:
        answer = sp.run(command, cwd='rust', timeout=150)
        verdict = 'GREEN_GAP' if answer.returncode == 0 else 'RED_REQUIRES_LOG_INSPECTION'
        print('MUTATION_RESULT', json.dumps(dict(name=name, test=selected, exit=answer.returncode, verdict=verdict, elapsedSeconds=round(time.monotonic()-started, 3))), flush=True)
    except sp.TimeoutExpired:
        print('MUTATION_RESULT', json.dumps(dict(name=name, test=selected, verdict='TIMEOUT_UNVERIFIED')), flush=True)

try:
    run('head-control')
    tree.write_text(sources[tree] + receipt_test)
    run('head-write-control', 'review1108_receipt_follows_later_writes', True)
    restore()

    source = sources[proof]
    begin = source.index('        self.runner.activate(|mut sent| {')
    end = source.index('\n        })', begin) + len('\n        })')
    proof.write_text(source[:begin] + '        self.runner.activate(|_| true)' + source[end:])
    run('comparison-always-true')
    restore()

    assert '}) && sent.is_empty()' in source
    proof.write_text(source.replace('}) && sent.is_empty()', '})'))
    run('one-direction-local-members-only-extra-there-ignored')
    restore()

    old = '.is_some_and(|(blob, mode)| blob == hash && mode == listing.mode(id))'
    assert old in source
    # Consume names present in both maps, but do not require a guest entry for
    # each local member. Only remaining guest entries make the check fail.
    proof.write_text(source.replace(old, '.is_none_or(|_| true)'))
    run('one-direction-guest-members-only-missing-there-ignored')
    restore()

    proof.write_text(source.replace('blob == hash && mode == listing.mode(id)', 'blob == hash'))
    run('mode-omitted')
    restore()

    source = sources[tree]
    begin = source.index('pub(crate) fn export_writes(')
    prefix, suffix = source[:begin], source[begin:]
    old_remove = '''            if let (Some(m), Some(name)) = (manifest.as_mut(), path.as_str()) {
                m.blobs.remove(name);
            }
'''
    old_record = '''        if let Some(m) = manifest.as_mut() {
            m.record(&read.0, &read.1);
        }
'''
    assert old_remove in suffix and old_record in suffix
    suffix = suffix.replace(old_remove, '').replace(old_record, '')
    tree.write_text(prefix + suffix + receipt_test)
    run('writes-since-export-omitted', 'review1108_receipt_follows_later_writes', True)
    restore()

    source = sources[attempt]
    old = 'if matches!(host.activate(listing, ledger), std::task::Poll::Ready(true)) =>'
    assert old in source
    attempt.write_text(source.replace(old, 'if true =>'))
    run('listing-attempt-comparison-omitted')
    restore()

    source = sources[drive]
    old = '''                            if let Host::Routed(h) = &host {
                                h.runner.activate_fresh();
                            }
                            self.hosts.push(host);'''
    assert old in source
    drive.write_text(source.replace(old, '''                            // Mutation: compare every replacement again.
                            self.remote.prepared.insert(part, host);'''))
    run('replacement-not-limited-to-one')
    restore()
finally:
    restore()

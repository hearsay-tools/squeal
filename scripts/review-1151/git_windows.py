"""Focused ea531d6690 checkout comparison windows, no product hooks."""
import json, os, pathlib, shutil, subprocess, sys, tempfile, traceback
import probe as p

CASES = ['unborn-first-commit', 'absent-index-add', 'unreadable-head',
         'detached-head', 'same-commit-branch', 'nested-broken',
         'nested-broken-unborn', 'unchanged-unborn-absent',
         'unchanged-unborn-present', 'unchanged-committed-absent', 'unborn-branch-change']

def git(root, *args, extra=None):
    return subprocess.run(['/usr/bin/git', *args], cwd=root, env=dict(os.environ, GIT_OPTIONAL_LOCKS='0', **(extra or {})), capture_output=True, text=True, check=True).stdout.strip()

def index(root):
    try:
        s=(root/'.git/index').stat()
        return [s.st_dev, s.st_ino, s.st_size, s.st_mtime_ns, s.st_ctime_ns]
    except FileNotFoundError:
        return None

def raw(root):
    return json.loads(p.cmd([sys.executable,str(p.HERE/'read.py'),str(root/'.git/squeal-dev/store.sqlite')], root))

def run(base, case, rep):
    outer=base/f'{case}-{rep}'
    outer.mkdir()
    root=p.fixture(outer,'inner')
    unborn=case in ['unborn-first-commit', 'absent-index-add', 'nested-broken-unborn', 'unchanged-unborn-absent', 'unchanged-unborn-present','unborn-branch-change']
    absent=case in ['unborn-first-commit','absent-index-add','nested-broken-unborn','unchanged-unborn-absent','unchanged-committed-absent','unborn-branch-change']
    original_commit=git(root,'rev-parse','HEAD')
    if unborn:git(root,'symbolic-ref','HEAD','refs/heads/unborn')
    if absent:(root/'.git/index').unlink()
    if case.startswith('nested-broken'):
        git(outer,'init','-q')
        if unborn:
            git(outer,'symbolic-ref','HEAD','refs/heads/unborn')
        else:
            git(outer,'fetch','-q',str(root),original_commit)
            git(outer,'update-ref','refs/heads/outer',original_commit)
            git(outer,'symbolic-ref','HEAD','refs/heads/outer')
    d=p.Driver(root)
    restored=False
    head=(root/'.git/HEAD').read_bytes()
    headmode=(root/'.git/HEAD').stat().st_mode & 0o777
    try:
        before=d.op('settle'); baseline_rows=raw(root)
        assert len(before['files'])==8 and all(f['current'] and not f['fail'] for f in before['files']),before
        p.put(root,'v0.mjs','export default 1;\n// captured ordinary edit\n')
        captured=d.op('confirm')
        assert captured['subset']==1,(case,captured)
        idx_before=index(root)
        if case=='unborn-first-commit':
            git(root,'commit','--allow-empty','-qm','first',extra={'GIT_INDEX_FILE':str(root/'.git/review-alternate-index')})
            assert not (root/'.git/index').exists()
        elif case=='absent-index-add':git(root,'add','v1.mjs')
        elif case=='unreadable-head':
            (root/'.git/HEAD').chmod(0)
            attempt=subprocess.run(['/usr/bin/git','--git-dir=.git','rev-parse','--verify','HEAD'],cwd=root,capture_output=True,text=True)
            assert attempt.returncode != 0,'HEAD still readable: invalid permission fixture'
        elif case=='detached-head':git(root,'update-ref','--no-deref','HEAD',original_commit)
        elif case=='same-commit-branch':
            git(root,'update-ref','refs/heads/same',original_commit)
            git(root,'symbolic-ref','HEAD','refs/heads/same')
        elif case.startswith('nested-broken'):
            (root/'.git/HEAD').write_text('broken\n')
            # Unpinned discovery must genuinely fall back to the matching outer checkout.
            parent_answer=git(root,'rev-parse','--show-toplevel')
            assert pathlib.Path(parent_answer)==outer,(parent_answer,outer)
        elif case=='unborn-branch-change':git(root,'symbolic-ref','HEAD','refs/heads/another')
        idx_after=index(root)
        selected=d.op('snapshot')
        rejecting=case in ['unreadable-head','nested-broken','nested-broken-unborn']
        committed=d.op('try-commit' if rejecting else 'commit')
        retained=raw(root)
        if rejecting:
            assert selected['subset'] is None, selected
            assert 'commit_error' in committed, committed
            # Journal can commit, then report a failed snapshot refresh from the broken checkout.
            # Capture the durable row before asserting its atomic full withdrawal.
            p.emit(kind='git-error-raw',case=case,rep=rep,selected=selected,committed=committed,baseline=baseline_rows,retained=retained)
            assert all(k[3] is None for k in retained['keys']), 'Git error left a retained key'
            assert retained['revision']==baseline_rows['revision']+1, 'revision did not commit atomically'

        withdrawal=sum(k[3] is None for k in retained['keys'])
        expected=8 if rejecting else (1 if case.startswith('unchanged-') or case in ['detached-head','same-commit-branch'] else 8)
        # Restore valid metadata only AFTER reading the committed result.
        if case in ['unreadable-head','nested-broken','nested-broken-unborn']:
            (root/'.git/HEAD').chmod(headmode)
            (root/'.git/HEAD').write_bytes(head)
        restored=True
        if rejecting:
            d.close(kill=True); d=p.Driver(root)
        final=d.op('settle')
        d.close()
        common=root/'.git'
        store=common/'squeal-dev'; saved=common/'review-saved'
        store.rename(saved)
        try:
            c=p.Driver(root)
            try:cold=c.op('settle')
            finally:c.close()
        finally:
            if store.exists():shutil.rmtree(store)
            saved.rename(store)
        wanted=p.keymap(cold)
        retained_differences=[] if rejecting else [k for k in retained['keys'] if k[3] is not None and k[3]!=wanted.get(k[2])]
        final_differences={f:[key,wanted.get(f)] for f,key in p.keymap(final).items() if key!=wanted.get(f)}
        p.emit(kind='git-window',case=case,rep=rep,disposition='full-withdrawal-then-refresh-error' if rejecting else 'committed',baseline=baseline_rows,captured=captured,selected=selected,committed=committed,expected_withdrawn=expected,withdrawn=withdrawal,index_before=idx_before,index_after=idx_after,retained=retained,final=final,cold=cold,retained_differences=retained_differences,final_differences=final_differences)
        assert withdrawal==expected,(case,withdrawal,expected)
        assert not retained_differences,(case,retained_differences)
        assert not final_differences,(case,final_differences)
    finally:
        if not restored:
            (root/'.git/HEAD').chmod(headmode)
            (root/'.git/HEAD').write_bytes(head)
        d.close()

with tempfile.TemporaryDirectory(prefix='review-1151-git-',dir=os.environ['TMPDIR']) as name:
    cases=[case for case in CASES if case in os.environ.get('PROBE_CASES',','.join(CASES)).split(',')]
    for case in cases:
        for rep in range(5):
            try:run(pathlib.Path(name),case,rep)
            except Exception as e:p.emit(kind='error',case=case,rep=rep,error=str(e),trace=traceback.format_exc())
    p.emit(kind='complete',requested=len(cases)*5)
p.LOG.close()

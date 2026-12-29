"""CI-only driver; records failures without replacing source under review."""
import json
import os
from pathlib import Path
import subprocess
import sys
import shutil

assert os.environ.get('GITHUB_ACTIONS') == 'true'
probe=Path('scripts/review-1152.py').resolve()
temp=Path(os.environ['RUNNER_TEMP'])
target=Path(os.environ['CARGO_TARGET_DIR'])

def run(label,args,cwd,timeout=1200,env=None):
    log=temp/('review-'+label+'.log')
    with log.open('w') as f:
        try:
            code=subprocess.run(args,cwd=cwd,env=env,stdout=f,stderr=subprocess.STDOUT,timeout=timeout).returncode
        except subprocess.TimeoutExpired: code=124
    print(json.dumps(dict(command=args,label=label,code=code)),flush=True)
    print(log.read_text() if 'probes' in label else log.read_text()[-25000:],flush=True)
    return code

for label in ['base','head']:
    root=temp/label
    if run(label+'-install',['pnpm','install','--frozen-lockfile'],root): continue
    run(label+'-build',['pnpm','run','build'],root)
    env=dict(os.environ,SQUEAL_NODE=subprocess.check_output(['which','node'],text=True).strip(),SQUEAL_PEER_NODE=os.environ['FLOOR_NODE'])
    (target/'tmp').mkdir(parents=True,exist_ok=True)
    build=run(label+'-compile',['cargo','build','--locked','-j','6','-p','squeal-cli'],root/'rust',2400,env)
    if build: continue
    env['SQUEAL_BIN']=str(target/'debug/squeal')
    run(label+'-probes',[sys.executable,str(probe),str(root),str(target/'debug/squeal'),label],root,3600,env)
    run(label+'-clean',['git','status','--short'],root)
    if label=='head':
        exact=temp/'exact-head-squeal'
        shutil.copy2(target/'debug/squeal',exact)
        mutant=temp/'mutant'
        subprocess.run(['git','worktree','add',str(mutant),'4176aa231108c4a6cbf5c895db9cca949a9e9895'],check=True)
        update=mutant/'rust/crates/squeal-cli/src/update'
        path=update/'mod.rs'
        path.write_text(path.read_text()+'\npub(super) fn review_guard(name: &str) -> bool { std::env::var("REVIEW_GUARD_MUTANT").is_ok_and(|value| value == name) }\n')
        patches={
          'harness.rs': [('if real != plugins && real.starts_with(&plugins) {','if crate::update::review_guard("containment") || (real != plugins && real.starts_with(&plugins)) {')],
          'install/history.rs': [('let original = if entry["installed"] == now.fingerprint().as_str()','let original = if crate::update::review_guard("fingerprint") || entry["installed"] == now.fingerprint().as_str()')],
          'install/settings.rs': [
             ('Link(_) => Err("refusing to replace config symlink".into()),','Link(_) if crate::update::review_guard("settings-link") => Ok(Object::new()),\n        Link(_) => Err("refusing to replace config symlink".into()),'),
             ('if newline {','if newline || crate::update::review_guard("newline") {'),
             ('File(text.into_bytes(), mode)','File(text.into_bytes(), if crate::update::review_guard("mode") { 0o600 } else { mode })'),
             ('if self.pi || tracked {','if (self.pi || tracked) && !crate::update::review_guard("removed") {'),
             ('if found {','if found && !crate::update::review_guard("dedup") {'),
             ('if !pi\n            && !originals.contains_key(path)','if !crate::update::review_guard("secondary") && !pi\n            && !originals.contains_key(path)'),
          ],
          'install.rs': [
             ('if Node::read(&self.path)? != self.before {','if Node::read(&self.path)? != self.before && !crate::update::review_guard("cas") {'),
             ('let done = publish','if let Ok(path) = std::env::var("REVIEW_EDIT_BEFORE_COMMIT") { fs::write(path, b"{\\\"user_new_edit\\\":true}")?; }\n        let done = publish'),
          ],
        }
        for name, edits in patches.items():
            path=update/name
            data=path.read_text()
            for before,after in edits:
                assert before in data,(name,before)
                data=data.replace(before,after,1)
            path.write_text(data)
        if run('mutants-compile',['cargo','build','--locked','-j','6','-p','squeal-cli'],mutant/'rust',1200,env)==0:
            run('head-native-mutations-probes',[sys.executable,str(probe),str(root),str(exact),'head','mutations',str(target/'debug/squeal')],root,600,env)

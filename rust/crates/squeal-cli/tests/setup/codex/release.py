"""Build the two fixed release assets independently of the Rust decoder."""
import base64, gzip, hashlib, json, os, sys
from pathlib import Path

version, case, root = sys.argv[1:]
home = Path(os.environ['HOME'])
entries = ['runtime', 'cli/squeal', 'session-start', 'user-prompt-submit', 'pre-tool-use',
           'post-tool-use', 'stop', 'stop-slow', 'subagent-start', 'subagent-stop',
           'interrupt', 'session-end']
files = {f'dist/{name}.mjs': b'// test' for name in entries}
files['.codex-plugin/plugin.json'] = json.dumps(dict(name='squeal', version=version)).encode()
files['bin/squeal-launcher'] = b'launcher'
files['skills/squeal/SKILL.md'] = b'skill'
mode = lambda path: 0o755 if path == 'bin/squeal-launcher' else 0o644
sha = lambda data: hashlib.sha256(data).hexdigest()
inventory = {p: dict(sha256=sha(files[p]), mode=mode(p)) for p in sorted(files)}
manifest = dict(schema=1, version=version, nodeFloor='22.19.0', files=inventory)
files['runtime.json'] = (json.dumps(manifest, indent=2) + '\n').encode()
if case == 'seed':
    for p, data in files.items():
        path = Path(root) / 'seed' / p
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        path.chmod(mode(p))
    sys.exit()
if case == 'file': files['dist/runtime.mjs'] = b'changed'
if case == 'path': files['../outside'] = b'bad'
records = [dict(path=p, mode=mode(p), data=base64.b64encode(files[p]).decode()) for p in sorted(files)]
if case == 'mode': records[0]['mode'] = 0o755
body = gzip.compress(json.dumps(dict(schema=1, version=version, files=records)).encode())
if case == 'gzip': body = b'bad'
tag = 'squeal--v' + version
name = 'squeal-codex-runtime.json'
(home / 'latest').write_text(json.dumps(dict(tag_name=tag, assets=[dict(name=name),dict(name=name+'.gz')])))
(home / (name+'.gz')).write_bytes(body)
descriptor = dict(schema=1, version=version, releaseTag=tag if case != 'tag' else tag+'0',
                  releaseCommit='b'*40, artifact=name+'.gz', sha256='a'*64 if case == 'digest' else sha(body))
(home / name).write_text(json.dumps(descriptor))

"""Changing a private linked install, with no writes to the workflow install."""
import json
import os
from pathlib import Path
import re
import time
import traceback

from probe import Fixture, OUT, PHASE, ROWS, W, parsed, save, stale_pass


def install(folder, version):
    package = folder / 'review-dep'
    package.mkdir(exist_ok=True)
    (package / 'index.js').write_text(f'export default {version};\n')
    (package / 'package.json').write_text(json.dumps(dict(name='review-dep', version=f'{version}.0.0', type='module', main='index.js')))
    (folder / '.package-lock.json').write_text(json.dumps(dict(packages={'node_modules/review-dep': {'version': f'{version}.0.0'}})))


def setup(side):
    f = Fixture(side)
    shared = f.dir / 'private-install'
    shared.mkdir()
    for child in (W / 'node_modules').iterdir():
        if child.name not in ['.package-lock.json', 'review-dep']:
            (shared / child.name).symlink_to(child, target_is_directory=child.is_dir())
    install(shared, 1)
    (f.root / 'node_modules').unlink()
    (f.root / 'node_modules').symlink_to(shared, target_is_directory=True)
    manifest = json.loads((f.root / 'package.json').read_text())
    manifest.setdefault('dependencies', {})['review-dep'] = '1.0.0'
    (f.root / 'package.json').write_text(json.dumps(manifest))
    for n in range(5):
        p = f.root / f'tests/t{n:02d}.test.mjs'
        body = p.read_text()
        body = "import dep from'review-dep';" + body
        body = body.replace(",value,token};", ",value:value+dep-1,token};")
        body = body.replace('assert.equal(value,0)', 'assert.equal(value+dep-1,0)')
        body = body.replace('expect(value).toBe(0)', 'expect(value+dep-1).toBe(0)')
        p.write_text(body)
    f.git('add', 'tests', 'package.json')
    f.git('commit', '-qm', 'read linked package at module initialization')
    return f, shared


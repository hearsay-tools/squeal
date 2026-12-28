#!/usr/bin/env python3
"""One bounded snapshot of finished GitHub evidence, streaming each raw ZIP."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile

from recount import recount


def api(path):
    return json.loads(subprocess.check_output(['gh', 'api', path], text=True))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--runs', required=True)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    repo = os.environ['GITHUB_REPOSITORY']
    results, receipts = [], []
    for run in json.loads(args.runs):
        info = api(f'repos/{repo}/actions/runs/{run}')
        if info['status'] != 'completed':
            raise RuntimeError(f'run {run} is not completed')
        artifacts = []
        for page in range(1, 10):
            batch = api(f'repos/{repo}/actions/runs/{run}/artifacts?per_page=100&page={page}')['artifacts']
            artifacts.extend(a for a in batch if a['name'].startswith('rounds-'))
            if len(batch) < 100:
                break
        for artifact in artifacts:
            with tempfile.TemporaryDirectory(prefix='raw-recount-') as scratch:
                path = Path(scratch)/'artifact.zip'
                with path.open('wb') as dest:
                    subprocess.run(['gh','api',f"repos/{repo}/actions/artifacts/{artifact['id']}/zip"],
                                   stdout=dest, check=True)
                receipt = dict(run=run, id=artifact['id'], name=artifact['name'],
                    sourceSha=info['head_sha'], size=artifact['size_in_bytes'],
                    zipSha256=hashlib.file_digest(path.open('rb'),'sha256').hexdigest())
                with zipfile.ZipFile(path) as archive:
                    for name in archive.namelist():
                        if name.endswith('source-sha.txt') or name.endswith('binary-sha256.txt'):
                            receipt[Path(name).name] = archive.read(name).decode().strip()
                        if not name.endswith('observations.jsonl'):
                            continue
                        with archive.open(name) as raw:
                            stream = io.TextIOWrapper(raw)
                            record = recount(json.loads(line) for line in stream)
                        record.update(run=run, artifact=artifact['name'], member=name)
                        results.append(record)
                receipts.append(receipt)
                (args.out/'recount.json').write_text(json.dumps(results,indent=2)+'\n')
                (args.out/'receipts.json').write_text(json.dumps(receipts,indent=2)+'\n')
                print(json.dumps(dict(run=run, artifact=artifact['name'], rounds=len(results))),flush=True)


if __name__ == '__main__':
    main()

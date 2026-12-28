#!/usr/bin/env python3
"""Local SSH transport, with timestamps and a bounded slow-start link."""
import json, os, subprocess, sys, threading, time
from pathlib import Path

here = Path(os.environ['HOME'])
there = here / 'there'
there.mkdir(exist_ok=True)
cmd = sys.argv[-1]
def log(**fields):
    with (here / 'wire.jsonl').open('a') as f:
        f.write(json.dumps(dict(at=time.time_ns()//1000000, pid=os.getpid(), **fields))+'\n')
log(event='ssh', command=cmd)
child = subprocess.Popen(['/bin/sh','-c',cmd], cwd=there,
                         env=dict(os.environ, HOME=str(there)),
                         stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                         start_new_session=True)
log(event='child', child=child.pid)
pending = {}
def incoming():
    try:
        for line in sys.stdin.buffer:
            try:
                obj=json.loads(line.split(b'\x01squeal-runner-host ',1)[1])
                method=obj.get('m')
                if method:
                    pending[obj.get('id')]=method
                    log(event='request',method=method)
            except (ValueError, IndexError): pass
            child.stdin.write(line);child.stdin.flush()
    except BrokenPipeError: pass
    finally:
        try: child.stdin.close()
        except BrokenPipeError: pass
threading.Thread(target=incoming, daemon=True).start()
try:
    for line in child.stdout:
        try:
            obj=json.loads(line.split(b'\x01squeal-runner-host ',1)[1])
            method=pending.pop(obj.get('id'),None)
            if method:
                if method=='start':
                    log(event='prepared',method=method)
                    time.sleep(.4)
                log(event='reply',method=method)
        except (ValueError, IndexError): pass
        sys.stdout.buffer.write(line);sys.stdout.buffer.flush()
except BrokenPipeError: pass
sys.exit(child.wait())

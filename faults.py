import sys
from pathlib import Path
kind=sys.argv[1]
path,old,new={
 '1':('src/runners/observe/recorder.cjs','const first = kind === "write" && !(before && (asked(before, abs) || isTold(before, abs)));','const first = kind === "write";'),
 '2':('src/runners/vitest/own-modules.ts','before.at(-1)?.hash === source','before.length > 0'),
 '5':('rust/crates/squeal-engine/src/listing/scratch.rs','let ignored = ignored.contains(p.as_bytes());','let ignored = ignored.contains(p.as_bytes()) || verified;')
}[kind];p=Path(path);s=p.read_text();assert s.count(old)==1;p.write_text(s.replace(old,new))

"""Stable's analysis says when it runs. Of the measurement only."""
from pathlib import Path
import sys
p = Path(sys.argv[1], 'src/core/code/pass/index.ts'); t = p.read_text()
def sub(a, b):
    global t
    assert t.count(a) == 1, a
    t = t.replace(a, b)
sub('import { rmSync } from "node:fs";', 'import { appendFileSync, rmSync } from "node:fs";')
sub('    const step = pace.measure(() =>', '    const probeAt = performance.now();\n    const probeCpu = process.cpuUsage();\n    const step = pace.measure(() =>')
sub('    if (step?.reading !== true && step?.seeding', """    const probeUsed = process.cpuUsage(probeCpu);
    appendFileSync("/home/runner/work/_temp/probe.log", `step ${options.worktreeId} ${performance.now() - probeAt} ${probeUsed.user + probeUsed.system} ${step?.judged ?? 0} ${step?.transitions ?? 0} ${step?.more ?? false}\\n`);
    if (step?.reading !== true && step?.seeding""")
sub('      cache.invalidate();\n      if (closed || soonTimer', '      appendFileSync("/home/runner/work/_temp/probe.log", "soon\\n");\n      cache.invalidate();\n      if (closed || soonTimer')
p.write_text(t)

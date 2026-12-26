import { spawnSync } from 'node:child_process';
process.exitCode = spawnSync("<native>/current/bin/squeal", ['hook','codex','<event>'], {stdio:'inherit'}).status ?? 1;

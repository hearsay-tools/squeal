// Throwaway probe: what a caller sees when child_process.spawn's `timeout` option kills a child
// that has printed nothing yet. Run: node spawn-timeout.mjs
import { spawn } from 'node:child_process';
const started = Date.now();
const child = spawn('sleep', ['5'], { stdio: ['ignore', 'pipe', 'pipe'], timeout: 300 });
let out = '';
child.stdout.on('data', d => { out += d; });
child.on('close', (code, signal) => console.log(JSON.stringify({ node: process.version, code, signal, codeOrOne: code ?? 1, out, ms: Date.now() - started })));

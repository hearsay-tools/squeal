from pathlib import Path

def patch(path, before, after):
 p=Path(path); source=p.read_text(); assert source.count(before)==1, (p,before);p.write_text(source.replace(before,after))

# Use the shipped CLI, not an import of the implementation under test. Keep sync return for sync callers.
signature='export function main(argv: readonly string[], io: CliIo): number | Promise<number> {'
patch('src/cli/main.ts', signature,signature+'''
  if (process.env.SQUEAL_BIN) {
    const env = {...process.env,...io.env};
    if (io.now) env.SQUEAL_TEST_NOW_MS = String(io.now());
    // Fixtures that replace the harness PATH still need the same git and node that the parent used.
    if (env.PATH !== process.env.PATH) env.PATH = `${env.PATH ?? ''}:${process.env.PROBE_TOOLS}`;
    const p = process.getBuiltinModule('child_process').spawnSync(process.env.SQUEAL_BIN, argv, {
      cwd: io.cwd, env, encoding:'utf8', input:'', timeout:45000, maxBuffer:16*1024*1024,
    });
    if (p.error) throw p.error;
    process.getBuiltinModule('fs').appendFileSync(process.env.PROBE_LOG, JSON.stringify([argv,p.status,p.stdout.slice(0,3500),p.stderr.slice(0,1500)])+'\\n');
    io.stdout(p.stdout); io.stderr(p.stderr);
    if (p.status === null) throw new Error(`child exited with ${p.signal}`);
    return p.status;
  }
''')
patch('src/cli/ci.ts','  const [sub, ...rest] = args;', '''  if (process.env.SQUEAL_BIN) {
    if (Object.keys(deps).length) throw new Error('injected dependencies');
    return (await import('./main.js')).main(['ci', ...args], io);
  }
  const [sub, ...rest] = args;''')
patch('test/cli/ci-usage.test.ts','spawnSync(process.execPath, [...flags, ...args]', 'spawnSync(process.env.SQUEAL_BIN, args')

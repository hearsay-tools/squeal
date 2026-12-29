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
patch('test/cli/codex.test.ts','''        process.execPath,
        [
          "--disable-warning=ExperimentalWarning",
          "--import",
          TSX,
          join(REPO_ROOT, "src/cli/index.ts"),''','''        process.env.SQUEAL_BIN,
        [''')
patch('test/daemon/helpers.ts','  const dir = testBuildDir(expect.getState().testPath, runDir ?? undefined);', '''  if (process.env.SQUEAL_BIN) return { cli:process.env.SQUEAL_BIN, cleanup(){} };
  const dir = testBuildDir(expect.getState().testPath, runDir ?? undefined);''')
# Wait for the public snapshot rather than the old per-worktree ping transport.
patch('test/daemon/helpers.ts', '  try {\n    return await waitFor(', '''  if (process.env.SQUEAL_BIN) {
    return await waitFor(() => {
      const p=process.getBuiltinModule('child_process').spawnSync(process.env.SQUEAL_BIN,['status','--json'],{cwd:repo.root,env:repo.env,encoding:'utf8',timeout:5000});
      try { const s=JSON.parse(p.stdout); if (s.available && s.daemon?.state==='alive' && s.testFilesListed!==false) return s.daemon; } catch {}
      if (spawned?.child.exitCode != null) throw new Error(spawned.stderr());
      return null;
    },30000,'public status ready');
  }
  try {
    return await waitFor(''')
patch('test/e2e/harness.ts', '      const ping = await this.ping(root);', '''      if (process.env.SQUEAL_BIN) {
        const s=await this.status(root).catch(()=>null);
        return s?.daemon?.state==='alive' && s.testFilesListed!==false ? s.daemon : null;
      }
      const ping = await this.ping(root);''')
patch('test/harness/bundle-helpers.ts','  return runTimed(process.execPath, args, stdin, env, cwd);','''  if (args[1]?.endsWith('/cli/squeal.mjs')) return runTimed(process.env.SQUEAL_BIN,args.slice(2),stdin,env,cwd);
  if (process.env.PROBE_TARGET==='R' && args[1]?.endsWith('.mjs')) return runTimed(process.env.SQUEAL_BIN,['hook','claude-code',args[1].split('/').pop().slice(0,-4)],stdin,env,cwd);
  return runTimed(process.execPath, args, stdin, env, cwd);''')
patch('test/e2e/plugins.ts','codexCommand(copy, CODEX_EVENT[hook]), JSON.stringify(input)', '''process.env.PROBE_TARGET==='R' ? `${process.env.SQUEAL_BIN} hook codex ${hook==='post-tool-batch'?'post-tool-use':hook}` : codexCommand(copy, CODEX_EVENT[hook]), JSON.stringify(input)''')
patch('test/e2e/antigravity-plugin.ts','antigravityCommand(copy, event, index), JSON.stringify(payload)', '''process.env.PROBE_TARGET==='R' ? `${process.env.SQUEAL_BIN} hook antigravity ${event==='PreInvocation'?'pre-invocation':hook}` : antigravityCommand(copy, event, index), JSON.stringify(payload)''')
# Preserve public output for diagnostics, without changing assertions.
needle='  return { child, exited, stdout: () => out, stderr: () => err };'
patch('test/daemon/helpers.ts',needle,'''  void exited.then(x => process.getBuiltinModule('fs').appendFileSync(process.env.PROBE_LOG, JSON.stringify([args,x.code,out.slice(0,3500),err.slice(0,1500)])+'\\n'));
'''+needle)
needle='    const json = run.stdout === "" ? null : (JSON.parse(run.stdout) as HookJson);'
patch('test/e2e/harness.ts',needle,'''    process.getBuiltinModule('fs').appendFileSync(process.env.PROBE_LOG, JSON.stringify([[this.kind.name,name],run.code,run.stdout.slice(0,2000),run.stderr.slice(0,500)])+'\\n');
'''+needle)
needle='    if (!status.available) throw new Error(`status unavailable: ${status.message}`);'
patch('test/e2e/harness.ts',needle,needle+'''
    const record = JSON.stringify([this.kind.name, status.revision, status.daemon?.state,status.holds,status.counts,status.knownFailures?.length,status.outstanding]);
    if(this.lastRecord!==record){
      process.getBuiltinModule('fs').appendFileSync(process.env.PROBE_LOG,JSON.stringify([['status','--json'],run.code,record,run.stderr.slice(0,500)])+'\\n'); this.lastRecord=record;
    }''')
# Two wait fixtures schedule their test's next writer on this same event loop.
needle="    const p = process.getBuiltinModule('child_process').spawnSync(process.env.SQUEAL_BIN, argv, {"
patch('src/cli/main.ts',needle,'''    if(process.env.PROBE_ASYNC==='1') return new Promise((resolve,reject) => {
      const p=process.getBuiltinModule('child_process').execFile(process.env.SQUEAL_BIN,argv,{
        cwd:io.cwd,env,encoding:'utf8',timeout:45000,maxBuffer:16*1024*1024,
      },(error,stdout,stderr)=>{
        if(error && typeof error.code!=='number'){reject(error);return;}
        const code=error?.code ?? 0;
        process.getBuiltinModule('fs').appendFileSync(process.env.PROBE_LOG, JSON.stringify([argv,code,stdout.slice(0,3500),stderr.slice(0,1500)])+'\\n');
        io.stdout(stdout); io.stderr(stderr); resolve(code);
      });
      p.stdin.end();
    });
'''+needle)

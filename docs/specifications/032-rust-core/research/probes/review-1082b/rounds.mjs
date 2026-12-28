// Review 032-1082 (second reviewer): counted rounds A, B and the fault cases.
// node rounds.mjs <built> <version> <mode: a|b|fault:<names>|live:<name>> <seed> <rounds> <out>
// Only on a disposable GitHub runner.
import { spawnSync, spawn } from 'node:child_process';
import { appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync, chmodSync, utimesSync, statSync, renameSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { inflateRawSync } from 'node:zlib';
import { DatabaseSync } from 'node:sqlite';
import { FEATURES, build, changeOf, drawable, put } from './fixture.mjs';
if (process.env.GITHUB_ACTIONS !== 'true') throw new Error('GitHub runner only');
const [builtArg, version, mode, seedArg, countArg, outArg] = process.argv.slice(2);
const built = resolve(builtArg), out = resolve(outArg), seed = Number(seedArg), count = Number(countArg);
const end = Date.now() + Number(process.env.MINUTES ?? 8) * 60000;
const commit = readFileSync(join(built, 'source-commit.txt'), 'utf8').trim();
const isHead = !commit.startsWith('859935cb75');
/** `live:<name>`: mode `a` whose live change is always of this feature. */
const liveOnly = mode.startsWith('live:') ? mode.slice(5) : '';
const faults = ['b','source','timeout'].includes(mode) ? ["classPlugin"] : mode.startsWith('fault:') ? mode.slice(6).split(',') : [];
mkdirSync(out, { recursive: true });
const root = join(process.env.RUNNER_TEMP, `r-${process.pid}`);
for (const p of ['', 'home', 'tmp', 'run', 'state', 'cache']) mkdirSync(join(root, p), { mode: 0o700 });
const env = { PATH: process.env.PATH, HOME: join(root, 'home'), TMPDIR: join(root, 'tmp'), XDG_RUNTIME_DIR: join(root, 'run'),
  XDG_STATE_HOME: join(root, 'state'), XDG_CACHE_HOME: join(root, 'cache'), GIT_CONFIG_NOSYSTEM: '1', GIT_NO_REPLACE_OBJECTS: '1', CI: 'true',
  SQUEAL_RUNNER_HOST: join(built, 'plugins/claude-code/dist/cli/squeal.mjs') };
let state = seed * 7919 + 17;
const random = () => { state = (state + 0x6d2b79f5) | 0; let t = Math.imul(state ^ (state >>> 15), 1 | state); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const pick = list => list[Math.floor(random() * list.length)];
const sleep = ms => new Promise(r => setTimeout(r, ms));
function run(bin, args, cwd, ok = true) {
  const r = spawnSync(bin, args, { cwd, env, encoding: 'utf8', timeout: 90000, maxBuffer: 64 << 20 });
  if (ok && r.status !== 0) throw new Error(`${bin} ${args.join(' ')}: ${r.status} ${r.signal}\n${r.stdout}\n${r.stderr}`);
  return r;
}
const git = (cwd, ...args) => run('git', ['-c', 'user.name=Review', '-c', 'user.email=review@example.invalid', '-c', 'commit.gpgsign=false', ...args], cwd).stdout.trim();
const squeal = (cwd, ...args) => run(join(built, 'squeal'), args, cwd, false);
let TESTS;
const storeOf = common => join(common, 'squeal');
/** One answer for each test file, whose own check fails alone where it cannot be loaded. */
function byFile(rows) {
  const files = new Map();
  for (const r of rows) { const l = files.get(r.path) ?? []; files.set(r.path, l); l.push(r); }
  return [...files].map(([path, all]) => {
    const now = all.filter(r => r.validity === 'current' && !r.pending_phase && r.outcome !== 'unknown');
    if (now.some(r => r.outcome === 'fail') || now.length === all.length) return { path, outcome: now.some(r => r.outcome === 'fail') ? 'fail' : 'pass', validity: 'current', pending_phase: null };
    return all.find(r => !now.includes(r));
  });
}
function snapshot(cwd, common) {
  const path = join(storeOf(common), 'store.sqlite');
  if (!existsSync(path)) return null;
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    db.exec('PRAGMA busy_timeout=2000');
    const wt = db.prepare('SELECT id FROM worktrees WHERE root=?').get(cwd);
    if (!wt) return null;
    return { id: wt.id,
      files: db.prepare(`SELECT k.path,p.paths,t.closure_paths FROM test_file_keys k
        LEFT JOIN test_file_closure_paths p ON p.worktree_id=k.worktree_id AND p.project=k.project AND p.path=k.path AND p.key=k.key
        LEFT JOIN test_files t ON t.project=k.project AND t.path=k.path AND (t.updated_by=k.worktree_id OR EXISTS (SELECT 1 FROM test_file_keys j WHERE j.worktree_id=t.updated_by AND j.project=k.project AND j.path=k.path AND j.key=k.key))
        WHERE k.worktree_id=? ORDER BY k.path`).all(wt.id).map(r=>({path:r.path,closure_paths:r.paths?inflateRawSync(r.paths).toString():r.closure_paths})).filter(r=>r.closure_paths),
      keys: db.prepare('SELECT path,key,pending FROM test_file_keys WHERE worktree_id=? ORDER BY path').all(wt.id),
      states: byFile(db.prepare("SELECT c.test_path AS path,s.outcome,s.validity,s.pending_phase FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? ORDER BY c.test_path").all(wt.id)) };
  } catch (e) { return { error: String(e), keys: [], states: [], files: [] }; } finally { db.close(); }
}
const ready = s => s?.keys.length === TESTS && s.keys.every(k => k.key && !k.pending) && s.states.length === TESTS && s.states.every(x => x.validity === 'current' && !x.pending_phase && x.outcome !== 'unknown');
/** The same answer for `quiet` ms. */
async function settled(cwd, common, label, quiet = 450, most = 32000) {
  const until = Date.now() + most;
  let last = '', since = 0, s;
  while (Date.now() < until) {
    s = snapshot(cwd, common);
    const now = ready(s) ? JSON.stringify([s.keys, s.states]) : '';
    if (now === '' || now !== last) { last = now; since = Date.now(); }
    else if (Date.now() - since >= quiet) return s;
    await sleep(100);
  }
  const left = { keys: s?.keys.length, noKey: s?.keys.filter(k => !k.key || k.pending).length, states: s?.states.length, notCurrent: s?.states.filter(x => x.validity !== 'current' || x.pending_phase).slice(0, 5) };
  throw new Error(`not settled: ${label}: ${JSON.stringify(left)}`);
}
function log(common, id) {
  const path = join(storeOf(common), 'logs', `daemon-${id}.log`);
  return existsSync(path) ? readFileSync(path, 'utf8') : '';
}
const taken = text => [...text.matchAll(/walks of test files: (\d+) taken over from other worktrees, (\d+) refused, (\d+) always made here; (\d+) made here/g)].map(m => m.slice(1).map(Number));
const storedLines = text => [...text.matchAll(/walks of test files: (\d+) of (\d+) stored/g)].map(m => m.slice(1).map(Number));
/** In the background, so that several can go at once. */
function plain(cwd, label) {
  const report = join(root, `${label}.json`);
  return new Promise((done, fail) => {
    const p = spawn('node', ['node_modules/vitest/vitest.mjs', 'run', '--reporter=json', `--outputFile=${report}`], { cwd, env, stdio: 'ignore' });
    p.on('error', fail);
    p.on('exit', () => { try {
      const d = JSON.parse(readFileSync(report, 'utf8'));
      if (d.testResults.length !== TESTS) return fail(new Error(`plain Vitest saw ${d.testResults.length} files`));
      done(new Map(d.testResults.map(f => [relative(cwd, f.name), f.status === 'passed' ? 'pass' : 'fail'])));
    } catch (e) { fail(e); } });
  });
}
/** What Squeal calls current against what plain Vitest says. */
const wrong = (s, truth) => s.states.filter(x => x.outcome !== truth.get(x.path)).map(x => `${x.path} ${x.outcome} is ${truth.get(x.path)}`);
const total = {};
const add = (k, n = 1) => { total[k] = (total[k] ?? 0) + n; };
const note = row => { appendFileSync(join(out, 'rounds.jsonl'), JSON.stringify(row) + '\n'); };
const featureOf = path => path.split('/').pop().split('-')[1];
const count_ = list => { const c = {}; for (const x of list) c[x] = (c[x] ?? 0) + 1; return c; };

// ---- worktree 1
// A test added from another branch. That branch walked it and it failed.
// A sibling cannot reuse the failure. Does a short listing save the new run?
const redPath='tests/red.test.ts';
const redTest=`import {test,expect} from 'vitest'; test('red',()=>expect(0).toBe(1));`;
async function partial(k){
  const w=await tree(), row=active={round:k,kind:'partial',drawn:[]};
  rmSync(join(w,redPath));
  const at=Date.now();row.start=squeal(w,'start').status;
  await observe(w,row,at); TESTS--;
  try {await settled(w,common,'without');} finally {TESTS++;}
  row.add=Date.now()-at;put(w,redPath,redTest);
  await sleep(2500);sample(w,row,at,snapshot(w,common));
  row.wait=squeal(w,'status','--wait','12000',redPath);
  delete row.wait.output;
  const s=snapshot(w,common);evidence(row,s.id);sample(w,row,at,s);
  row.red=s.states.find(x=>x.path===redPath);row.key=s.keys.find(x=>x.path===redPath);
  row.wrongNow=row.red?.outcome==='fail'&&row.red.validity==='current'?[]:['no failure'];row.wrongAfter=[];row.freshWrong=[];row.compare={keys:[],inputs:[],inputRows:0};
  drop(w);return row;
}

const one = join(root, 'one'); mkdirSync(one);
git(one, 'init', '-q');
TESTS = build(one, version, { faults, per:['a','b','source','timeout'].includes(mode)?1:mode==='partial'?9:7, projects: mode==='a' && seed%4===3 }).tests;
if(['b','source','timeout'].includes(mode))gate(one);
if(mode==='partial'){put(one,redPath,redTest);TESTS++;}
run('pnpm', ['install'], one);
git(one, 'add', '-A'); git(one, 'commit', '-qm', 'fixture');
const common = join(one, '.git');
const summary = { commit, version, mode, seed, tests: TESTS, projects: mode==='a' && seed%4===3, status: 'not completed', total };
let serial = 0, active;
async function tree(name = `w${serial++}`) {
  const w = join(root, name);
  git(one, 'worktree', 'add', '-q', '--detach', w, 'HEAD');
  run('pnpm', ['install', '--offline', '--frozen-lockfile'], w);
  return w;
}
/** The same content in a clone of its own, which has no walks of others. */
async function alone(w, name) {
  const f = join(root, name);
  run('cp', ['-a', w, f], root); rmSync(join(f, '.git'), { recursive: true, force: true });
  git(f, 'init', '-q'); git(f, 'add', '-A'); git(f, 'commit', '-qm', 'same');
  squeal(f, 'start');
  try { return await settled(f, join(f, '.git'), 'fresh'); }
  finally { squeal(f, 'stop'); if (!process.env.KEEP) rmSync(f, { recursive: true, force: true }); }
}
function compare(here, fresh) {
  const keys = new Map(fresh.keys.map(k => [k.path, k.key])), paths = new Map(fresh.files.map(f => [f.path, f.closure_paths]));
  const sorted = t => JSON.stringify(JSON.parse(t).sort());
  return { keys: here.keys.filter(k => k.key !== keys.get(k.path)).map(k => k.path),
    inputs: here.files.filter(f => paths.has(f.path) && sorted(f.closure_paths) !== sorted(paths.get(f.path))).map(f => f.path), inputRows: here.files.filter(f=>paths.has(f.path)).length };
}
function drop(w) { squeal(w, 'stop'); try { git(one, 'worktree', 'remove', '--force', w); } catch { rmSync(w, { recursive: true, force: true }); git(one, 'worktree', 'prune'); } }
function draw(n) {
  const all = drawable(faults), got = [];
  while (got.length < Math.min(n, faults.length || n)) { const d = pick(all); if (!got.some(g => g.feature === d.feature) && d.feature !== liveOnly) got.push(d); }
  return got;
}
/** Settles, and gives a difference from plain Vitest more time before it counts. */
async function judge(w, truth, label) {
  let s = await settled(w, common, label), bad = wrong(s, truth);
  for (let i = 0; bad.length && i < 8; i++) { await sleep(1000); s = await settled(w, common, label); bad = wrong(s, truth); }
  return { s, bad };
}
/** The clone's daemon: no command of ours runs at the same time, and the lone clones have ended theirs. */
const daemon = () => {
  const own = run('pgrep', ['-f', `^${built}/squeal( |$)`], root, false).stdout.split('\n').filter(Boolean).map(Number);
  return own[0] ?? 0;
};
const walks = join(storeOf(common), 'walks');

const confirmed = text => [...text.matchAll(/all confirmed here ([.\d]+) s .*?: (\d+) the same, (\d+) not/g)].map(m=>m.slice(1).map(Number));
function hook(w,row,at,begin=false) {
  const entry=begin?'session-start':'post-tool-batch';
  const input=JSON.stringify({cwd:w,session_id:`review-${seed}-${row.round}`,hook_event_name:begin?'SessionStart':'PostToolBatch',source:'startup',tool_calls:[{tool_name:'Read'}]});
  const r=spawnSync(join(built,'squeal'),['hook','claude-code',entry],{cwd:w,env,input,encoding:'utf8',timeout:8000});
  const text=(r.stdout+r.stderr).replaceAll('\\n','\n');
  (row.hooks??=[]).push({entry,ms:Date.now()-at,code:r.status,text});
}
async function told(w,row,at,truth) {
  row.wrongFirst=[...new Set(row.samples.flatMap(s=>s.current).filter(p=>truth.get(p)==='fail'))];
  for(let i=0;i<3;i++){hook(w,row,at);if(i<2&&row.wrongFirst.length)await sleep(250);}
  row.told=row.wrongFirst.map(path=>[path,row.hooks.flatMap(h=>h.text.split('\n')).filter(l=>l.includes('FAIL  ')&&l.includes(path)).length]);
}

function evidence(row, id) {
  const text = log(common,id);
  row.id=id; row.taken=taken(text); row.confirmed=confirmed(text);
  row.borrowed=row.taken.reduce((a,t)=>a+t[0],0);
  row.corrected=row.confirmed.reduce((a,t)=>a+t[2],0);
  row.valid=!isHead||row.borrowed>0;
  row.open=text.lastIndexOf('taken over from other worktrees')>text.lastIndexOf('all confirmed here') && row.taken.at(-1)?.[0]>0;
}
function sample(w,row,at,s) {
  const start=Date.now()-at;
  const result=squeal(w,'status');
  const text=result.stdout+result.stderr;
  const now={start,end:Date.now()-at,code:result.status,current:s.states.filter(x=>x.validity==='current'&&!x.pending_phase&&x.outcome==='pass').map(x=>x.path),text};
  (row.samples??=[]).push(now);
}
async function observe(w,row,at) {
  const until=at+30000; let s, first, last;
  while (Date.now()<until) {
    s=snapshot(w,common);
    if(s?.id){
      evidence(row,s.id);
      if(s.states.length && (!first || last!==row.open || Date.now()-at-row.samples.at(-1).end>=100)){
        first??=s; last=row.open; sample(w,row,at,s);
      }
      if(first&&!row.open&&(!isHead||row.taken.length||ready(s))) break;
    }
    await sleep(15);
  }
  row.observeMs=Date.now()-at;row.observeOpen=row.open;
  return first??s;
}

async function roundA(k) {
  const row = { round: k, value: k % 2 }, w = await tree();
  active=row; row.drawn = faults.length ? draw(faults.length) : draw(1 + Math.floor(random() * 3));
  for (const d of row.drawn) changeOf(d).make(w, row.value);
  const flips = row.drawn.map(d => changeOf(d));
  const at=Date.now(); const start = squeal(w, 'start'); if (start.status) row.start = start.stderr; hook(w,row,at,true);
  const early = await observe(w,row,at); await settled(w,common,'taking');
  sample(w,row,at,snapshot(w,common));
  const freshOf = alone(w, `${relative(root, w)}-f`);
  const fresh = await freshOf;
  const truth = await plain(w, 'before');
  const first = await judge(w, truth, 'first');
  evidence(row,first.s.id); sample(w,row,at,first.s);
  await told(w,row,at,truth); row.compare = compare(first.s, fresh); row.earlyKeys = compare(early, fresh).keys.length;
  row.wrongNow = first.bad; row.freshWrong = wrong(fresh, truth);
  // A change of another feature, while the runner here has transformed next to nothing.
  const others = drawable([]).filter(d=>d.feature!=='env').filter(d => liveOnly ? d.feature === liveOnly : !row.drawn.some(g => g.feature === d.feature));
  row.live = pick(others); changeOf(row.live).make(w, 0);
  row.liveWait = squeal(w, 'status', '--wait', '60000', changeOf(row.live).at).status;
  const between = await plain(w, 'live'); row.wrongLive = (await judge(w, between, 'live')).bad;
  row.liveTaken = taken(log(common, first.s.id));
  row.liveMoved = [...between].filter(([p, o]) => truth.get(p) !== o).length;
  for (const f of flips) put(w, f.at, f.text(1 - row.value));
  const wait = squeal(w, 'status', '--wait', '60000', ...flips.map(f => f.at)); row.wait = wait.status;
  const after = await plain(w, 'after');
  const last = await judge(w, after, 'after');
  row.moved = [...after].filter(([p, o]) => between.get(p) !== o).length;
  row.wrongAfter = last.bad;
  drop(w);
  return row;
}

// A real Vite resolution in the classPlugin fault. Wait on a file excluded from
// the project until the driver has seen both the runner and the first answer.
function gate(one){
  const config=join(one,'vitest.config.ts');
  writeFileSync(config,readFileSync(config,'utf8').replace('plugins: [new Routes()],','').replace('export default defineConfig({', `
import {writeFileSync} from 'node:fs';
export default defineConfig({
  plugins:[{name:'observe',configResolved(c){
    const alias=c.plugins.find(p=>p.name==='alias'), old=alias.resolveId, next=old?.handler??old;
    alias.resolveId=async function(id,...rest){
      if(id==='routed' && existsSync(at('node_modules/.pause'))){
        writeFileSync(at('node_modules/.walking'),String(process.pid));
        while(existsSync(at('node_modules/.pause'))) await new Promise(done=>setTimeout(done,15));
      }
      if(id==='routed')return new Routes().resolveId(id);
      return next?.call(this,id,...rest);
    };
  }}],`));
}
const KINDS=['edit','kill','branch','stop','pair','unloadable','runner','hang','named','all'];
async function roundB(k){
  const kind=mode!=='b'?mode:KINDS[(k+seed)%KINDS.length], d=drawable(faults)[0], f=changeOf(d);
  const w=await tree(), row={round:k,kind,drawn:[d],at:Math.floor(random()*450)};
  active=row; const sibling=kind==='pair'?await tree():null;
  const prepare=(x,v)=>{
    put(x,'conf/route.txt','src/cp/b.ts');
    const data=kind==='source'?"import {value as n} from '../idx/index'; export const value = n - 1;\n":f.text(v);
    put(x,f.at,data+`// ${seed} ${k} ${x===w}\n`);
    put(x,'node_modules/.pause','1');
  };
  prepare(w,kind==='edit'?1:0);
  if(sibling)prepare(sibling,0);
  if(kind==='branch'){
    git(w,'checkout','-qb','from'+k);git(w,'add','-A');git(w,'commit','-qm','from');
    git(w,'checkout','-qb','to'+k);put(w,'src/near/pick.ts','export const value = 0;\n');git(w,'add','-A');git(w,'commit','-qm','to');git(w,'checkout','-q','from'+k);
  }
  const start=Date.now(); row.start=squeal(w,'start').status; hook(w,row,start,true);
  if(sibling)row.peerStart=squeal(sibling,'start').status;
  const walking=x=>join(x,'node_modules/.walking'),release=x=>rmSync(join(x,'node_modules/.pause'),{force:true});
  const until=Date.now()+10000;
  while(Date.now()<until&&(!existsSync(walking(w))||sibling&&!existsSync(walking(sibling))||isHead&&!snapshot(w,common)?.states.length))await sleep(20);
  await sleep(row.at);
  const s=snapshot(w,common); if(!s?.id||!existsSync(walking(w)))throw Error('gate not reached');
  sample(w,row,start,s); evidence(row,s.id); row.gated=row.open;
  row.initial=row.samples[0].current.filter(x=>x.includes('-classPlugin-'));
  row.runner=Number(readFileSync(walking(w),'utf8'));
  let requested;
  if(kind==='edit')prepare(w,0);
  if(kind==='kill'){row.pid=daemon();if(!row.pid)throw Error('no daemon');process.kill(row.pid,'SIGKILL');await sleep(300);}
  if(kind==='branch')git(w,'checkout','-q','to'+k);
  if(kind==='runner')process.kill(row.runner,'SIGKILL');
  if(kind==='stop')row.stop=squeal(w,'stop').status;
  if(kind==='unloadable')put(w,f.at,'export const value = ;\n');
  if(kind==='hang'){process.kill(row.runner,'SIGSTOP');await sleep(1800+row.at);process.kill(row.runner,'SIGCONT');}
  if(kind==='named'||kind==='all'||kind==='source'){
    const target=readdirSync(join(w,'tests')).find(n=>n.includes('-classPlugin-'));
    const args=kind==='source'?['tests','src/idx/index.ts']:kind==='named'?['tests',`tests/${target}`]:['--all'];
    requested=new Promise(resolve=>{const p=spawn(join(built,'squeal'),['run',...args,'--wait','20000'],{cwd:w,env});let text='';for(const stream of [p.stdout,p.stderr])stream.on('data',b=>text+=b);p.on('close',code=>resolve({code,text,end:Date.now()-start}));});
    await sleep(kind==='source'?1800:350);
  }
  if(kind==='timeout'){
    const deadline=Date.now()+260000;
    while(Date.now()<deadline && existsSync(`/proc/${row.runner}`))await sleep(200);
    row.runnerLeft=!existsSync(`/proc/${row.runner}`);sample(w,row,start,snapshot(w,common));
  }
  row.release=Date.now()-start;release(w);if(sibling)release(sibling);
  if(kind==='kill'||kind==='stop')row.restart=squeal(w,'start').status;
  if(requested)row.run=await requested;
  const now=Date.now();await observe(w,row,start);row.postMs=Date.now()-now;
  const fresh=await alone(w,`f${k}`),truth=await plain(w,'b');
  const first=await judge(w,truth,kind); evidence(row,s.id);
  row.compare=compare(first.s,fresh);row.wrongNow=first.bad;row.freshWrong=wrong(fresh,truth);row.wrongAfter=[];
  sample(w,row,start,first.s);await told(w,row,start,truth);
  if(sibling){const peer=await judge(sibling,truth,'pair'); row.peer={wrong:peer.bad};evidence(row.peer,peer.s.id);drop(sibling);}
  drop(w);return row;
}

try {
  squeal(one, 'start');
  const s = await settled(one, common, 'one');
  const truth = await plain(one, 'one'); const bad = wrong(s, truth);
  if (bad.length || mode!=='partial' && [...truth.values()].includes('fail')) throw new Error(`the first worktree is not right: ${bad} ${[...truth].filter(([, o]) => o === 'fail')}`);
  for (let i = 0; isHead && i < 100 && !storedLines(log(common, s.id)).length; i++) await sleep(100);
  summary.first = { taken: taken(log(common, s.id)), stored: storedLines(log(common, s.id)) };
  for (let k = 0; k < count && Date.now() < end; k++) {
    active=null;const began = Date.now();
    try {
      const row = await (['b','source','timeout'].includes(mode) ? roundB : mode==='partial'?partial:roundA)(k);
      row.ms = Date.now() - began; note(row);
      add('rounds'); if (row.valid) add('valid');
      add('takenWalks', row.taken.reduce((n, t) => n + t[0], 0)); add('refusedWalks', row.taken.reduce((n, t) => n + t[1], 0));
      add('comparedKeys', TESTS); add('comparedInputs', row.compare.inputRows);
      for (const [name, list] of [['otherKeys', row.compare.keys], ['otherInputs', row.compare.inputs], ['wrongNow', row.wrongNow], ['wrongLive', row.wrongLive ?? []], ['wrongAfter', row.wrongAfter], ['freshWrong', row.freshWrong]])
        if (list.length) { add(name, list.length); add(`${name}Rounds`); console.log(k, row.kind ?? '', name, JSON.stringify(row.drawn), name === 'wrongLive' ? JSON.stringify(row.live) : '', JSON.stringify(count_(list.map(featureOf)))); }
      add('wrongPass', [...row.wrongNow, ...(row.wrongLive ?? []), ...row.wrongAfter].filter(t => t.includes(' pass is ')).length);
      add('moved', row.moved ?? 0); add('liveMoved', row.liveMoved ?? 0);
    } catch (e) { add('errors'); note({ ...active, round: k, error: String(e.stack).slice(0, 3000) }); console.log(k, String(e).slice(0, 600)); if ((total.errors ?? 0) > 3) throw e; }
  }
  summary.status = 'completed';
} catch (e) { summary.status = 'probe error'; summary.error = String(e.stack).slice(0, 4000); }
finally {
  try { squeal(one, 'stop'); } catch {}
  const logs = join(storeOf(common), 'logs'); if (existsSync(logs)) run('cp', ['-r', logs, join(out, 'logs')], root, false);
  if (existsSync(walks)) summary.walks = readdirSync(walks).map(f => [f.slice(0, 8), statSync(join(walks, f)).size]);
  writeFileSync(join(out, 'summary.json'), JSON.stringify(summary, null, 2)); console.log(JSON.stringify(summary));
}
process.exit(summary.status === 'completed' ? 0 : 2);

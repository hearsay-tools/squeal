import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { DatabaseSync } from 'node:sqlite';
import { pathToFileURL } from 'node:url';
registerHooks({resolve(specifier, context, next) {
  return next(specifier.startsWith('.') && specifier.endsWith('.js') ? `${specifier.slice(0,-3)}.ts` : specifier, context);
}});
const root = process.env.REVIEW_STABLE_ROOT;
const core = path => import(pathToFileURL(`${root}/src/core/${path}.ts`).href);
const { Connection } = await core('store/connection');
const { createStore } = await core('store/store');
const { readImportGraph } = await core('store/import-graph');
const { writeImportGraph, encodeImports } = await core('store/import-edges');
const [, , path, phase] = process.argv;
const db = new DatabaseSync(path);
const conn = new Connection(db);
const store = createStore(conn, 1, { dir: '', database: path, runsDir: '', locksDir: '' });
const deps = Array.from({length:180},(_,i)=>`src/components/${String(i).padStart(3,'0')}/main-😀.ts`);
const imports = [{path:'t',static:deps,dynamic:['t']}, ...deps.map(path=>({path,static:[path],dynamic:[]}))];
const expected = new Map(imports.map(({path,static:s,dynamic:d})=>[path,{static:s,dynamic:d}]));
const graph = readImportGraph(store, phase==='read-and-write'?'a':'b').walk({project:'app',path:'t'});
assert.ok(graph);
assert.deepEqual(graph.imports, expected);
assert.deepEqual(graph.environment.imports, expected);
assert.deepEqual(graph.environment.files,['config']);
assert.deepEqual(graph.environment.roots,['setup']);
if(phase==='read-and-write') {
 conn.transaction(()=> {
  writeImportGraph(conn,{now:888,walks:[{testFile:{project:'app',path:'t'},key:'stable',environment:'env',imports}],environments:[]});
  conn.run("UPDATE test_file_keys SET key='stable' WHERE worktree_id='a'");
 });
 const stored=conn.get("SELECT imports FROM test_file_imports WHERE key='stable'").imports;
 assert.deepEqual(Buffer.from(stored),Buffer.from(encodeImports(imports)));
}
console.log(`ROW stable-reader version=0.1.812 phase=${phase} graph_rows=${graph.imports.size} environment_rows=${graph.environment.imports.size}`);
store.close();

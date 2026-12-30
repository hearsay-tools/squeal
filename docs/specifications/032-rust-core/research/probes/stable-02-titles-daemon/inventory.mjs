// Throwaway source inventory; never imports or runs the tests.
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
const require = createRequire(path.join(process.cwd(), 'package.json'));
let ts = require('typescript');
if (!ts.createSourceFile) {
  for (const dir of fs.readdirSync('node_modules/.pnpm').filter(n => n.startsWith('typescript@')).sort()) {
    const candidate = require(path.resolve('node_modules/.pnpm', dir, 'node_modules/typescript'));
    if (candidate.createSourceFile) { ts = candidate; break; }
  }
}
const [stable, output] = process.argv.slice(2);
const folders = ['daemon','daemon-loop','watcher','state','revision','checkout','commit','commit-side','capacity','ps','shared','code'];
const rows = [];
const dynamicRows = [];
function files(dir) {
  return fs.readdirSync(dir, {withFileTypes:true}).sort((a,b) => a.name.localeCompare(b.name)).flatMap(e => {
    const p = path.join(dir,e.name);
    return e.isDirectory() ? files(p) : p.endsWith('.test.ts') ? [p] : [];
  });
}
for (const folder of folders) for (const file of files(path.join(stable,'test',folder))) {
  const sf = ts.createSourceFile(file, fs.readFileSync(file,'utf8'), ts.ScriptTarget.Latest, true);
  function walk(n, parents=[]) {
    if (ts.isCallExpression(n)) {
      // Include it.each(...)(title, body), describe.each, skipIf/runIf as well.
      let callee=n.expression;
      while (ts.isCallExpression(callee)) callee=callee.expression;
      const name=callee.getText(sf);
      if (/^(it|test)(\.|$)/.test(name) && n.arguments[0] && !ts.isStringLiteralLike(n.arguments[0]) && n.arguments.slice(1).some(a => ts.isArrowFunction(a) || ts.isFunctionExpression(a))) {
        dynamicRows.push({file:path.relative(stable,file),line:sf.getLineAndCharacterOfPosition(n.getStart()).line+1,title:[...parents,n.arguments[0].getText(sf)].join(' > ')});
      }
      if (/^(describe|it|test)(\.|$)/.test(name) && n.arguments[0] && ts.isStringLiteralLike(n.arguments[0])) {
        const title=n.arguments[0].text;
        if (/^(it|test)(\.|$)/.test(name)) rows.push({file:path.relative(stable,file),line:sf.getLineAndCharacterOfPosition(n.getStart()).line+1,title:[...parents,title].join(' > ')});
        if (/^describe(\.|$)/.test(name)) { ts.forEachChild(n,c => walk(c,[...parents,title])); return; }
      }
    }
    ts.forEachChild(n,c=>walk(c,parents));
  }
  walk(sf);
}
// Keep literal-title IDs stable; append expression titles found by the second AST path.
rows.push(...dynamicRows);
rows.forEach((row,i)=>row.id=i+1);
fs.writeFileSync(output,rows.map(r=>JSON.stringify(r)).join('\n')+'\n');
console.log(JSON.stringify({total:rows.length,folders:Object.fromEntries(folders.map(f=>[f,rows.filter(r=>r.file.startsWith('test/'+f+'/')).length]))}));

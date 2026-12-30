// Throwaway source inventory. Run from a checkout with TypeScript installed.
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
const require = createRequire(path.join(process.cwd(), 'package.json'));
let ts = require('typescript');
if (!ts.createSourceFile) {
  const versions = fs.readdirSync('node_modules/.pnpm').filter(n=>n.startsWith('typescript@')).sort();
  for (const version of versions) { const candidate = require(path.resolve('node_modules/.pnpm',version,'node_modules/typescript')); if(candidate.createSourceFile) {ts=candidate;break;} }
}
if (!ts.createSourceFile) throw Error('A TypeScript version with the AST API is required');
const [stable, beta, out] = process.argv.slice(2);
fs.mkdirSync(out, { recursive: true });
function files(root, suffixes) {
  return fs.readdirSync(root, { withFileTypes: true }).sort((a,b)=>a.name.localeCompare(b.name)).flatMap(e => {
    const p = path.join(root,e.name);
    return e.isDirectory() ? files(p,suffixes) : suffixes.some(s=>p.endsWith(s)) ? [p] : [];
  });
}
const parse = p => ts.createSourceFile(p,fs.readFileSync(p,'utf8'),ts.ScriptTarget.Latest,true);
const write = (name,v) => fs.writeFileSync(path.join(out,name),JSON.stringify(v,null,2)+'\n');
const rows=[];
for(const p of files(path.join(stable,'test/delivery'),['.test.ts'])) {
 const sf=parse(p);
 function walk(n,parents=[]){
  if(ts.isCallExpression(n)){
   const callee=n.expression.getText();
   if(/^(describe|it|test)(\.|$)/.test(callee)&&n.arguments[0]&&ts.isStringLiteralLike(n.arguments[0])){
    const title=n.arguments[0].text;
    if(/^(it|test)(\.|$)/.test(callee))rows.push({file:path.relative(stable,p),line:sf.getLineAndCharacterOfPosition(n.getStart()).line+1,title:[...parents,title].join(' > '),body:n.getText()});
    if(/^describe/.test(callee)){ts.forEachChild(n,c=>walk(c,[...parents,title]));return;}
   }
  }ts.forEachChild(n,c=>walk(c,parents));
 }walk(sf);
}
write('delivery-inventory.json',rows);
console.log(rows.length);
const titles = [];
for (const p of files(path.join(stable,'test'),['.test.ts'])) {
 const sf=parse(p);const rel=path.relative(stable,p);let ordinal=0;
 function walk(n,parents=[]){
  if(ts.isCallExpression(n)){
   const callee=n.expression.getText();
   if(/^(describe|it|test)(\.|$)/.test(callee)&&n.arguments[0]){
    const arg=n.arguments[0]; const literal=ts.isStringLiteralLike(arg); const title=literal?arg.text:'[expression: '+arg.getText()+']';
    if(/^(it|test)(\.|$)/.test(callee)&& !callee.includes('each(') && !callee.endsWith('.each')) titles.push({file:rel,line:sf.getLineAndCharacterOfPosition(n.getStart()).line+1,title:[...parents,title].join(' > '),literal,ordinal:++ordinal});
    else if(/^(it|test).*each\(/.test(callee)) titles.push({file:rel,line:sf.getLineAndCharacterOfPosition(n.getStart()).line+1,title:[...parents,title].join(' > '),literal,ordinal:++ordinal});
    if(/^describe(\.|$)/.test(callee)){ts.forEachChild(n,c=>walk(c,[...parents,title]));return;}
   }
  }ts.forEachChild(n,c=>walk(c,parents));
 }walk(sf);
}
fs.writeFileSync(path.join(out,"all-titles.json"),JSON.stringify(titles,null,2)+'\n');
console.log(JSON.stringify({total:titles.length,nonliteral:titles.filter(x=>!x.literal),folders:Object.fromEntries([...new Set(titles.map(x=>x.file.split('/')[1]))].map(f=>[f,titles.filter(x=>x.file.split('/')[1]===f).length]))}));

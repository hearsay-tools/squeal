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
const titles = [];
for (const p of files(path.join(stable,'test'),['.test.ts'])) {
  const rel=path.relative(path.join(stable,'test'),p);
  if (/^(evals|fixtures|docs|kit|helpers)\//.test(rel)) continue;
  const found=[];
  function walk(n, parents=[]) {
    if (ts.isCallExpression(n)) {
      const callee=n.expression.getText();
      if (/^(describe|it|test)(\.|$)/.test(callee) && n.arguments[0] && (ts.isStringLiteralLike(n.arguments[0]))) {
        const title=n.arguments[0].text;
        if (/^(it|test)(\.|$)/.test(callee)) found.push({line:parseLine(n),title:[...parents,title].join(' > ')});
        if (/^describe(\.|$)/.test(callee)) { ts.forEachChild(n,c=>walk(c,[...parents,title])); return; }
      }
    }
    ts.forEachChild(n,c=>walk(c,parents));
  }
  const sf=parse(p); const parseLine=n=>sf.getLineAndCharacterOfPosition(n.getStart()).line+1;
  walk(sf); titles.push({file:'test/'+rel,titles:found});
}
write('titles.json',titles);
// Resolve object spreads and named SHAPE constants without executing product code.
const vars=new Map();
for(const p of files(path.join(stable,'src/core/daemon'),['.ts']).sort((a,b)=>(a.endsWith('/policy.ts')?1:0)-(b.endsWith('/policy.ts')?1:0))) {
  const sf=parse(p);
  function walk(n){if(ts.isVariableDeclaration(n)&&n.initializer) vars.set(n.name.getText(),n.initializer);ts.forEachChild(n,walk);}
  walk(sf);
}
function shape(n,prefix='',seen=new Set()) {
  if(ts.isIdentifier(n)&&vars.has(n.text)&&!seen.has(n.text)) return shape(vars.get(n.text),prefix,new Set([...seen,n.text]));
  if(!ts.isObjectLiteralExpression(n)) return [prefix];
  return n.properties.flatMap(p=>ts.isShorthandPropertyAssignment(p)?[[prefix,p.name.text].filter(Boolean).join('.')]:ts.isSpreadAssignment(p)?shape(p.expression,prefix,seen):ts.isPropertyAssignment(p)?shape(p.initializer,[prefix,p.name.getText().replace(/^['"]|['"]$/g,'')].filter(Boolean).join('.'),seen):[]);
}
const projectPolicy=shape(vars.get('SHAPE')).sort();
// Rust SHAPE is a nested list of ("key", S(&[...])) or ("key", L(...)).
const rtext=fs.readFileSync(path.join(beta,'rust/crates/squeal-policy/src/shape.rs'),'utf8');
function rshape(text,prefix=''){
 const result=[];const re=/\(\s*"([^"]+)"\s*,\s*/g;let m;
 while((m=re.exec(text))){let level=1,i=re.lastIndex,quoted=false,escaped=false;for(;i<text.length&&level;i++){const c=text[i];if(c==='"'&&!escaped)quoted=!quoted;if(!quoted){if(c==='(')level++;if(c===')')level--;}escaped=c==='\\'&&!escaped;}
 const body=text.slice(re.lastIndex,i-1);const key=[prefix,m[1]].filter(Boolean).join('.');result.push(...(/^S\(/.test(body)?rshape(body,key):[key]));re.lastIndex=i;
 }return result;
}
const rustPolicy=rshape(rtext.slice(rtext.indexOf('static SHAPE'))).sort();
write('policy.json',{stable:projectPolicy,beta:rustPolicy,stableOnly:projectPolicy.filter(x=>!rustPolicy.includes(x)),betaOnly:rustPolicy.filter(x=>!projectPolicy.includes(x))});
// Exact names of env reads, with provenance. Dynamic names remain explicit.
function envReads(root,isRust){
 const result=new Map();const add=(key,p,line)=>{if(!result.has(key))result.set(key,[]);result.get(key).push({file:path.relative(root,p),line});};
 for(const p of files(root,['.ts','.mjs','.cjs','.rs','.py','.sh'])) {
  if(/\/tests?\/|\.test\./.test(p))continue;
  const text=fs.readFileSync(p,'utf8');
  const patterns=isRust?[/\b(?:var|var_os|env)\(\s*"([A-Z][A-Z_0-9]+)"/g,/\(\s*(?:io\.)?env\s*\)\(\s*"([A-Z][A-Z_0-9]+)"/g]:[/\b(?:process\.)?env\.([A-Z][A-Z_0-9]+)/g,/\b(?:process\.)?env\[\s*["']([A-Z][A-Z_0-9]+)["']\s*\]/g];
  for(const re of patterns) for(const m of text.matchAll(re))add(m[1],p,text.slice(0,m.index).split('\n').length);
 }
 return Object.fromEntries([...result].sort(([a],[b])=>a.localeCompare(b)));
}
const se=envReads(path.join(stable,'src'),false), re=envReads(path.join(beta,'rust'),true), shared=envReads(path.join(beta,'src'),false);
write('environment.json',{stable:se,betaNative:re,betaJavaScript:shared,stableAbsentNative:Object.keys(se).filter(k=>!re[k]),stableAbsentBoth:Object.keys(se).filter(k=>!re[k]&&!shared[k])});
// Public JSON field candidates from declarations; optional/dynamic fields cannot be proved by one payload.
function interfaces(root){
 const result={};for(const p of files(root,['.ts'])) {
  if(!/\/core\/types\/|\/cli\//.test(p))continue;
  const sf=parse(p);function walk(n){if(ts.isInterfaceDeclaration(n)||ts.isTypeAliasDeclaration(n)){
   const fields=[];function props(c,prefix=''){if(ts.isPropertySignature(c)&&c.name){const key=c.name.getText().replace(/^['"]|['"]$/g,'');fields.push({path:[prefix,key].filter(Boolean).join('.'),optional:!!c.questionToken,type:c.type?.getText()});if(c.type&&ts.isTypeLiteralNode(c.type)) for(const m of c.type.members)props(m,[prefix,key].filter(Boolean).join('.'));} }
   const members=ts.isInterfaceDeclaration(n)?n.members:ts.isTypeLiteralNode(n.type)?n.type.members:[];for(const m of members)props(m);if(fields.length)result[path.relative(root,p)+':'+n.name.text]=fields;
  }ts.forEachChild(n,walk);}walk(sf);
 }return result;
}
write('json-declarations.json',interfaces(path.join(stable,'src')));
console.log(JSON.stringify({testFiles:titles.length,literalTestTitles:titles.reduce((n,x)=>n+x.titles.length,0),policy:projectPolicy.length,rustPolicy:rustPolicy.length,environment:Object.keys(se).length}));
// Supplement shapes with nested entry-field inventories and personal config.
function variable(file,name) {
 let found;const sf=parse(path.join(stable,file));function walk(n){if(ts.isVariableDeclaration(n)&&n.name.getText()===name)found=n.initializer;ts.forEachChild(n,walk);}walk(sf);return found;
}
function objectKeys(node){
 if(ts.isSatisfiesExpression(node)||ts.isAsExpression(node)||ts.isParenthesizedExpression(node))return objectKeys(node.expression);
 if(!ts.isObjectLiteralExpression(node))throw Error('Expected object fields');
 return node.properties.map(p=>p.name?.getText().replace(/^['"]|['"]$/g,'')).filter(Boolean).sort();
}
const nested={};
for(const [field,file,kind] of [['nodeTest','policy-node-test.ts','NODE_TEST'],['pytest','policy-pytest.ts','PYTEST'],['jest','policy-jest.ts','JEST']]){
 const s=objectKeys(variable('src/core/daemon/'+file,'FIELDS'));
 const block=fs.readFileSync(path.join(beta,'rust/crates/squeal-policy/src/projects.rs'),'utf8').split('static '+kind+': Kind = Kind {')[1].split('required:')[0];
 const r=[...block.matchAll(/\("([^\"]+)"\s*,/g)].map(m=>m[1]).sort();
 nested[field+'[]']={stable:s,beta:r,stableOnly:s.filter(x=>!r.includes(x)),betaOnly:r.filter(x=>!s.includes(x))};
}
const suser=shape(variable('src/core/daemon/user-config.ts','SHAPE')).sort();
const ru=fs.readFileSync(path.join(beta,'rust/crates/squeal-policy/src/user.rs'),'utf8');
const ruser=rshape(ru.slice(ru.indexOf('static SHAPE')).replaceAll('Rule::Shape','S').replaceAll('Rule::Leaf','L')).sort();
nested.personal={stable:suser,beta:ruser,stableOnly:suser.filter(x=>!ruser.includes(x)),betaOnly:ruser.filter(x=>!suser.includes(x))};
write('nested-policy.json',nested);
// Parser-string candidates include internal child flags. Keep their locations, do not call
// absence a missing public flag until it is exercised or traced to a public parser.
function flags(root){
 const result={};for(const p of files(root,['.ts','.rs','.txt'])){if(/\/tests?\//.test(p))continue;const text=fs.readFileSync(p,'utf8');for(const m of text.matchAll(/["'`]((?:--[a-z][a-z-]*)(?:=)?)["'`]/g)){const key=m[1];(result[key]??=[]).push(path.relative(root,p)+':'+(text.slice(0,m.index).split('\n').length));}}return result;
}
const sf=flags(path.join(stable,'src/cli')), rf=flags(path.join(beta,'rust/crates/squeal-cli/src'));
for(const [flag,locations] of Object.entries(flags(path.join(beta,'rust/crates/squeal-ci/src')))) (rf[flag]??=[]).push(...locations.map(x=>'squeal-ci/'+x));
write('parser-flags.json',{stable:sf,beta:rf,stableOnly:Object.keys(sf).filter(x=>!rf[x]).sort(),betaOnly:Object.keys(rf).filter(x=>!sf[x]).sort()});
// Every stable dispatcher key, including deprecated aliases and private child commands.
const commands=objectKeys(variable('src/cli/main.ts','COMMANDS'));
const rm=fs.readFileSync(path.join(beta,'rust/crates/squeal-cli/src/main.rs'),'utf8').split('match first {')[1].split('fn unsupported')[0];
const rc=[...rm.matchAll(/"([a-z][a-z-]*)"/g)].map(m=>m[1]);
write('commands.json',{stable:commands,beta:[...new Set(rc)].sort(),stableOnly:commands.filter(x=>!rc.includes(x))});
// Cross-language spelling index. This deliberately does not equate finding a field with
// accepting it in the same object or implementing its effect.
function rustStrings(root){
 const index=Object.create(null);for(const p of files(root,['.rs'])){if(/\/tests?\//.test(p))continue;const text=fs.readFileSync(p,'utf8');for(const m of text.matchAll(/"([A-Za-z_][A-Za-z_0-9]*)"/g)) (index[m[1]]??=[]).push(path.relative(root,p)+':'+(text.slice(0,m.index).split('\n').length));}return index;
}
const strings=rustStrings(path.join(beta,'rust'));
write('environment-spellings.json',Object.fromEntries(Object.keys(se).map(key=>[key,{stable:se[key],native:strings[key]??[],retainedJavaScript:shared[key]??[]}])));
const decls=interfaces(path.join(stable,'src'));
write('json-spellings.json',Object.fromEntries(Object.entries(decls).map(([name,fields])=>[name,fields.map(field=>({...field,nativeSpelling:(strings[field.path.split('.').at(-1)]??[]).slice(0,3),nativeSpellingCount:(strings[field.path.split('.').at(-1)]??[]).length}))])));

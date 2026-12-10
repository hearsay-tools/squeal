const fs=require("fs"),{execFileSync}=require("child_process"),{matchesGlob}=require("node:path");
const git=(...a)=>execFileSync("git",["-C","squawk",...a],{encoding:"utf8",maxBuffer:1<<30});
const cache={}; const tot={};
for(const line of fs.readFileSync("pr-bases.txt","utf8").trim().split("\n")){
  const [pr,head,base]=line.split(" "); const tree=git("merge-tree","--write-tree",base,head).split("\n")[0];
  const ec=git("rev-list","--first-parent","--max-count=50",base).split("\n").find(c=>fs.readFileSync("export-commits.txt","utf8").includes(c));
  const exp=cache[ec]??=JSON.parse(fs.readFileSync("exp-"+ec.slice(0,8)+".json","utf8"));
  if(!exp._idx){ const st=new Set(),ob=new Set(),tf=new Set(),env=new Set(),lst=[]; for(const f of exp.testFiles){tf.add(f.path); for(const p of f.closure.paths) p.endsWith("/")?lst.push(p):st.add(p); for(const p of [...(f.observed?.observed||[]),...(f.observed?.observedDirect||[]),...(f.observed?.observedModules||[])]) p.endsWith("/")?lst.push(p):ob.add(p)} for(const e of exp.environments) for(const [p] of e.descriptor.files||[]) env.add(p); exp._idx={st,ob,tf,env,lst} }
  const cfg=JSON.parse(git("show",tree+":squeal.config.json")); const rows=Object.values(cfg.inputs||{});
  const ch=git("diff-tree","-r","--no-renames","--name-only","-z",ec,tree).split("\0").filter(Boolean);
  const c={}; const {st,ob,tf,env,lst}=exp._idx;
  for(const p of ch){ let k; if(/\.(test|e2e)\.[cm]?[jt]sx?$/.test(p)) k="test file"; else if(env.has(p)) k="runner env file"; else if(st.has(p)) k="static closure (imports, declared inputs)"; else if(ob.has(p)) k="observed only"; else if(lst.some(l=>p.startsWith(l))) k="listing"; else if(rows.some(g=>g.some(x=>matchesGlob(p,x)))) k="declared glob at HEAD only"; else k="read by nothing"; c[k]=(c[k]||0)+1; tot[k]=(tot[k]||0)+1; }
  console.log(pr, ch.length, JSON.stringify(c));
}
console.log("total", JSON.stringify(tot));

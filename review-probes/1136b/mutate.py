import pathlib,subprocess,json,sys,os
P=pathlib.Path;kind=sys.argv[1];r=P.cwd();rows=[]
js=[
('recorder.cjs','if (known.v.has(abs)) add(file, "x", abs);',''),
('recorder.cjs','if (known.matched === abs) known.matched = null;',''),
('recorder.cjs','if (kind === "w" && known.last?.abs === abs) known.last = null;',''),
('recorder.cjs','known?.fresh !== abs','false'),
('recorder.cjs','known.f.has(abs) || known.l.has(abs)','false'),
('recorder.cjs',' || branched.has(file)',''),
('recorder.cjs','!matched || path.dirname(matched) !== abs','!matched'),
('recorder.cjs',' || settings.started',''),
('recorder.cjs','dir !== known.fresh && dir !== known.folder','false'),
('recorder.cjs','if (kind === "read" && known.last?.abs !== abs) return;',''),
('recorder.cjs','typeof args[0] !== "string"','false'),
('recorder.cjs','args[0].split(path.sep).includes("..")','false'),
('recorder.cjs','resolveOnce(realpath, abs)() !== abs','false'),
('recorder.cjs','typeof data === "string" &&','true &&'),
('recorder.cjs','data.length <= 65536 &&','true &&'),
('recorder.cjs','!data.includes("\\uFFFD") &&','true &&'),
('recorder.cjs','args[2] === undefined','true'),
('recorder.cjs','known.last?.abs === abs && args[1] === "utf8" && value === known.last.data','known.last?.abs === abs && args[1] === "utf8"'),
('recorder.cjs','args[1] === "utf8" && value === known.last.data','value === known.last.data'),
('recorder.cjs','!known.f.has(dir) && !known.l.has(dir)','true'),
('recorder.cjs','branched.add(file);',''),
('recorder.cjs','for (const path of seen.get(file)?.v ?? []) add(file, "x", path);',''),
('read.ts','!complete || !sources.get(test)','!sources.get(test)'),
('read.ts','!complete || !sources.get(test)','!complete'),
('read.ts','else for (const path of repeated.get(test) ?? []) entry.verified?.delete(path);',''),
]
for expr in ['entry.written.has(dir)','(entry.verified.has(dir) ||\n            (!entry.temporary.has(dir) && !entry.paths.has(dir) && !entry.listed.has(dir)))','!entry.paths.has(dirname(dir))','!entry.missed.has(abs)','!entry.modules.has(abs)','!entry.missed.has(dir)','!entry.modules.has(dir)','!entry.listed.has(dirname(dir))','entry.recursive.size === 0']:
    js.append(('inputs.ts',expr,'true'))
rust=[
('src/listing/scratch.rs','local && !loads && verified.contains(p)','!loads && verified.contains(p)'),
('src/listing/scratch.rs','local && !loads && verified.contains(p)','local && verified.contains(p)'),
('src/listing/scratch.rs','local && !loads && verified.contains(p)','local && !loads'),
('src/listing/scratch.rs','writers > 1 || matches!(entry, Entry::Outside)','matches!(entry, Entry::Outside)'),
('src/listing/scratch.rs','top.as_deref().is_none_or(|part| part == rel)','true'),
('src/listing/scratch.rs','matches!(entry, Entry::Missing | Entry::File(_, false, _))','true'),
('src/listing/scratch.rs','!stood.claimed(&fold(rel))','true'),
('src/listing/scratch.rs','let verified = verified && ignored;','let verified = verified;'),
('src/listing/scratch.rs','(top.is_some() || verified)','true'),
('src/listing/scratch.rs','may_stay: may_stay && ignored','may_stay'),
('src/outcomes/selection.rs','own.may_stay || crate::listing::gone(root, &own.top)','true'),
]
for n,(name,a,b) in enumerate(js if kind=='js' else rust):
    p=r/('src/runners/observe' if kind=='js' else 'rust/crates/squeal-engine')/name
    original=p.read_text();count=original.count(a)
    if not count:print('MUTANT',json.dumps({'kind':kind,'n':n,'guard':a,'outcome':'UNAPPLIED'}),flush=True);continue
    p.write_text(original.replace(a,b,1))
    cmd=['pnpm','exec','vitest','run','test/runners/observe/verified.test.ts','test/runners/observe/read.test.ts','test/runners/observe/rewritten.test.ts','test/runners/observe/temporary.test.ts','test/runners/observe/signature.test.ts'] if kind=='js' else ['cargo','test','--locked','-j','6','-p','squeal-engine','--lib','listing::scratch::','--','--test-threads=1']
    try:
        run=subprocess.run(cmd,cwd=r if kind=='js' else r/'rust',capture_output=True,text=True,timeout=240)
        out=run.stdout+run.stderr;outcome='SURVIVED' if run.returncode==0 else ('COMPILE_ERROR' if 'could not compile' in out else 'KILLED')
        print('MUTANT',json.dumps({'kind':kind,'n':n,'file':name,'guard':a,'outcome':outcome,'code':run.returncode,'tail':out[-2000:]}),flush=True)
    except subprocess.TimeoutExpired:print('MUTANT',json.dumps({'kind':kind,'n':n,'guard':a,'outcome':'TIMEOUT'}),flush=True)
    finally:p.write_text(original)

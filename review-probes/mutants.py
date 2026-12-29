import pathlib,shutil,json,subprocess
root=pathlib.Path('rust/crates')
mutations=[
 ('background.rs','if *field == "tests" {','if false {','identify uncertain selector'),
 ('background.rs','list.sort_by_key(|g| missing.contains(g["name"].as_str().unwrap_or("")));','list.sort_by_key(|g| !missing.contains(g["name"].as_str().unwrap_or("")));','explicit groups precede catch-all'),
 ('background.rs','} else if !self.safety.selectors.is_empty() {','} else if false {','retain complete previous group'),
 ('background.rs','last.safety.selectors.contains(name) || !self.safety.selectors.contains(name)','!self.safety.selectors.contains(name)','skip uncertain prior selector'),
 ('background.rs','!self.safety.selectors.contains(name)','false','retain only uncertain current selectors'),
 ('background.rs','g["name"] == name','true','require same name'),
 ('background.rs','&& g["runner"] == group["runner"]','&& true','require same runner'),
 ('background.rs','&& g.get("project") == group.get("project")','&& true','require same project'),
 ('checks/repair.rs','problem = Some("tests");','problem = Some("tests"); group.insert("tests", vec![Value::from("a.test.mjs")]);','do not shrink invalid selector'),
]
rows=[]
for i,(file,old,new,why) in enumerate(mutations):
 name=f'squeal-policy-mutant-{i:02}';d=root/name;shutil.copytree(root/'squeal-policy',d)
 p=d/'Cargo.toml';p.write_text(p.read_text().replace('name = "squeal-policy"',f'name = "{name}"').replace('[dependencies]','[lib]\nname = "squeal_policy"\n\n[dependencies]'))
 p=d/'src'/file;s=p.read_text();assert old in s,(file,old);p.write_text(s.replace(old,new,1));rows.append({'name':name,'file':file,'old':old,'new':new,'why':why})
pathlib.Path('review-probes/mutants.json').write_text(json.dumps(rows))

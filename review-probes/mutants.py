import pathlib,shutil,json
root=pathlib.Path('rust/crates')
# One compile-valid mutation per listed changed policy guard. Other guards are explicitly untested.
mutations=[
 ('background.rs','if loaded.problems.is_empty() {','if true {'),
 ('background.rs','if entries.as_array().is_none_or(|a| a.len() != n) {','if false {'),
 ('background.rs','None => loaded.previous.push("checks"),','None => (),'),
 ('background.rs','if loaded.unparsed {','if false {'),
 ('background.rs','if kept.len() != entries.len() {','if false {'),
 ('background.rs','if self.unparsed || self.previous.contains(&"checks") {','if false {'),
 ('background.rs','if self.unparsed {','if false {'),
 ('background.rs','for key in &self.previous {','for key in self.previous.iter().take(0) {'),
 ('checks/repair.rs','if rule(value, path).is_none() {','if true {'),
 ('checks/repair.rs','if lint && (raw.get("tests").is_some() || raw.get("project").is_some()) {','if false {'),
 ('checks/repair.rs','let mut problem = group.get("at").is_none().then_some("at");','let mut problem = None;'),
 ('checks/repair.rs','if raw.get("project").is_some() && group.get("project").is_none() {','if false {'),
 ('checks/repair.rs','if !readable.is_empty() {','if false {'),
 ('lib.rs','"inputs" | "runtimeFiles" | "env" | "remote"','"inputs" | "runtimeFiles" | "env"'),
]
rows=[]
for i,(file,old,new) in enumerate(mutations):
 name=f'squeal-policy-mutant-{i:02}';d=root/name;shutil.copytree(root/'squeal-policy',d)
 p=d/'Cargo.toml';p.write_text(p.read_text().replace('name = "squeal-policy"',f'name = "{name}"').replace('[dependencies]','[lib]\nname = "squeal_policy"\n\n[dependencies]'))
 p=d/'src'/file;s=p.read_text();assert old in s,(file,old);p.write_text(s.replace(old,new,1));rows.append({'name':name,'file':file,'old':old,'new':new})
pathlib.Path('review-probes/mutants.json').write_text(json.dumps(rows))

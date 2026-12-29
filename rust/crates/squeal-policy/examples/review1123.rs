use std::{io::{self, Read}, fs, path::PathBuf};
use squeal_json::{Value, object};
use squeal_policy::{load_bounded_policy, facts::PolicyFacts};
fn main() {
 let mut s=String::new(); io::stdin().read_to_string(&mut s).unwrap();
 let cases=squeal_json::parse(&s).unwrap();
 let root:PathBuf=std::env::temp_dir().join(format!("policy-review-{}",std::process::id()));
 fs::create_dir_all(&root).unwrap();
 for (i,c) in cases.as_array().unwrap().iter().enumerate() {
  let path=root.join("squeal.config.json");
  let good=c.get("good").and_then(Value::as_str).map(|s| {fs::write(&path,s).unwrap();load_bounded_policy(&root).unwrap()});
  fs::write(&path,c["text"].as_str().unwrap()).unwrap();
  let out=match load_bounded_policy(&root) {Err(e)=>object!{"error"=>e.to_string()},Ok(mut p)=>{
   let cold=p.needs_previous(); if let Some(g)=good {p.retain_previous(&g);}
   let facts=PolicyFacts::of(&root,&p).unwrap();
   let selected:Vec<Value>=[("p","a.test.mjs"),("p","b.test.mjs"),("","a.test.ts"),("","b.test.ts")].into_iter().map(|(proj,file)|{let units:Vec<_>=file.encode_utf16().collect();let g=facts.group_of(proj,&units);object!{"project"=>proj,"file"=>file,"group"=>g.name.clone(),"at"=>g.at.clone()}}).collect();
   object!{"policy"=>p.policy.clone(),"problems"=>p.problems.clone(),"cold"=>cold,"groups"=>selected,"fallback"=>p.fallback().map(Value::from).unwrap_or(Value::Null)}
  }};
  println!("{}",squeal_json::to_string(&object!{"i"=>i as i64,"out"=>out}));
 }
 fs::remove_dir_all(&root).unwrap();
}

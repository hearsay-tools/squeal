use super::*;
use squeal_json::{array,object};
#[test]
fn review_rule_order() -> io::Result<()> {
 fixture("review-order",|root,listing,ledger,watch,initial| {
  for n in ["u","a","b"] {fs::write(root.join(n),n)?;}
  let closures=["t","u"].map(|p| Closure {test_file:TestFileRef::new("app",p),paths:vec![],imports:Some(vec![]),globs:None,own_walk:true,packages:None});
  let mut keys=Keying::default();
  for (n,inputs) in [object!{"t*"=>array!["a*"],"u*"=>array!["b*"]},object!{"u*"=>array!["b*"],"t*"=>array!["a*"]}].into_iter().enumerate() {
   if n==1 {fs::write(root.join("a-new"),"new")?;}
   let mut policy=initial.policy.clone();policy.insert("inputs",inputs);
   let read=Observation {policy:&policy,closures:&closures,..initial};
   let warm=super::review::refresh(&mut keys,listing,ledger,watch,&read,true)?;
   let fresh=super::review::refresh(&mut Keying::default(),listing,ledger,watch,&read,true)?;
   for c in &closures {assert_eq!(warm.get(ledger,&c.test_file),fresh.get(ledger,&c.test_file),"ordered rule cache step={n}");}
  }
  eprintln!("ROW rule_order warm_equals_cold=true");
  Ok(())
 })
}

use super::*;
#[test]
fn review_guards() {
 let f=TestFileRef::new("","test.js");
 let selection=Selection::new(f.clone(),"key",vec![]);
 let ledger=Ledger::default();
 for mode in 0..9 {
  let mut files=HashMap::new();
  files.insert(f.clone(),Evidence{completed:mode!=2,..Default::default()});
  let report=Report{end:if mode==1{End::Crashed}else{End::Completed},loaded:None,outage:false,splits:false,epoch:0,failure:None,files,environment:HashMap::new()};
  let mut rest=Rest{previous:Retry::First(RestCause::ChangedInputs),runs:4,next:Next::At(123),outside:vec![],listings:vec![],names:false};
  let mut words=Words::default();
  match mode {3=>words.starved=true,4=>words.loss=Some("lost".into()),5=>rest.outside.push("elsewhere".into()),6=>rest.next=Next::Env,7=>rest.next=Next::Names,8=>rest.next=Next::Group{name:"suite".into(),commit:false},_=>()}
  let (message,cause)=report.refusal(&selection,&ledger,&HashSet::new(),0,&rest,&words);
  println!("GUARD mode={mode} cause={cause:?} message={message}");
  assert_eq!(cause.is_some(),mode==0,"mode={mode}");
 }
}

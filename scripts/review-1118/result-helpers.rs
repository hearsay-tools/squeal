// Independent probe adapter, test-only disposable branch.
#[cfg(test)]
pub(crate) fn review_record(tx:&Transaction<'_>,wt:&str,file:&TestFileRef,key:&str,id:&str,at:i64,fail:bool)->Result<()> {
 let state=|check|State{check,outcome:if fail{Outcome::Fail}else{Outcome::Pass},duration_ms:Some(1.),location:None,summary:None,fingerprint:None};
 let failures=if fail {
  let summary=squeal_json::JsString::from("independent oracle failure");
  let text=std::sync::Arc::new(squeal_keys::failure::failure_text(Some(&summary),&[]).unwrap());
  [Check::File,Check::Test("oracle-case".into())].into_iter().map(|check|(check,Failure{text:text.clone(),location:None})).collect()
 }else{HashMap::new()};
 let states=vec![state(Check::File),state(Check::Test("oracle-case".into()))];
 let selection=to_string(&Value::Array(vec![stored::recorded(file,std::iter::once((key,states.as_slice())))]));
 let batch=Captured{run:Provenance{worktree:wt.into(),run_id:id.into(),revision:42,commit:None,dirty:true},checkpoint_id:None,revision:42,at,started_at:at-1,tier_load:None,log_dir:"/tmp/review-results".into(),end:End::Completed,selection,asked:vec![],changes:vec![Change{file:file.clone(),key:Some(key.into()),other:None,remote:None,states,failures,transitions:vec![]}],not_run:None,unresolved:vec![],keys:(0,vec![])};
 apply(tx,&batch)?;Ok(())
}
#[cfg(test)]
pub(crate) fn review_candidate(tx:&Transaction<'_>,file:&TestFileRef,key:&str)->Result<Option<(String,bool)>> {
 let found=dormant::lookup(tx,"never-adopted-oracle-target",&[(file.clone(),key.into())])?;
 Ok(found.get(file).map(|k|(k.run.run_id.clone(),k.states.iter().all(|s|s.outcome==Outcome::Pass))))
}

#[test]
fn review1247_growth_and_rollback() {
 let mut ledger=crate::revision::Ledger::default(); let a=ledger.intern(b"a").unwrap();let b=ledger.intern(b"b").unwrap();
 let old:Arc<[PathId]>=vec![a].into();let grown:Arc<[PathId]>=vec![a,b].into();
 let mut selected=Selection::new(TestFileRef::new("app","a"),"k",old.clone());
 let mut now=Current::local("k2");now.inputs=grown.clone();
 let other=Selection::new(TestFileRef::new("app","b"),"k",old.clone());
 let before=selected.grow(&now);
 assert!(Arc::ptr_eq(&selected.inputs,&grown));assert!(Arc::ptr_eq(&before.0,&old));assert_eq!(&*other.inputs,&[a]);
 (selected.inputs,selected.listings)=before;
 assert!(Arc::ptr_eq(&selected.inputs,&other.inputs));assert_eq!(&*now.inputs,&[a,b]);
 println!("DIRECT growth rollback original={:?} current={:?}",selected.inputs,now.inputs);
}

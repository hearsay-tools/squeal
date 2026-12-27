use rusqlite::Connection;
fn main() -> Result<(),Box<dyn std::error::Error>> {
 let path=std::env::args().nth(1).ok_or("copy database argument missing")?;
 let mut db=Connection::open(path)?;let tx=db.transaction()?;
 let query="SELECT json_group_array(json_array(worktree_id,check_id,outcome,validity,pending_phase,key,pending)) FROM (SELECT s.worktree_id,s.check_id,s.outcome,s.validity,s.pending_phase,k.key,k.pending FROM known_states s JOIN checks c ON c.id=s.check_id LEFT JOIN test_file_keys k ON k.worktree_id=s.worktree_id AND k.project=c.project AND k.path=c.test_path WHERE c.kind IN ('test','file') ORDER BY s.worktree_id,s.check_id)";
 let before:String=tx.query_row(query,[],|r|r.get(0))?;
 let ids:Vec<String>={let mut s=tx.prepare("SELECT id FROM worktrees")?;s.query_map([],|r|r.get(0))?.collect::<rusqlite::Result<_>>()?};
 for id in &ids {squeal_daemon::results::reclassify(&tx,id,&[])?;}
 let after:String=tx.query_row(query,[],|r|r.get(0))?;
 tx.rollback()?;
 println!("{}",squeal_json::to_string(&squeal_json::object!{"before"=>squeal_json::parse(&before)?,"after"=>squeal_json::parse(&after)?}));Ok(())
}

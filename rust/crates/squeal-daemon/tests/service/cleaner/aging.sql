-- A name that starts with `keep` says what keeps the row. The others go.
-- $OLD is before the cutoff, $NEW after it.
-- m: the main worktree; w: another; gone: not registered.
INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES ('m','/none/m','/c',1,1),('w','/none/w','/c',0,1);
INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES
  (1,'test','p','a','keep: results',0,$OLD), (2,'test','p','a','keep: results 2',0,$OLD),
  (3,'test','p','a','due',0,$OLD), (4,'test','p','a','keep: new',0,$NEW),
  (5,'test','p','a','keep: state',0,$OLD), (6,'test','p','a','keep: view',0,$OLD),
  (7,'test','p','a','keep: transition',0,$OLD), (8,'test','p','a','keep: highest',0,$OLD);
INSERT INTO known_states(worktree_id,check_id,outcome,validity) VALUES ('w',5,'pass','current');
INSERT INTO consumer_views VALUES ('w','s','a',6,'pass',NULL,1);
INSERT INTO transitions(worktree_id,check_id,kind,to_outcome,revision,at) VALUES ('w',7,'x','pass',1,1);
INSERT INTO test_file_keys(worktree_id,project,path,key,revision) VALUES ('w','p','a','keep: live',1),('gone','p','a','due: of a gone worktree',1);

CREATE TEMP TABLE r(check_id,key,worktree_id,run_id,at,failure_id);
INSERT INTO r VALUES
  (1,'keep: live','w','keep: of a result',$OLD,'keep: of a result'),
  (1,'due: unused','w','due',$OLD,'due'),
  (1,'due: of a gone worktree','gone','due',$OLD,NULL),
  (1,'keep: one row is new','w','keep: of a result',$OLD,NULL), (2,'keep: one row is new','w','keep: of a result',$NEW,NULL),
  (1,'keep: one row is the newest on main','m','keep: of a result',$OLD+5,NULL), (2,'keep: one row is the newest on main','m','keep: of a result',$OLD+5,NULL),
  (1,'due: main has a newer one','m','due',$OLD+4,NULL), (2,'due: main has a newer one','m','due',$OLD+4,NULL),
  (2,'keep: new on main','m','keep: of a result',$NEW,NULL),
  (1,'keep: of an import','import:keep: a further id','keep: of a result',$NEW,NULL);
INSERT INTO results(check_id,key,outcome,duration_ms,failure_id,worktree_id,revision,dirty,run_id,recorded_at,last_used_at)
  SELECT check_id,key,'fail',1,failure_id,worktree_id,1,0,run_id,at,at FROM r;
DROP TABLE r;
INSERT INTO failure_texts(id,errors) VALUES ('keep: of a result','[]'),('due','[]'),('keep: replaced','[]'),('due: replaced','[]');

INSERT INTO runs(id,worktree_id,revision,test_files,checkpoint_id,log_dir,started_at,ended_at,end_state) VALUES
  ('keep: of a result','w',1,'[]','keep: of a run','',$OLD,$OLD,'completed'), ('due','w',1,'[]','due','',$OLD,$OLD,'completed'),
  ('keep: new','w',1,'[]',NULL,'',$OLD,$NEW,'completed'),
  ('keep: open','w',1,'[]',NULL,'',$OLD,NULL,NULL), ('due: open, no worktree','gone',1,'[]',NULL,'',$OLD,NULL,NULL),
  ('keep: unknown','w',1,'[]',NULL,'',$OLD,$OLD,'completed'), ('due: unknown, no worktree','w',1,'[]',NULL,'',$OLD,$OLD,'completed'),
  ('keep: replaced','w',1,'[]',NULL,'',$OLD,$OLD,'completed'), ('due: replaced','w',1,'[]',NULL,'',$OLD,$OLD,'completed'),
  ('keep: of a witness','w',1,'[]',NULL,'',$OLD,$OLD,'completed'), ('keep: last','w',1,'[]',NULL,'',$OLD,$OLD,'completed');
INSERT INTO checkpoints(id,worktree_id,revision,kind,test_files,started_at,completed_at,end_state) VALUES
  ('keep: of a run','w',1,'x','[]',$OLD,$OLD,'completed'), ('due','w',1,'x','[]',$OLD,$OLD,'completed'),
  ('keep: last completed','w',1,'x','[]',$OLD,$OLD+9,'completed'), ('due: superseded','w',1,'x','[]',$OLD,NULL,'superseded'),
  ('keep: open','w',1,'x','[]',$OLD,NULL,NULL), ('due: open, no worktree','gone',1,'x','[]',$OLD,NULL,NULL),
  ('keep: new','w',1,'x','[]',$NEW,$NEW,'superseded');
INSERT INTO meta VALUES
  ('replaced-failures','[{"failureId":"keep: replaced","provenance":{"runId":"keep: replaced","recordedAt":$NEW}},{"failureId":"due: replaced","provenance":{"runId":"due: replaced","recordedAt":$OLD}}]'),
  ('unknown-runs','[{"worktreeId":"w","runId":"keep: unknown"},{"worktreeId":"gone","runId":"due: unknown, no worktree"}]'),
  ('dev.results.["w","p","a"]','sum:{"run":"keep: of a witness"}'),
  ('importing:keep: under way','$NEW');

INSERT INTO imports VALUES ('due','','',$OLD),('due: a further id','','',$OLD),
  ('keep: a result came from it','','',$OLD),('keep: a further id','','',$OLD),
  ('keep: a state came from it','','',$OLD),('keep: a worktree renamed keys','','',$OLD),('keep: under way','','',$OLD),
  ('keep: newest 1','','',$OLD+1),('keep: newest 2','','',$OLD+1),('keep: newest 3','','',$OLD+1),('keep: newest 4','','',$OLD+1),('keep: newest 5','','',$OLD+1);
INSERT INTO import_identities VALUES ('due: a further id','due',1),('keep: a further id','keep: a result came from it',1);
INSERT INTO known_states(worktree_id,check_id,outcome,validity,origin_worktree) VALUES ('w',1,'pass','current','import:keep: a state came from it');
INSERT INTO import_rekeys(worktree_id,import_id,project,path,list) VALUES ('w','keep: a worktree renamed keys','p','a','');
WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<600)
  INSERT INTO import_files SELECT c.id,'p',i,'','','','' FROM n, (SELECT id FROM imports) c;
INSERT INTO import_exported_files SELECT * FROM import_files WHERE path<9;

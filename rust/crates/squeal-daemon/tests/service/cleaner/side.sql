-- The code store, then the lint store.
INSERT INTO counts VALUES ('due','ts',1,'','',$OLD),('keep: of a file','ts',1,'','',$OLD),('due: another version','ts',2,'','',$OLD),
  ('keep: of a state','ts',1,'','',$OLD),('due: of a state of coverage','ts',1,'','',$OLD),('keep: new','ts',1,'','',$NEW);
INSERT INTO files VALUES ('w','a','keep: of a file','ts',1,1,1,0),('w','b','due: another version','ts',1,1,1,0);
INSERT INTO checks VALUES (1,'due','',0),(2,'keep: state','',0),(3,'keep: view','',0),(4,'keep: transition','',0),(5,'keep: highest','',0);
INSERT INTO states(worktree_id,check_id,measure,outcome,counted_at,blob,changed_at) VALUES
  ('w',2,'complexity','pass',1,'keep: of a state',1),('w recount',2,'crap','pass',1,'due: of a state of coverage',1);
INSERT INTO views VALUES ('w','s','a',3,'crap','pass',NULL,'',1);
INSERT INTO transitions(worktree_id,check_id,measure,kind,revision,at) VALUES ('x',4,'crap','x',1,1);
-- database: lint
INSERT INTO checks VALUES (1,'due',''),(2,'keep: state',''),(3,'keep: view',''),(4,'keep: transition',''),(5,'keep: result',''),(6,'keep: highest','');
INSERT INTO states(worktree_id,check_id,outcome,judged_key,changed_at) VALUES ('w',2,'pass','keep: judged',1);
INSERT INTO views VALUES ('w','s','a',3,'pass',NULL,'',1);
INSERT INTO transitions(worktree_id,check_id,kind,added,removed,revision,at) VALUES ('w',4,'x','','',1,1);
INSERT INTO results VALUES (2,'keep: judged','pass','[]',NULL,'1',1,$OLD),(2,'due','pass','[]',NULL,'1',1,$OLD),(5,'keep: used lately','pass','[]',NULL,'1',1,$NEW);

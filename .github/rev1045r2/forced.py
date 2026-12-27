import json,pathlib,re,subprocess,sys,time
names=['reviewer_first_busy_before_the_group_wait_begins','reviewer_first_busy_after_the_group_wait_has_expired','asking_again_ends_with_the_wait_for_the_groups','a_wait_that_is_over_asks_no_second_time','an_edit_during_a_poll_keeps_the_wait_and_the_hold','a_stop_asks_for_its_groups_again_after_a_withdrawal','withdrawal_during_publication_rejects_all_names','expiry_while_stalled_does_not_queue_later','unchanged_group_names_do_not_authorize_a_changed_policy','identical_end_during_publication_invalidates_the_dispatch']
tag=sys.argv[1];out=pathlib.Path('evidence');errors=[]
for name in names:
 for iteration in range(3 if name.startswith('reviewer_') else 1):
  args=['cargo','test','--locked','-j2','-p','squeal-daemon','--features','dev-harness','--lib',name,'--','--ignored','--test-threads=1','--nocapture'];began=time.monotonic()
  try:
   p=subprocess.run(args,cwd='head/rust',stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=90);code,text=p.returncode,p.stdout
  except subprocess.TimeoutExpired as e:code,text=124,(e.stdout or b'').decode() if isinstance(e.stdout,bytes) else (e.stdout or '')
  (out/(name+'-'+str(iteration)+'.txt')).write_text(text)
  expected_failure=(tag=='base' and name in names[4:6]) or (tag=='head' and name in names[2:4])
  executed=bool(re.search(r'running 1 test\b',text));matched=executed and code==(101 if expected_failure else 0)
  row=dict(tag=tag,name=name,iteration=iteration,exit=code,executed_one=executed,expected_failure=expected_failure,matched=matched,elapsed_s=time.monotonic()-began,args=args)
  print(json.dumps(row),flush=True)
  if not matched:errors.append(row)
assert not errors,errors

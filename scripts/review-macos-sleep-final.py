import subprocess,os,json,pathlib,re
root=pathlib.Path.cwd();out=root/'review-sleep-final';out.mkdir(exist_ok=True)
os.environ['SQUEAL_PEER_NODE']=os.environ['SQUEAL_NODE']
commands=[('publication',['--lib','registration::faults::publication::a_joined_listing_is_still_compared_with_disk'],5),('withdrawn',['--lib','a_withdrawn_key_cannot_spend_and_the_new_failure_can'],5),('lost',['--lib','reread::lost::'],1),('moved',['--lib','a_first_stop_whose_every_read_moves_ends_in_time_and_opens_nothing'],5),('linked',['--test','store_and_engine','linked_backlogs_race_one_slot_then_edits_can_exceed_it'],5)]
rows=[]
for name,args,count in commands:
 for n in range(count):
  p=subprocess.run(['cargo','test','--locked','-j','4','-p','squeal-daemon','--features','dev-harness']+args+['--','--include-ignored','--test-threads=1','--nocapture'],cwd=root/'rust',capture_output=True,text=True)
  text=p.stdout+p.stderr;(out/f'{name}-{n}.log').write_text(text)
  found=re.search(r'test result: (ok|FAILED)\. (\d+) passed; (\d+) failed;',text)
  row=dict(name=name,n=n,code=p.returncode,counts=found.groups() if found else None)
  rows.append(row);print(json.dumps(row),flush=True);(out/'results.json').write_text(json.dumps(rows,indent=2))
  if not found or int(found[2])+int(found[3])==0:raise RuntimeError('no tests selected')
if any(r['code'] for r in rows):raise RuntimeError('targeted test failed; inspect saved logs')

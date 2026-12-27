#!/usr/bin/env python3
"""B: real first-pass hooks, two sessions, read-only store evidence.
The shipping CLI polls Pending internally. No status/run/retry in this case.
"""
import collections
import json
import os
import re
import sqlite3
import time
import traceback
from project_b import Project, RUNNER, PHASE, OUT, emit


def now():
    return time.time_ns() // 1_000_000


class Messages(Project):
    def __init__(self, version, n):
        super().__init__(version, f'B-{n}', 120)
        cfg = json.loads((self.root/'squeal.config.json').read_text())
        cfg['baseline']['onStart'] = 'lookup-then-run-missing'
        self.put('squeal.config.json', json.dumps(cfg))
        self.cmd(['git','add','-A'])
        self.cmd(['git','commit','-qm','first pass with independent module delays'])
        self.sessions = {s: self.env['CLAUDE_CODE_SESSION_ID']+'-'+s for s in ('A','B')}

    def test(self, n):
        text = super().test(n)
        # Inputs are captured at module evaluation, before this per-file delay.
        delay = 30+(n*37)%171
        return text.replace(" fs.appendFileSync(p,JSON.stringify({...fact,phase:'end'",
              f" await new Promise(r=>setTimeout(r,{delay}));\n fs.appendFileSync(p,JSON.stringify({{...fact,phase:'end'")

    def snapshot(self):
        began = now()
        db=self.root/'.git/squeal/store.sqlite'
        if not db.exists():
            return {'begin':began,'at':now(),'keys':[],'known':[],'views':[],'runs':[],'missing_store':True}
        with sqlite3.connect(f'file:{db}?mode=ro',uri=True,timeout=3) as conn:
            conn.row_factory=sqlite3.Row
            conn.execute('BEGIN')
            def read(sql):return [dict(r) for r in conn.execute(sql)]
            keys = read('select path,key,revision,pending from test_file_keys order by path')
            known = read("select c.id,c.test_path as path,k.outcome,k.validity,k.pending_phase,k.observed_at,k.summary,k.fingerprint from known_states k join checks c on c.id=k.check_id where c.kind='test' order by c.test_path")
            views = read("select v.session_id,c.test_path as path,v.outcome,v.fingerprint,v.told_at from consumer_views v join checks c on c.id=v.check_id where c.kind='test' order by v.session_id,c.test_path")
            runs = read('select id,started_at,ended_at,end_state from runs order by rowid')
            turns = read("select key,value from meta where key like 'turn:%'")
        return {'begin':began,'at':now(),'keys':keys,'known':known,'views':views,'runs':runs,'turns':turns}

    def hook(self, session, event='PostToolBatch', edits=()):
        entry = {'PostToolBatch':'post-tool-batch','SessionStart':'session-start','Stop':'stop'}[event]
        payload = {'session_id':self.sessions[session],'cwd':str(self.root),'hook_event_name':event,
                   'tool_calls':[{'tool_name':'Edit','tool_input':{'file_path':str(self.root/f'value_{n:03}.mjs')}} for n in edits]}
        if event=='SessionStart':payload['source']='startup'
        if event=='Stop':payload['stop_hook_active']=False
        return self.cli('hook','claude-code',entry,input=json.dumps(payload),timeout=15)


def text_of(raw):
    def walk(v):
        if isinstance(v,str):return [v]
        if isinstance(v,list):return [s for child in v for s in walk(child)]
        if isinstance(v,dict):
            return [s for k,child in v.items() if k in ('additionalContext','reason','systemMessage','hookSpecificOutput') for s in walk(child)]
        return []
    if not raw['out'].strip():return raw['err'],None
    parsed=json.loads(raw['out'])
    return '\n'.join(walk(parsed))+'\n'+raw['err'],parsed


def words(call, prior, session_id):
    text,decoded=text_of(call['raw'])
    named=[]
    for match in re.finditer(r'^\s*(FAIL|PASS)\s+(?:\[[^\]]+\]\s+)?(tests/test_\d{3}\.test\.mjs)\b',text,re.M):
        word,path=match.groups()
        # The receipt attributes an actual raw word; it never creates that word.
        receipt=next((v for v in call['after']['views'] if v['session_id']==session_id and v['path']==path),None)
        named.append({'path':path,'word':word.lower(),'fingerprint':receipt and receipt['fingerprint'],'source':'named'})
    # A grouped failure still names its files on the indented lines below.
    for group in re.finditer(r'^\s*FAIL\s+(\d+) checks with one error and location[^\n]*\n(.*?)(?=^\s*(?:FAIL|PASS|RESOLVED|STALE)\s+|\Z)',text,re.M|re.S):
        count,body=group.groups()
        paths=set(re.findall(r'^\s+(?:\[[^\]]+\]\s+)?(tests/test_\d{3}\.test\.mjs)\b',body,re.M))
        if len(paths)!=int(count):
            call['failure_group_ambiguity']={'count':int(count),'paths':sorted(paths)}
        for path in sorted(paths):
            receipt=next((v for v in call['after']['views'] if v['session_id']==session_id and v['path']==path),None)
            named.append({'path':path,'word':'fail','fingerprint':receipt and receipt['fingerprint'],'source':'failure-group-files'})
    named=list({(x['path'],x['word']):x for x in named}.values())
    groups=[int(n) for n in re.findall(r'^\s*PASS\s+(\d+) checks? recovered',text,re.M)]
    attributed=[]
    if groups:
        before={v['path']:v for v in call['before']['views'] if v['session_id']==session_id}
        after={v['path']:v for v in call['after']['views'] if v['session_id']==session_id}
        named_pass={x['path'] for x in named if x['word']=='pass'}
        for path,last in prior.items():
            v=after.get(path);old=before.get(path)
            if last['word']=='fail' and path not in named_pass and v and v['outcome']=='pass' and (not old or old['outcome']!='pass' or old['told_at']!=v['told_at']):
                attributed.append({'path':path,'word':'pass','fingerprint':v['fingerprint'],'source':'aggregate-with-receipt'})
        if sum(groups)!=len(attributed):
            call['aggregate_ambiguity']={'raw_count':sum(groups),'attributed':attributed}
    call['text']=text
    call['decoded']=decoded
    call['words']=named+attributed
    return call['words']


def compare(row,p):
    expected=row['plain']['expected']
    saved=row['saved_before_plain']
    actual={x['path']:x['outcome'] for x in saved['known'] if x['validity']=='current'}
    result={'stored_differences':{f:{'stored':actual.get(f),'plain':v} for f,v in expected.items() if actual.get(f)!=v},
            'missing_failures':[],'last_word_differences':[],'duplicates':[],
            'over_budget':[],'parse_ambiguities':[],'latency':[]}
    last={'A':{},'B':{}}; seen={}; calls=row['calls']
    for call in calls:
        session=call['session'];events=words(call,last[session],p.sessions[session])
        if call['event']!='Stop' and call['raw']['seconds']>1.8:result['over_budget'].append({'call':call['index'],'session':session,'event':call['event'],'seconds':call['raw']['seconds']})
        if call.get('aggregate_ambiguity'):result['parse_ambiguities'].append({'call':call['index'],**call['aggregate_ambiguity']})
        if call.get('failure_group_ambiguity'):result['parse_ambiguities'].append({'call':call['index'],**call['failure_group_ambiguity']})
        for event in events:
            path=event['path']
            epoch=sum(path in edit['paths'] and edit['at']<=call['raw']['begin'] for edit in row['edits'])
            event.update(call=call['index'],epoch=epoch,at=call['raw']['begin'])
            if event['word']=='fail':
                key=(session,path,epoch)
                if key in seen:result['duplicates'].append({'session':session,'path':path,'epoch':epoch,'earlier':seen[key],'call':call['index']})
                seen[key]=call['index']
            last[session][path]=event
    for session in ('A','B'):
        for path,want in expected.items():
            word=last[session].get(path)
            if want=='fail' and (not word or word['word']!='fail'):
                result['missing_failures'].append({'session':session,'path':path,'plain':want,'last':word})
            if word and word['word']!=want:
                result['last_word_differences'].append({'session':session,'path':path,'plain':want,'last':word})
        # A stored state's observed_at is a REVISION, never a wall clock.
        # Snapshot timestamps bound when this read-only observer first saw it.
        previous_failure={}
        delivered=set()
        for call in calls:
            if call['session']!=session:continue
            for word in call['words']:
                path=word['path'];outcome=word['word'];fingerprint=word['fingerprint']
                identity=(path,word['epoch'],outcome,fingerprint)
                if identity in delivered:continue
                delivered.add(identity)
                since=previous_failure.get(path,0) if outcome=='pass' else 0
                facts=[]
                for seen_call in calls:
                    if seen_call['index']>call['index']:break
                    for phase in ('before','after'):
                        snap=seen_call[phase]
                        if snap['at']<since:continue
                        for state in snap['known']:
                            if state['path']==path and state['outcome']==outcome and state['fingerprint']==fingerprint:
                                facts.append({'snapshot_at':snap['at'],'observed_revision':state['observed_at'],
                                              'validity':state['validity'],'call':seen_call['index'],'phase':phase})
                if not facts:
                    result['parse_ambiguities'].append({'call':call['index'],'unattributed_word':word})
                    continue
                fact=min(facts,key=lambda x:x['snapshot_at'])
                following=[c for c in calls if c['session']==session and c['raw']['begin']>=fact['snapshot_at']]
                first=following[0] if following else None
                during=fact['call']==call['index'] and fact['phase']=='after'
                count=len([c for c in following if c['index']<=call['index']])
                result['latency'].append({'session':session,'path':path,'epoch':word['epoch'],'outcome':outcome,
                    'fingerprint':fingerprint,'stored_seen':fact,'first_hook':first and first['index'],
                    'first_words':first['words'] if first else [],'told_in_observing_hook':during,
                    'hooks_to_tell':0 if during else count,'telling_hook':call['index']})
                if outcome=='fail':previous_failure[path]=call['raw']['begin']
    stop=next(c for c in calls if c['event']=='Stop')
    earlier=[c for c in calls if c['session']=='A' and c['index']<stop['index']]
    owes=[]
    for state in stop['before']['known']:
        if state['outcome']!='fail' or state['validity']!='current':continue
        told=any(w['path']==state['path'] and w['word']=='fail' and w['fingerprint']==state['fingerprint'] for c in earlier for w in c['words'])
        if not told:owes.append(state)
    decoded=stop['decoded'] or {}
    result['first_stop']={'stored_untold_current_failures':owes,'decision':decoded.get('decision'),
         'has_context':bool(stop['text'].strip()),'seconds':stop['raw']['seconds'],
         'let_through_with_untold':bool(owes) and decoded.get('decision')!='block' and not stop['text'].strip()}
    result['last_words']=last
    return result


def case_b(n,version):
    p=Messages(version,n)
    row={'case':'B','runner':RUNNER,'phase':PHASE,'round':n,'version':version,'calls':[],'edits':[]}
    try:
        row['before_start']=p.trace()
        row['start']=p.start()
        def hook(session,event='PostToolBatch',edits=()):
            call={'index':len(row['calls'])+1,'session':session,'event':event,'before':p.snapshot()}
            call['raw']=p.hook(session,event,edits)
            call['after']=p.snapshot()
            row['calls'].append(call)
        hook('A','SessionStart');hook('B','SessionStart')
        row['before_steps']=p.snapshot()
        sequence=[{0:0},{0:1},{0:2},{1:0,2:0},{1:1},{3:0},{0:1},{4:0,5:0}]
        began=time.monotonic()
        for i,changes in enumerate(sequence):
            due=began+i*.75
            if due>time.monotonic():time.sleep(due-time.monotonic())
            edit={'step':i+1,'at':now(),'values':changes,'paths':[p.path(k) for k in changes]}
            for k,value in changes.items():p.source(k,value)
            edit['saved_at']=now();row['edits'].append(edit)
            hook('A',edits=changes)
            if i%2:hook('B')
        # Snapshot is taken immediately before the shipping Stop, which polls
        # Pending inside the native CLI using the harness exchange protocol.
        hook('A','Stop')
        row['settled']=False
        deadline=time.monotonic()+120
        while time.monotonic()<deadline:
            hook('A');hook('B')
            saved=p.snapshot()
            current={s['path'] for s in saved['known'] if s['validity']=='current' and s['outcome'] in ('pass','fail')}
            if current==set(p.names) and not any(k['pending'] is not None for k in saved['keys']) and all(r['ended_at'] is not None for r in saved['runs']):
                row['settled']=True
                break
            time.sleep(1)
        for _ in range(3):
            time.sleep(1);hook('A');hook('B')
        row['saved_before_plain']=p.snapshot()
        row['trace_before_plain']=p.trace()
        row['plain']=p.plain()
        row['comparison']=compare(row,p)
    except Exception:
        row['error']=traceback.format_exc()
    finally:p.close(f'B-{version}-{n}')
    return row


def main():
    start=int(os.environ.get('PROBE_SHARD','0'))*5
    rounds=2 if PHASE=='pilot' else 5
    for n in range(start+1,start+rounds+1):
        for version in (('base','head') if n%2 else ('head','base')):
            row=case_b(n,version)
            with (OUT/'rows.jsonl').open('a') as f:f.write(json.dumps(row)+'\n')
            c=row.get('comparison',{})
            print(json.dumps({k:row[k] for k in ('case','runner','phase','round','version')}|{'error':row.get('error'),'settled':row.get('settled'),'counts':{k:len(v) for k,v in c.items() if isinstance(v,list)},'first_stop':c.get('first_stop')}),flush=True)
            if row.get('error'):raise SystemExit(1)


if __name__=='__main__':main()

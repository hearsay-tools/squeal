import os,sys,pathlib,tempfile,subprocess,json
repo=pathlib.Path.cwd();rec=repo/'plugins/claude-code/dist/observe/recorder.cjs'
script=r'''
const fs=require('node:fs');const names=['readFileSync','writeFileSync','mkdirSync','rmSync','statSync','readdirSync'];
const signature=names.map(n=>[n,fs[n].name,fs[n].length]);let results=[];
fs.mkdirSync('cache/nested',{recursive:true});
for(const [n,args] of [['writeFileSync',['cache/nested/a','abc']],['readFileSync',['cache/nested/a','utf8']],['mkdirSync',['cache/nested',{recursive:true}]],['readFileSync',[null]],['writeFileSync',['missing/f','x']],['readFileSync',['cache/nested/a',{encoding:'utf8'}]]]){
 try {const v=fs[n].apply({custom:true},args);results.push([n,'return',typeof v,Buffer.isBuffer(v)?v.toString():v])}catch(e){results.push([n,'throw',e.name,e.code])}
}
const start=performance.now(),mem=process.memoryUsage().heapUsed;
for(let i=0;i<10000;i++){fs.writeFileSync('cache/nested/out','mine'+i);if(fs.readFileSync('cache/nested/out','utf8')!=='mine'+i)throw Error('wrong')}
console.log(JSON.stringify({signature,results,ms:performance.now()-start,heapDelta:process.memoryUsage().heapUsed-mem,maxRSS:process.resourceUsage().maxRSS}));
'''
for mode in ['off','on']:
 with tempfile.TemporaryDirectory(prefix='sq1136-fidelity-') as name:
  w=pathlib.Path(name);(w/'obs').mkdir();env={**os.environ};env.pop('NODE_OPTIONS',None);env.pop('SQUEAL_OBSERVE',None)
  args=['node'];
  if mode=='on':args+=['--import',str(rec)];env['SQUEAL_OBSERVE']=json.dumps({'root':str(w),'out':str(w/'obs'),'skip':[],'file':str(w/'a.test.mjs')})
  p=subprocess.run(args+['-e',script],cwd=w,env=env,capture_output=True,text=True)
  print('FIDELITY',json.dumps({'side':sys.argv[1],'mode':mode,'code':p.returncode,'stdout':p.stdout,'stderr':p.stderr}),flush=True)

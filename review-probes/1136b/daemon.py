import os,sys,pathlib,tempfile,subprocess,json,time
side=sys.argv[1];repo=pathlib.Path.cwd(); bundle=repo/'plugins/claude-code'; binary=repo/'review-art/squeal'
cli=['node',str(bundle/'dist/cli/squeal.mjs')] if side=='stable' else [str(binary)]
for shape in ['mkdtemp','fixed']:
    with tempfile.TemporaryDirectory(prefix='sq1136-') as name:
        w=pathlib.Path(name); r=w/'repo';r.mkdir();env={**os.environ,'GIT_NO_REPLACE_OBJECTS':'1','GIT_CONFIG_NOSYSTEM':'1'}
        for k,d in [('HOME','home'),('XDG_RUNTIME_DIR','run'),('XDG_STATE_HOME','state'),('XDG_CACHE_HOME','cache'),('TMPDIR','tmp'),('XDG_CONFIG_HOME','cfg')]:
            (w/d).mkdir(mode=0o700);env[k]=str(w/d)
        env.pop('NODE_OPTIONS',None);env.pop('SQUEAL_OBSERVE',None)
        if side!='stable':env['SQUEAL_RUNNER_HOST']=str(bundle/'dist/cli/squeal.mjs')
        def run(args):return subprocess.run(args,cwd=r,env=env,capture_output=True,text=True,timeout=70)
        run(['git','init','-q']);(r/'node_modules').symlink_to(repo/'node_modules',target_is_directory=True)
        (r/'package.json').write_text('{"name":"review-fixture","type":"module","private":true}')
        (r/'.gitignore').write_text('node_modules/\n.tmp/\n')
        (r/'squeal.config.json').write_text('{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}')
        (r/'vitest.config.mjs').write_text("export default {test:{include:['a.test.mjs'],cache:false,maxWorkers:1}};")
        (r/'.tmp/nested').mkdir(parents=True);(r/'.tmp/nested/old').write_text('old')
        body="const d=fs.mkdtempSync('.tmp/nested/s-');" if shape=='mkdtemp' else "const d='.tmp/nested';"
        end="fs.rmSync(d,{recursive:true});" if shape=='mkdtemp' else ''
        (r/'a.test.mjs').write_text("import {it} from 'vitest';import fs from 'node:fs';it('works',()=>{fs.appendFileSync('../starts','x');fs.mkdirSync('.tmp/nested',{recursive:true});"+body+"fs.writeFileSync(d+'/out','mine');if(fs.readFileSync(d+'/out','utf8')!=='mine')throw Error('wrong');"+end+"});")
        run(['git','add','--all']);run(['git','-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','fixture'])
        try:
            a=run(cli+['start']);b=run(cli+['status','--wait','20000','--json','a.test.mjs']);time.sleep(2);c=run(cli+['status','--json'])
            print('DAEMON_ROW',json.dumps({'side':side,'shape':shape,'starts':len((w/'starts').read_text()) if (w/'starts').exists() else 0,'startCode':a.returncode,'waitCode':b.returncode,'wait':b.stdout,'statusCode':c.returncode,'status':c.stdout,'stderr':a.stderr+b.stderr+c.stderr}),flush=True)
        finally:run(cli+['stop','--until-start'])

from probe import *

def held_host(f):
    hold=f.dir/'host.hold';host=f.dir/'host.mjs';real=f.host
    host.write_text("import fs from'node:fs';while(fs.existsSync("+json.dumps(str(hold))+"))await new Promise(r=>setTimeout(r,10));process.argv[1]="+json.dumps(str(real))+";await import("+json.dumps(str(real))+");")
    f.env['SQUEAL_RUNNER_HOST']=str(host)
    return hold



def fake_vitest(f,shared):
    link=shared/'vitest';real=link.resolve();link.unlink();link.mkdir()
    manifest=(real/'package.json').read_text()
    for child in real.iterdir():
        if child.name!='package.json':(link/child.name).symlink_to(child,target_is_directory=child.is_dir())
    (link/'package.json').write_text(manifest)
    if RUNNER=='nodeTest':
        config=json.loads((f.root/'squeal.config.json').read_text());config['vitest']={'exclude':[]}
        f.put('squeal.config.json',json.dumps(config));f.put('vitest.config.mjs',"export default{test:{include:['v.spec.mjs'],maxWorkers:2,watch:false}};")
        f.put('v.spec.mjs',"import{test,expect}from'vitest';import dep from'review-dep';test('package',()=>expect(dep).toBe(1));")
        f.git('add','squeal.config.json','vitest.config.mjs','v.spec.mjs');f.git('commit','-qm','Vitest lane beside node test')
    return link,manifest


def both_runners(f):
    if RUNNER=='nodeTest':
        config=json.loads((f.root/'squeal.config.json').read_text());config['vitest']={'exclude':[]}
        f.put('squeal.config.json',json.dumps(config));f.put('vitest.config.mjs',"export default{test:{include:['v.spec.mjs'],maxWorkers:2,watch:false}};")
        f.put('v.spec.mjs',"import{test,expect}from'vitest';import dep from'review-dep';test('package',()=>expect(dep).toBe(1));")
    else:
        config=json.loads((f.root/'squeal.config.json').read_text());config['nodeTest']=[dict(name='extra',include=['other/*.test.mjs'])]
        f.put('squeal.config.json',json.dumps(config))
        f.put('other/a.test.mjs',"import test from'node:test';import dep from'review-dep';test('package',()=>{if(dep!==1)throw Error('wrong package')});")
    f.git('add','-A');f.git('commit','-qm','both real runner kinds')

from probe import *

def held_host(f):
    hold=f.dir/'host.hold';host=f.dir/'host.mjs';real=f.host
    host.write_text("import fs from'node:fs';while(fs.existsSync("+json.dumps(str(hold))+"))await new Promise(r=>setTimeout(r,10));process.argv[1]="+json.dumps(str(real))+";await import("+json.dumps(str(real))+");")
    f.env['SQUEAL_RUNNER_HOST']=str(host)
    return hold


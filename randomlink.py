from rv import *
def outside_link(s):
 s.put('src/plugin.mjs','export default (;')
 code=f"const d=fs.mkdtempSync('{s.out}/addon-');fs.symlinkSync(import.meta.dirname+'/src/plugin.mjs',d+'/plugin.mjs');const value=await load(d+'/plugin.mjs');fs.rmSync(d,{{recursive:true}})"
 s.spec('check.test.mjs',[('linkplugin',code)],load)
 if not s.start(10):print('INCOMPLETE',s.tag)
 print('BEFORE',s.tag,s.sq('status','check.test.mjs')[:480]);print('FRESH-INITIAL',s.tag,s.fresh('check.test.mjs'))
 s.edit('linkplugin','check.test.mjs','src/plugin.mjs',limit=4)
 print('CHECK',s.tag,s.sq('status','check.test.mjs')[:480],s.seen())
run(outside_link)

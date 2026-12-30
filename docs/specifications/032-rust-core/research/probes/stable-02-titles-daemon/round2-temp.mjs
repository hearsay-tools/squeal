// Run in a private mount namespace whose /tmp is backed by this job's TMPDIR.
import fs from 'node:fs';
import path from 'node:path';
import {side,fixture,test,write,cell,finish,until,pause}from'./round2-kit.mjs';
const kind=process.env.S5_TEMP_CASE;
try{await cell(kind,kind==='foreign'?[792]:[799],async()=>{
 const f=fixture(`temp-${kind}`,{'test/a.test.mjs':"import os from'node:os';import{execFileSync}from'node:child_process';\n"+test('temp',"const p=os.tmpdir();const st=fs.statSync(p);const made=fs.mkdtempSync(p+'/x-');fs.writeFileSync(process.env.TEMP_MARK,JSON.stringify({temp:p,made,mode:st.mode&511,uid:st.uid,actualUid:process.getuid(),cwd:process.cwd()}));assert.equal(st.uid,process.getuid());assert.equal(st.mode&511,448);assert(!p.startsWith(process.cwd()+'/'));assert.notEqual(p,process.env.CALLER_TEMP);")});
 fs.mkdirSync('/tmp/xdg',{recursive:true,mode:0o700});f.env.XDG_RUNTIME_DIR='/tmp/xdg';f.env.TEMP_MARK=path.join(f.env.TMPDIR,'temp.json');f.env.CALLER_TEMP=f.env.TMPDIR;
 const blocked=`/tmp/squeal-${process.getuid()}`;const info=()=>{const s=fs.statSync(blocked);let names;try{names=fs.readdirSync(blocked);}catch(e){names=e.code;}return{mode:s.mode&511,uid:s.uid,ino:s.ino,names};};
 const before=info(),start=f.cli('start'),run=f.cli('run','--all','--wait','20000'),status=f.cli('status','--full');const marker=fs.existsSync(f.env.TEMP_MARK)?JSON.parse(fs.readFileSync(f.env.TEMP_MARK,'utf8')):null;const stop=f.cli('stop');if(marker)await until(()=>!fs.existsSync(marker.temp),15000);return{uid:process.getuid(),before,start,run,status,marker,stop,tempExistsAfter:marker?fs.existsSync(marker.temp):null,after:info()};
});}finally{await finish();}

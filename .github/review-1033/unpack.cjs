const fs=require('fs'),z=require('zlib'),p=require('path');
const o=JSON.parse(z.gunzipSync(fs.readFileSync('bins/stable/squeal-codex-runtime.json.gz')));console.log('STABLE_KEYS',Object.keys(o));
fs.writeFileSync('evidence/stable-shape.json',JSON.stringify(Object.fromEntries(Object.entries(o).map(([k,v])=>[k,Array.isArray(v)?['array',v.length,v[0]]:typeof v]))));
for(const f of o.files){let dest=p.join('bins/stable',f.path);fs.mkdirSync(p.dirname(dest),{recursive:true});fs.writeFileSync(dest,Buffer.from(f.content??f.data,'base64'));}

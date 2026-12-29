import pathlib as P, subprocess as S, json, shutil
import review1137 as R
root=P.Path(__file__).resolve().parent
bp=root/'rust/crates/squeal-cli/src/lifecycle/remove/blocks.rs'
sp=root/'rust/crates/squeal-cli/src/setup/block.rs'
before={bp:bp.read_text(),sp:sp.read_text()}
baseline=json.loads((root/'baseline.json').read_text())['head']
# Each mutant weakens or disables one newly introduced decision; no product patch is retained.
mutants=[
 ('git-list-success',bp,'if !listed.status.success() {','if false && !listed.status.success() {'),
 ('not-found',bp,'Err(e) if e.kind() == io::ErrorKind::NotFound => continue,','Err(e) if false && e.kind() == io::ErrorKind::NotFound => continue,'),
 ('deduplicate',bp,'if !seen.insert(full.clone()) {','if false && !seen.insert(full.clone()) {'),
 ('nofollow-open',bp,'.union(OFlags::NOFOLLOW)','.union(OFlags::empty())'),
 ('relative-boundary',bp,'return Err(outside());','resolved.push("..");'),
 ('git-directory-boundary',bp,'if part == "/" || part.as_bytes().eq_ignore_ascii_case(b".git") {','if part == "/" {'),
 ('absolute-boundary',bp,'to.strip_prefix(root).map_err(|_| outside())?.to_owned()','to.strip_prefix(root).unwrap_or(to).to_owned()'),
 ('regular-target',bp,'if FileType::from_raw_mode(info.st_mode) != FileType::RegularFile {','if false && FileType::from_raw_mode(info.st_mode) != FileType::RegularFile {'),
 ('single-link',bp,'if !meta.is_file() || meta.nlink() != 1 {','if !meta.is_file() {'),
 ('identity',bp,'if identity(&current) != identity(&meta) {','if false && identity(&current) != identity(&meta) {'),
 ('delete-empty',bp,'if rest.is_empty() {','if false && rest.is_empty() {'),
 ('exclusive-temp',bp,'OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY | OFlags::CLOEXEC,','OFlags::CREATE | OFlags::WRONLY | OFlags::CLOEXEC,'),
 ('complete-write',bp,'out.write_all(rest.as_bytes())?;','let _ = out.write_all(rest.as_bytes());'),
 ('preserve-mode',bp,'out.set_permissions(meta.permissions())?;','// mutation: do not preserve permissions'),
 ('no-block',sp,'return Ok(None);\n    };\n    let end = found.end.ok_or(found.start + 1)?;','return Ok(Some(String::new()));\n    };\n    let end = found.end.ok_or(found.start + 1)?;'),
 ('end-required',sp,'let end = found.end.ok_or(found.start + 1)?;','let end = found.end.unwrap_or(lines.len() - 1);'),
 ('eof-separator',sp,'if start > 0 && lines[start - 1].is_empty() && lines[end + 1..].iter().all(|l| l.is_empty()) {','if start > 0 && lines[start - 1].is_empty() {'),
 ('delete-only-newlines',sp,'if lines.iter().all(|l| l.is_empty()) {','if true {'),
]
def sig(v):return {k:v[k] for k in ['after','outside','other','config_exists','tmp_files']} | {'code':v['result']['code']}
results=[]
for name,path,old,new in mutants:
    for p,t in before.items():p.write_text(t)
    t=path.read_text();assert old in t,(name,old);path.write_text(t.replace(old,new,1))
    p=S.run(['cargo','build','--locked','-j','6','-p','squeal-cli','--bin','squeal'],cwd=root/'rust',stdout=S.PIPE,stderr=S.STDOUT)
    if p.returncode:
        result={'guard':name,'outcome':'BUILD ERROR','output':p.stdout.decode()[-3000:]}
    else:
        bin=root/'bins/mutant';shutil.copy2(root/'rust/target/debug/squeal',bin)
        got=R.edges([str(bin)],name,log=False)
        killed=[c for c in got if sig(got[c])!=sig(baseline[c])]
        # identity/write-error guards need a real concurrent editor or an I/O failure.
        faults=[]
        if name in ['identity','complete-write','exclusive-temp']:
            first=len(R.OUT);R.faults([str(bin)],name);faults=R.OUT[first:]
            for f in faults:
                if name=='identity' and f['fault']=='race' and f['after'] and bytes.fromhex(f['after']['bytes'])!=b'changed by user\n':killed.append('concurrent-editor')
                if name=='complete-write' and f['fault']=='space' and f['before']!=f['after']:killed.append('ENOSPC')
        result={'guard':name,'outcome':'KILLED' if killed else 'SURVIVED','cases':killed,'faults':faults}
    results.append(result);print(json.dumps({'group':'mutation',**result},sort_keys=True),flush=True)
for p,t in before.items():p.write_text(t)
(root/'mutations.json').write_text(json.dumps(results))
print(json.dumps({'group':'mutation-summary','counts':dict(__import__('collections').Counter(x['outcome'] for x in results))}),flush=True)

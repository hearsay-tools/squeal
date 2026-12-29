from pathlib import Path
import subprocess, sys, re, time
root = Path('rust/crates/squeal-engine/src/keying')
files = ['policy.rs', 'reads/memo.rs', 'reads/build.rs', 'reads/sums.rs', 'reads/imports.rs']
original = {f: (root/f).read_text() for f in files}
mutations = []
def add(name, file, before, after):
    assert before in original[file], (name,before)
    mutations.append((name,file,before,after))
for field in ['dependencies','imports']:
    add('memo-'+field,'reads/memo.rs',f'&& saved.key.{field} == {field}', '')
for a,b in [('paths','file.paths'),('hashes','inputs'),('views','views'),('runtime','runtime'),('partial','file.partial'),('refused','file.refused'),('missing','missing'),('aliases','file.aliases')]:
    add('memo-'+a,'reads/memo.rs', f'&& saved.{a} == {b}', '')
add('memo-outside','reads/memo.rs','&& saved.key.outside == file.outside','')
add('memo-declared-count','reads/memo.rs','&& saved.key.declared.len() == file.declared.len()', '')
add('memo-declared-ids','reads/memo.rs', '''&& saved
                .key
                .declared
                .iter()
                .zip(&file.declared)
                .all(|(&id, &p)| self.id(self.names.text(p)).ok() == Some(id))''', '')
add('memo-closure-ids','reads/memo.rs', '''&& saved
                .key
                .closure
                .iter()
                .zip(&file.paths)
                .all(|(entry, &p)| self.fact(p).is_ok_and(|f| f.entry == *entry))''', '')
for field in ['environment','installed','patches','shared','walks']:
    # Ignore only this Common field in the equality, leave all other inputs compared.
    fields = ['environment','installed','patches','shared','walks']
    guard = ' && '.join(f'c.{f} == common.{f}' for f in fields if f != field)
    add('project-'+field,'reads/memo.rs','old.projects.get(name) == Some(&common)', f'old.projects.get(name).is_some_and(|c| {guard})')
add('policy-value','policy.rs','old.inputs.as_ref() != Some(inputs)', 'old.inputs.is_none()')
condition = '''old.inputs.as_ref().is_none_or(|v| match (v.as_object(),inputs.as_object()) {
 (Some(a),Some(b)) => a.len()!=b.len() || a.iter().any(|(k,v)| b.iter().find(|(k2,_)| *k2 == k).map(|(_,v)|v)!=Some(v)),
 _ => v != inputs })'''
add('policy-order','policy.rs','old.inputs.as_ref() != Some(inputs)', condition)
add('policy-name','policy.rs','known.tests.entry(test).or_insert_with(|| {', 'let test = known.tests.keys().next().copied().unwrap_or(test);\n        known.tests.entry(test).or_insert_with(|| {')
add('sum-time-size-record','reads/sums.rs','(known == record).then(|| sha1.clone())','Some(sha1.clone())')
add('sum-disk-stat','reads/imports.rs','known.filter(|(_, record)| stat == Some(record.stat))','known')
add('sum-settled','reads/imports.rs','known.filter(|(_, record)| sums::settled(record, at))','known')
add('partial-file-drain','reads/memo.rs','next: whole.then_some(self)', 'next: Some(self)')
add('partial-graph-drain','reads/memo.rs','let prior = if whole {', 'let prior = if true {')
add('partial-replace','reads/build.rs','if whole {\n        next.graphs = graphs;', 'if true {\n        next.graphs = graphs;')
add('project-validity','reads/memo.rs','old: same.then_some(old)', 'old: Some(old)')
chunk = int(sys.argv[1].split('-')[-1]); chunks = 6
for i,(name,file,before,after) in enumerate(mutations):
    if i % chunks != chunk: continue
    for f,text in original.items(): (root/f).write_text(text)
    (root/file).write_text(original[file].replace(before,after,1))
    started=time.monotonic()
    run = subprocess.run(['timeout','300','cargo','test','--locked','-j','6','-p','squeal-engine','--lib','keying::','--','--test-threads=1'],cwd='rust',stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
    Path(f'/tmp/mutant-{name}.log').write_text(run.stdout)
    failed = re.findall(r'^    (keying::[^\n]+)$', run.stdout, re.M)
    status = 'SURVIVED' if run.returncode == 0 else 'RED' if 'test result: FAILED' in run.stdout else 'BUILD_OR_TIMEOUT'
    print(f'ROW mutant={name} status={status} exit={run.returncode} seconds={time.monotonic()-started:.1f} failed={failed}', flush=True)
    if status == 'BUILD_OR_TIMEOUT': print(run.stdout[-5000:],flush=True)
for f,text in original.items(): (root/f).write_text(text)

import pathlib, subprocess, json, os
root=pathlib.Path.cwd()
base=root/"rust/crates/squeal-daemon/src"
guards=[
 ("point-live-key","inventory/sweep.rs","if !named.exists([key, &file.project, &file.path])? {","if true {"),
 ("whole-live-key","inventory/sweep.rs","if ours && !named {","if ours {"),
 ("only-keyed-files","inventory/sweep.rs","self.files.get(file).is_some_and(|r| r.key.is_some())","self.files.contains_key(file)"),
 ("tentative","inventory/sweep.rs","if self.tentative || self.partial {","if self.partial {"),
 ("partial","inventory/sweep.rs","if self.tentative || self.partial {","if self.tentative {"),
 ("data-version","inventory/mirror.rs","Ok((version, nonce))","Ok((0, nonce))"),
 ("closure-nonce","inventory/mirror.rs","Ok((version, nonce))","Ok((version, None))"),
 ("new-connection","inventory/mirror.rs","    MIRROR.take();","    // mutation: keep old mirror"),
 ("whole-clock","inventory/mirror.rs","if swept.get(project).is_some_and(|at| at.elapsed() < WHOLE) {","if true {"),
 ("keep-whole-journal","journal/mod.rs","&& (self.sweep.is_none() || sweep.is_whole())","&& true"),
 ("defer-whole","journal/batch.rs","Some(s) if !s.is_whole() => s.until(tx, end)?,","Some(s) => s.until(tx, end)?,"),
]
out=root/"results";out.mkdir(exist_ok=True)
selected=os.environ.get("REVIEW_MUTATIONS","").split(',')
for name,path,old,new in guards:
    if selected != [''] and name not in selected: continue
    p=base/path; original=p.read_text(); assert old in original,name
    changed=original
    if name in ['data-version','closure-nonce']:
        changed=changed.replace('let version =','let version: i64 =').replace('let nonce =','let nonce: Option<String> =')
    p.write_text(changed.replace(old,new,1))
    try:
        log=out/f"D-{name}.log"
        with log.open("w") as f:
            r=subprocess.run(["cargo","test","--locked","-j","6","--features","squeal-daemon/dev-harness","-p","squeal-daemon","--lib",("review_guards" if name in ["data-version","closure-nonce"] else "inventory::tests::"),"--","--test-threads=1","--nocapture","--skip","review_c_"],cwd=root/"rust",stdout=f,stderr=subprocess.STDOUT,env={**os.environ,"REVIEW_SERIES":"16"})
        text=log.read_text()
        result="killed" if r.returncode and "test result: FAILED" in text else "survived" if r.returncode==0 else "unverified-build-or-runtime"
        print(json.dumps({"guard":name,"result":result,"exit":r.returncode}),flush=True)
    finally:p.write_text(original)

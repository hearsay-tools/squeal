from pathlib import Path
root=Path('rust/crates/squeal-daemon/src'); p=root/'writer/transaction.rs';s=p.read_text();k='        let tx = match begin(db, self.queue, job.behavior) {';assert s.count(k)==1;s=s.replace(k,'        crate::MOVE.set(false); let timer=Instant::now();\n'+k);k='                    let committed = Instant::now();';assert s.count(k)==1;s=s.replace(k,k+'''
                    if crate::MOVE.get() {
                        use std::io::Write;
                        let elapsed=timer.elapsed().as_nanos();
                        let path=std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join("writer");
                        let mut out=std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
                        writeln!(out,"{} {} {}",elapsed,(committed-before_commit).as_nanos(),db.total_changes()-before).unwrap();
                    }''');p.write_text(s)
p=root/'lib.rs';p.write_text(p.read_text()+'\nthread_local! { static MOVE:std::cell::Cell<bool>=const { std::cell::Cell::new(false) }; }\n');p=root/'registration/drive/git_moves.rs';s=p.read_text().replace('let known = notes::read','crate::MOVE.set(true);let known = notes::read');p.write_text(s)

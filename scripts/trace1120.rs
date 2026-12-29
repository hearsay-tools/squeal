fn trace1120(db: &mut rusqlite::Connection, owner: &'static str) {
    use rusqlite::trace::{TraceEvent,TraceEventCodes};
    use std::{collections::HashMap, io::Write};
    let mut statements=HashMap::<String,(u64,u128)>::new();
    let mut began=None;
    db.trace_v2(TraceEventCodes::SQLITE_TRACE_PROFILE,Some(move |event:TraceEvent<'_>| {
        if let TraceEvent::Profile(stmt,dur)=event {
            let sql=stmt.sql(); let sql=sql.trim_start();
            if sql.starts_with("BEGIN") { statements.clear(); began=Some(std::time::Instant::now()); }
            else if sql.starts_with("COMMIT") || sql.starts_with("ROLLBACK") {
                let Some(t)=began.take() else { return };
                let ms=t.elapsed().as_micros();
                let end=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros();
                let mut top:Vec<_>=statements.iter().map(|(s,(n,d))|(*d,*n,s)).collect();
                top.sort_unstable_by(|a,b| b.cmp(a)); top.truncate(12);
                let path=std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join("slices.log");
                let mut f=std::fs::OpenOptions::new().append(true).create(true).open(path).unwrap();
                let s=format!("{ms} {end} {owner} {} {top:?}\n", dur.as_millis()); f.write_all(s.as_bytes()).unwrap();
            } else if began.is_some() {
                let key=sql.get(..76).unwrap_or(sql);
                let v=if let Some(v)=statements.get_mut(key){v}else{statements.entry(key.to_string()).or_default()};
                v.0+=1; v.1+=dur.as_millis();
            }
        }
    })).unwrap();
}

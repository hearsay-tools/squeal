use rusqlite::{Connection, StatementStatus};
use std::{env,fs,time::Instant};
fn io() -> u64 {
    fs::read_to_string("/proc/self/io").unwrap().lines().find_map(|s|s.strip_prefix("syscr: ")).unwrap().parse().unwrap()
}
fn cpu() -> u64 {
    let stat=fs::read_to_string("/proc/self/stat").unwrap();
    let cols:Vec<_>=stat.rsplit_once(") ").unwrap().1.split_whitespace().collect();
    cols[11].parse::<u64>().unwrap()+cols[12].parse::<u64>().unwrap()
}
fn main() {
    let args:Vec<_>=env::args().collect();
    let db=Connection::open(&args[1]).unwrap();
    db.execute_batch("PRAGMA query_only=ON; PRAGMA cache_size=-2000").unwrap();
    let sql=fs::read_to_string(&args[2]).unwrap();
    let keys:Vec<String>=fs::read_to_string(&args[3]).unwrap().lines().map(str::to_owned).collect();
    let version:String=db.query_row("SELECT sqlite_version()",[],|r|r.get(0)).unwrap();
    println!("SQLITE {version}");
    if args[4]=="1" {
        let mut plan=db.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
        let rows=plan.query_map((1_000_000,"[]",&keys[0]),|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,String>(3)?))).unwrap();
        for row in rows {println!("PLAN {} {:?}",args[2],row.unwrap());}
    }
    let (begin,reads,ticks)=(Instant::now(),io(),cpu());
    let mut ask=db.prepare(&sql).unwrap();
    let mut due=0;
    for key in &keys {
        due+=usize::from(ask.query_row((1_000_000,"[]",key),|r|r.get::<_,bool>(0)).unwrap());
    }
    let row=squeal_json::object!{
        "kind"=>"cost","variant"=>args[2].as_str(),"repeat"=>args[4].as_str(),
        "keys"=>keys.len() as i64,"due"=>due as i64,"seconds"=>begin.elapsed().as_secs_f64(),
        "read_calls"=>(io()-reads) as i64,"cpu_ticks_100hz"=>(cpu()-ticks) as i64,
        "vm_steps"=>ask.get_status(StatementStatus::VmStep) as i64,
        "fullscan_steps"=>ask.get_status(StatementStatus::FullscanStep) as i64
    };
    println!("{}",squeal_json::to_string(&row));
}

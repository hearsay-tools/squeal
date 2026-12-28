//! Independent 032-1091 gateway experiment. Installed as an integration test by the workflow.
#[path = "remote/agent37/servers.rs"]
mod servers;
use squeal_remote::{provider::RemoteTunnel, providers::{agent37::{TunnelOptions, open_tunnel, websocket::{accept_of, FrameDecoder}}, proxy::ProxyChoice}};
use squeal_worktree::WorktreeEnv;
use std::{collections::BTreeMap, fs, io::{Read, Write}, net::{TcpListener, TcpStream, Shutdown}, sync::{Arc, atomic::{AtomicBool, AtomicUsize, Ordering}}, thread, time::{Duration, Instant}};

fn resources() -> (usize, usize) {
    let threads = fs::read_dir("/proc/self/task").unwrap().count();
    let sockets = fs::read_dir("/proc/self/fd").unwrap().flatten().filter(|f| fs::read_link(f.path()).is_ok_and(|p| p.to_string_lossy().starts_with("socket:"))).count();
    (threads, sockets)
}
fn next(seed: &mut u64) -> usize { *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1); (*seed >> 32) as usize }

#[test]
fn independent_gateway_sequences() {
    let base = std::env::var("REVIEW_VERSION").unwrap() == "base";
    let pilot = std::env::var("REVIEW_PHASE").unwrap() == "pilot";
    let shard: usize = std::env::var("REVIEW_SHARD").unwrap_or("0".into()).parse().unwrap();
    let only = std::env::var("REVIEW_CASE").ok().map(|n| n.parse::<usize>().unwrap());
    let count = if only.is_some() {1} else if pilot { 4 } else { 40 };
    let mut faults = 0;
    let mut seed = 1091 + shard as u64;
    for round in 0..count {
        let case = only.unwrap_or_else(|| if pilot { [1, 6, 16, 5][round] } else { (round + shard * 7) % 20 });
        let retries = match case { 1|11|14|16|17 => 1, 2 => 3, 3 => 20, 4 => next(&mut seed)%21, 7 => 2, 8 => 1, 5 => 100, _ => 0 };
        let dir = tempfile::tempdir().unwrap();
        let ca = dir.path().join("ca");
        let tls = servers::Tls::new(&ca);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let before = resources();
        let stop = Arc::new(AtomicBool::new(false));
        let requests = Arc::new(AtomicUsize::new(0));
        let payloads = Arc::new(AtomicUsize::new(0));
        let (done, asked, sent) = (stop.clone(), requests.clone(), payloads.clone());
        let job = thread::spawn(move || {
            if case == 19 { return; }
            let end = Instant::now()+Duration::from_secs(16);
            while !done.load(Ordering::Acquire) && Instant::now()<end {
                let Ok((tcp,_)) = listener.accept() else { thread::sleep(Duration::from_millis(2)); continue; };
                tcp.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
                tcp.set_write_timeout(Some(Duration::from_millis(200))).unwrap();
                if case == 12 { drop(tcp); continue; }
                let mut s = tls.wrap(tcp);
                let mut h = vec![];
                while !h.ends_with(b"\r\n\r\n") { let mut b=[0]; if s.read_exact(&mut b).is_err() { break; } h.push(b[0]); }
                if !h.ends_with(b"\r\n\r\n") { continue; }
                let n = asked.fetch_add(1,Ordering::AcqRel);
                if case == 13 { let _ = s.write_all(b"HTTP/1.1 101\r\n"); let _=s.flush(); continue; }
                let code = if n < retries { [502,503,504][n%3] } else { match case {6=>401,7=>403,8=>404,9=>407,_=>101} };
                let text = String::from_utf8_lossy(&h);
                let key = text.lines().find_map(|l| l.strip_prefix("Sec-WebSocket-Key: ")).unwrap();
                let accept = if case == 10 { "wrong".into() } else { accept_of(key.trim()) };
                let answer = format!("HTTP/1.1 {code} ignored-secret\r\nSec-WebSocket-Accept: {accept}\r\n\r\n");
                if case==15 || case==18 { thread::sleep(Duration::from_millis(if case==15 {800} else {1100})); }
                if case==11 {
                    for part in answer.as_bytes().chunks(3) { if s.write_all(part).and_then(|_|s.flush()).is_err() {break;} thread::sleep(Duration::from_millis(1)); }
                } else if s.write_all(answer.as_bytes()).and_then(|_|s.flush()).is_err() { continue; }
                if code != 101 || case == 10 {continue;}
                let mut decoder=FrameDecoder::default();
                let mut bytes=Vec::new();
                let until=Instant::now()+Duration::from_secs(2);
                while bytes.len()<15 && Instant::now()<until {
                    let mut b=[0;512]; let Ok(n)=s.read(&mut b) else {continue;}; if n==0 {break;}
                    for f in decoder.push(&b[..n]).unwrap() { if f.opcode==2 {bytes.extend(f.payload);} }
                }
                if bytes==b"SSH-2.0-review!" { sent.fetch_add(1,Ordering::AcqRel); }
                let _=s.write_all(&[136,2,3,232]); let _=s.flush();
            }
        });
        let vars=BTreeMap::from([
            ("PATH".into(),"/usr/bin:/bin".into()), ("HOME".into(),dir.path().as_os_str().to_owned()),
            ("AGENT37_API_KEY".into(),"stand-in-only".into()), ("NODE_EXTRA_CA_CERTS".into(),ca.as_os_str().to_owned())]);
        let env=WorktreeEnv::new(dir.path().into(),dir.path().into(),dir.path().into(),"/usr/bin/git".into(),None,vars).unwrap();
        let mut o=TunnelOptions::new("127.0.0.1"); o.port=port; o.proxy=ProxyChoice::Direct;
        o.connect_timeout=Duration::from_millis(if matches!(case,3|4) {12000} else if matches!(case,2|7) {3000} else {1000});
        o.close_timeout=Duration::from_millis(100);
        let started=Instant::now();
        let mut tunnel=open_tunnel(o,&env).unwrap();
        let mut ssh=TcpStream::connect(tunnel.local_addr()).unwrap();
        ssh.write_all(b"SSH-2.0-review!").unwrap();
        let cancel_at=20+next(&mut seed)%400;
        let mut cancelled=false;
        if case==16 || case==17 {thread::sleep(Duration::from_millis(cancel_at as u64)); if case==16 {let _=tunnel.close();} else {let _=ssh.shutdown(Shutdown::Both);} cancelled=true;}
        let result=tunnel.wait();
        let elapsed=started.elapsed().as_millis();
        let text=match result {Ok(note)=>note.unwrap_or_default(),Err(e)=>e.to_string()};
        drop(ssh); drop(tunnel);
        stop.store(true,Ordering::Release); job.join().unwrap();
        thread::sleep(Duration::from_millis(40));
        let after=resources(); let req=requests.load(Ordering::Acquire); let payload=payloads.load(Ordering::Acquire);
        let ready=matches!(case,0|1|2|3|4|11|14|15);
        let fault=if ready {payload!=1 || req!=retries+1} else if cancelled {elapsed>cancel_at as u128+300 || payload!=0} else if case==5 || case==18 {elapsed<950 || elapsed>1450 || payload!=0} else {payload!=0 || req>retries+1 || elapsed>(retries as u128*500+700)};
        let fault=fault || after.0>before.0 || after.1>before.1 || text.contains("ignored-secret") || text.contains("stand-in-only");
        faults+=usize::from(fault);
        eprintln!("REVIEW_A round={} case={case} retries={retries} requests={req} payloads={payload} ms={elapsed} before={before:?} after={after:?} fault={fault} text={text:?}",round+shard*40);
    }
    eprintln!("REVIEW_A_SUMMARY version={} rounds={count} faults={faults}",if base {"base"} else {"head"});
    assert!(base || faults==0,"{faults} independent gateway faults");
}

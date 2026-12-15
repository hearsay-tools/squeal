use std::process::Command;
const DRIVER: &str = env!("CARGO_BIN_EXE_squeal-dev");

#[test]
fn remote_tunnel_diagnostics_are_not_on_the_stream() {
    for (id, code) in [("bad!", 2), ("example", 255)] {
        let output = Command::new(DRIVER)
            .env_clear()
            .env("HOME", tempfile::tempdir().unwrap().path())
            .args(["remote-tunnel", "agent37", id])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code));
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
}

use super::fixture::*;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::fs::PermissionsExt,
    process::Stdio,
};

// The daemon must choose its *own* executable, not the caller or JS bundle.
// Capture bootstrap's SSH argv and replay its ProxyCommand with a loopback port.
#[test]
#[ignore = "requires SQUEAL_NODE and openssl for a temporary test certificate"]
fn daemon_generated_proxy_bridges_binary_frames() {
    let tmp = repo();
    let home = tmp.path().canonicalize().unwrap();
    let root = home.join("repo");
    let node = std::env::var("SQUEAL_NODE").unwrap();
    let config = home.join(".config/squeal");
    fs::create_dir_all(&config).unwrap();
    fs::create_dir(root.join("node_modules")).unwrap();
    fs::write(
        root.join("squeal.config.json"),
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}]}"#,
    )
    .unwrap();
    fs::write(
        home.join("ext"),
        "[server]\nsubjectAltName=IP:127.0.0.1\nbasicConstraints=CA:FALSE\n",
    )
    .unwrap();
    assert!(
        Command::new("openssl")
            .current_dir(&home)
            .args([
                "req",
                "-x509",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-days",
                "1",
                "-keyout",
                "key",
                "-out",
                "cert",
                "-subj",
                "/CN=localhost",
                "-config",
                "ext",
                "-extensions",
                "server"
            ])
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success()
    );
    let mut mock = Command::new(&node)
        .current_dir(&home)
        .args(["-e", MOCK])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut ports = BufReader::new(mock.stdout.take().unwrap())
        .lines()
        .map(|l| l.unwrap());
    let (api, ws) = (ports.next().unwrap(), ports.next().unwrap());
    let lane = squeal_json::object! {"provider"=>"agent37","providerConfig"=>squeal_json::object!{"apiBaseUrl"=>format!("http://127.0.0.1:{api}"),"tunnelHostTemplate"=>"127.0.0.{id}","apiKeyEnv"=>"MOCK_KEY"},"runners"=>squeal_json::array!["node-test"],"planning"=>"remote","lanes"=>"all","whenLost"=>"not-run"};
    let pools =
        squeal_json::object! {"repositories"=>squeal_json::object!{root.to_str().unwrap()=>lane}};
    fs::write(config.join("pools.json"), squeal_json::to_string(&pools)).unwrap();
    let ssh = home.join("ssh");
    fs::write(
        &ssh,
        r#"#!/bin/sh
for arg; do case "$arg" in ProxyCommand=*) echo "${arg#ProxyCommand=}" > "$HOME/proxy";; esac; done
exit 255
"#,
    )
    .unwrap();
    fs::set_permissions(ssh, fs::Permissions::from_mode(0o755)).unwrap();
    let d = Daemon::init(&root);
    let reg = client(
        &root,
        "register",
        &[
            &d.server,
            root.to_str().unwrap(),
            home.to_str().unwrap(),
            "/usr/bin/git",
            &node,
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../plugins/claude-code/dist/cli/squeal.mjs"
            ),
        ],
        &format!("PATH={}:/usr/bin:/bin\0MOCK_KEY=fixture\0", home.display()),
    );
    assert!(reg.get("registration").is_some(), "{reg}");
    let path = home.join("proxy");
    wait(|| fs::metadata(&path).is_ok_and(|m| m.len() > 0));
    let proxy = fs::read_to_string(path).unwrap();
    assert!(
        proxy.contains("squeal-dev") && !proxy.contains("fixture"),
        "{proxy}"
    );
    let mut child = Command::new("/bin/sh")
        .env_clear()
        .current_dir(&home)
        .env("HOME", &home)
        .env("MOCK_KEY", "fixture")
        .env("NODE_EXTRA_CA_CERTS", home.join("cert"))
        .args(["-c", &format!("exec {} --port {ws}", proxy.trim())])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(&[0, 255, 42]).unwrap();
    wait(|| child.try_wait().unwrap().is_some());
    let output = child.wait_with_output().unwrap();
    mock.kill().unwrap();
    mock.wait().unwrap();
    d.shutdown();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(output.stdout, [0, 255, 42]);
    assert!(!String::from_utf8_lossy(&output.stderr).contains("fixture"));
}
const MOCK: &str = r#"
const fs=require('fs'), crypto=require('crypto');
const api=require('http').createServer((req,res)=>{req.resume();res.end(JSON.stringify({id:'1',status:'running'}))});
const ws=require('https').createServer({cert:fs.readFileSync('cert'),key:fs.readFileSync('key')});
ws.on('upgrade',(req,s)=>{
 if(req.headers['x-agent37-key']!=='fixture')return s.destroy();
 const accept=crypto.createHash('sha1').update(req.headers['sec-websocket-key']+'258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
 s.write(`HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
 let b=Buffer.alloc(0);s.on('data',d=>{b=Buffer.concat([b,d]);if(b.length>=9 && !s.writableEnded) s.end(Buffer.from([130,3,b[6]^b[2],b[7]^b[3],b[8]^b[4],136,2,3,232]))});
});
api.listen(0,'127.0.0.1',()=>{console.log(api.address().port);ws.listen(0,'127.0.0.1',()=>console.log(ws.address().port))});
setTimeout(()=>process.exit(),45000);
"#;

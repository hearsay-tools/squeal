use super::*;
use std::process::Command;

#[test]
fn provider_api_and_proxy_hosts_match_live_node() {
    let hosts = [
        "pve／.example",
        "pve.0x10000000000000000",
        "pve.0x",
        "pve.0xfacez",
        "bad.123",
        "foo.com",
        "bad.%2F",
        "bad.%25",
        "bad.%00",
        "bad.%EF%BC%8F",
        "bad.％",
        "bad.：",
        "bad.＃",
        "bad.℀",
        "bad.\u{0378}",
        "bad.\u{fffd}",
        "bad.\u{E000}",
        "bad.\u{fdd0}",
        "bad.\u{0301}a",
        "bad.\u{200d}a",
        "a\u{200c}b.net",
        "bücher.de",
        "faß.example",
        "例え。テスト",
        "中文.中国",
        "☃.net",
        "münchen.example",
        "xn--bcher-kva.de",
        "مثال.إختبار",
        "aאa",
        "א1٠",
        "क्\u{200d}ष",
        "مث\u{200c}ال",
        "pve．１２",
        "pve.⁴",
        "pve.1\u{200b}",
        "pve.０ｘＦＦ",
        "127。0。０。１",
        "０ｘＦＦ",
        "0xFFFFFFFF",
        "0x100000000",
        "0x10000000000000000",
        "0x00000000000000001",
        "09",
        "[::1]:8006",
        "box.example/api",
        "box.example?query",
        "box.example#fragment",
        ":password@box.example",
        "user@box.example",
    ];
    let urls = hosts.map(|h| format!("https://{h}"));
    let result = Command::new("node")
        .args([
            "-e",
            r#"
        for (const input of process.argv.slice(1)) {
            try {
                const u = new URL(input);
                const clean = !u.username && !u.password && !u.search && !u.hash;
                const http = ['http:', 'https:'].includes(u.protocol);
                console.log([http && !u.username, clean && u.protocol === 'https:',
                  http && clean && !!u.hostname && u.pathname === '/'].map(Number).join(''));
            } catch { console.log('000'); }
        }"#,
        ])
        .args(&urls)
        .output();
    if matches!(&result, Err(e) if e.kind()==std::io::ErrorKind::NotFound) {
        return;
    }
    let result = result.unwrap();
    assert!(result.status.success());
    let output = String::from_utf8(result.stdout).unwrap();
    assert_eq!(output.lines().count(), hosts.len());
    let mut differences = Vec::new();
    for (url, expected) in urls.iter().zip(output.lines()) {
        let quoted = squeal_json::quote(url);
        let settings = parse_settings(&format!(
            r#"{{"repositories":{{
            "api":{{"provider":"agent37","providerConfig":{{"apiBaseUrl":{quoted}}}}},
            "secure":{{"provider":"proxmox","providerConfig":{{"apiUrl":{quoted},"pveNode":"pve","template":100,"pool":"test"}}}},
            "proxy":{{"provider":"agent37","providerConfig":{{"proxy":{quoted}}}}},
            "pve_proxy":{{"provider":"proxmox","providerConfig":{{"apiUrl":"https://pve","pveNode":"pve","template":100,"pool":"test","proxy":{quoted}}}}}
        }}}}"#
        ));
        for (name, index) in [("api", 0), ("secure", 1), ("proxy", 2), ("pve_proxy", 2)] {
            if settings.repositories.get(name).is_some() != (expected.as_bytes()[index] == b'1') {
                differences.push((url, name));
            }
        }
    }
    assert!(differences.is_empty(), "{differences:?}");
}

#[test]
fn invalid_host_drops_only_its_lane_even_without_node_installed() {
    let settings = parse_settings(
        r#"{"repositories":{
        "mapped":{"provider":"agent37","providerConfig":{"apiBaseUrl":"https://pve／.example"}},
        "overflow":{"provider":"agent37","providerConfig":{"apiBaseUrl":"https://pve.0x10000000000000000"}},
        "international":{"provider":"agent37","providerConfig":{"apiBaseUrl":"https://bücher.example"}}
    }}"#,
    );
    assert_eq!(settings.repositories.iter().len(), 1);
    assert!(settings.repositories.get("international").is_some());
    assert_eq!(settings.problems.len(), 2);
    for (name, problem) in ["mapped", "overflow"].iter().zip(settings.problems) {
        assert_eq!(
            problem,
            format!(
                r#""repositories[{name}]" "apiBaseUrl" must be an http: or https: URL with no credential; it is left out"#
            )
        );
    }
}

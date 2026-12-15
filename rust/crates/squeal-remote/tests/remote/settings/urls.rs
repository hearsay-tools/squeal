use super::*;
use std::process::Command;

fn corpus() -> Vec<String> {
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
        "faß.de",
        "π.example",
        "παράδειγμα.δοκιμή",
        "उदाहरण.परीक्षा",
        "xn--r8jz45g.xn--zckzah",
        "xn--fa-hia.de",
        "xn--bcher-k%EF%BD%96a.de",
        "xn--%EF%BD%81.com",
        "foo.é",
        "مثالa.إختبار",
        "127.0.0.1:65536",
        "[::1]:65535",
        "[::1]:00080",
        "[::ffff:192.0.2.128]",
        "[::ffff:300.0.2.128]",
        "[::1%25lo0]",
        "a..b.",
        "",
        "user:password@box.example",
        "@box.example",
        ":@box.example",
        "box.example/a/..",
        "box.example/%2E%2e",
        "box.example/./",
        "box.example//",
        "box.example?#",
        "box.example?",
        "box.example#",
        "box.example:65536",
        "box.example:bad",
        "box.example:",
        "box.example/with spaces",
        "box.example/\t",
        "例え。テスト",
        "中文.中国",
        "☃.net",
        "münchen.example",
        "xn--ａ.com",
        "xn--a.é",
        "xn--bcher-kｖa.de",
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
    let mut urls = hosts.map(|h| format!("https://{h}")).to_vec();
    // Numeric syntax, including overflow, forces IPv4 validation of every part.
    for prefix in ["", "pve.", "127.", "127.0.0.", "127.0.0.1."] {
        for suffix in [
            "0",
            "1",
            "255",
            "256",
            "65535",
            "65536",
            "16777215",
            "16777216",
            "4294967295",
            "4294967296",
            "18446744073709551616",
            "0777",
            "08",
            "019",
            "0x",
            "0x0",
            "0xFF",
            "0x100",
            "0XFFffFFff",
            "0x100000000",
            "0x10000000000000000",
            "0x00000000000000001",
            "0xffg",
            "０ｘＦＦ",
            "１２",
            "%31",
        ] {
            urls.push(format!("https://{prefix}{suffix}"));
        }
    }
    for scheme in ["http", "HTTPS", "ftp", "file", "ws", "https+unix"] {
        for rest in ["//box", "//user@box", "//box/?#", "box", r"\\box"] {
            urls.push(format!("{scheme}:{rest}"));
        }
    }
    urls.sort();
    urls.dedup();
    urls
}

fn live_node(urls: &[String]) -> Option<(String, Vec<String>)> {
    let result = Command::new("node")
        .args([
            "-e",
            r#"
        console.log(process.version);
        for (const input of process.argv.slice(1)) {
            try {
                if (/\p{Cc}/u.test(input)) throw new Error('not plainString');
                const u = new URL(input);
                const clean = !u.username && !u.password && !u.search && !u.hash;
                const http = ['http:', 'https:'].includes(u.protocol);
                console.log([http && !u.username, clean && u.protocol === 'https:',
                  http && clean && !!u.hostname && u.pathname === '/'].map(Number).join(''));
            } catch { console.log('000'); }
        }"#,
        ])
        .args(urls)
        .output();
    if matches!(&result, Err(e) if e.kind()==std::io::ErrorKind::NotFound) {
        return None;
    }
    let result = result.unwrap();
    assert!(result.status.success());
    let output = String::from_utf8(result.stdout).unwrap();
    let mut lines = output.lines();
    let version = lines.next().unwrap().to_owned();
    assert_eq!(lines.clone().count(), urls.len());
    Some((version, lines.map(String::from).collect()))
}

fn lanes(url: &str) -> RemoteSettings {
    let quoted = squeal_json::quote(url);
    parse_settings(&format!(
        r#"{{"repositories":{{
            "api":{{"provider":"agent37","providerConfig":{{"apiBaseUrl":{quoted}}}}},
            "secure":{{"provider":"proxmox","providerConfig":{{"apiUrl":{quoted},"pveNode":"pve","template":100,"pool":"test"}}}},
            "proxy":{{"provider":"agent37","providerConfig":{{"proxy":{quoted}}}}},
            "pve_proxy":{{"provider":"proxmox","providerConfig":{{"apiUrl":"https://pve","pveNode":"pve","template":100,"pool":"test","proxy":{quoted}}}}}
        }}}}"#
    ))
}

#[test]
fn provider_api_and_proxy_hosts_match_live_node() {
    let urls = corpus();
    let Some((version, results)) = live_node(&urls) else {
        return;
    };
    let mut differences = Vec::new();
    for (url, expected) in urls.iter().zip(results) {
        let settings = lanes(url);
        for (name, index) in [("api", 0), ("secure", 1), ("proxy", 2), ("pve_proxy", 2)] {
            if settings.repositories.get(name).is_some() != (expected.as_bytes()[index] == b'1') {
                differences.push((url, name));
            }
        }
    }
    assert!(differences.is_empty(), "{version}: {differences:?}");
    eprintln!(
        "{version}: {} URLs matched across all four provider fields",
        urls.len()
    );
}

#[test]
fn idna_rejects_both_hosts_on_which_the_two_node_versions_disagree() {
    // One invalid ASCII A-label and one mixed-direction label. There is no
    // common Node verdict here. Keep url's validation rather than special cases.
    let urls: [String; 2] = ["https://xn--a.com".into(), "https://aא.é".into()];
    for url in &urls {
        let settings = lanes(url);
        assert!(settings.repositories.is_empty(), "{url}");
        assert_eq!(settings.problems.len(), 4);
    }
    let Some((version, results)) = live_node(&urls) else {
        return;
    };
    match version.as_str() {
        "v22.19.0" => assert_eq!(results, ["000", "111"]),
        "v26.13.0" => assert_eq!(results, ["111", "000"]),
        _ => (), // Only the two reference builds have pinned observations.
    }
}

#[test]
fn mapped_a_labels_are_validated_in_all_four_fields_even_without_node() {
    for (host, valid) in [
        ("xn--ａ.com", false),
        ("xn--a.é", false),
        ("xn--bcher-kｖa.de", true),
        ("xn--bcher-kva.de", true),
    ] {
        let settings = lanes(&format!("https://{host}"));
        let accepted = if valid { 4 } else { 0 };
        assert_eq!(settings.repositories.iter().len(), accepted, "{host}");
        assert_eq!(settings.problems.len(), 4 - accepted, "{host}");
    }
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

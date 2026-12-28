use std::net::IpAddr;

/// The words a provider, SSH or the proxy gave, without the addresses in them: a pool's reason
/// reaches commands, status and the daemon log. The pool's own name says which machine it was.
pub(super) fn masked(text: &str) -> String {
    let edge = |c: char| c.is_whitespace() || "()[]\"',;".contains(c);
    let parts = text.split_inclusive(edge).map(|part| {
        let word = part.trim_end_matches(|c| edge(c) || c == ':' || c == '.');
        (word, &part[word.len()..])
    });
    let parts = parts.collect::<Vec<_>>();
    let word = |i: usize| parts.get(i).map_or("", |(w, _)| *w);
    let hidden = |i: usize| {
        !word(i).is_empty()
            && (address(word(i))
                // SSH's own phrases also name a host without a dot.
                || i > 0 && word(i - 1) == "hostname"
                || word(i + 1) == "port" && word(i + 2).parse::<u16>().is_ok())
    };
    let shown = |(i, (word, end)): (usize, &(&str, &str))| {
        format!("{}{end}", if hidden(i) { "<host>" } else { word })
    };
    parts.iter().enumerate().map(shown).collect()
}

fn address(word: &str) -> bool {
    const FILES: [&str; 14] = [
        "json", "toml", "yaml", "yml", "js", "mjs", "cjs", "ts", "py", "sh", "cfg", "lock", "log",
        "sqlite",
    ];
    let port = |(host, port): (&str, &str)| !host.is_empty() && port.parse::<u16>().is_ok();
    // `vitest@4.1.0` is no login.
    let login = |(_, host): (&str, &str)| !version(host);
    let host = word.split('/').next().unwrap_or_default();
    let label =
        |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || "-_".contains(c));
    word.contains("://")
        || word.parse::<IpAddr>().is_ok()
        || word.rsplit_once(':').is_some_and(port)
        || word.rsplit_once('@').is_some_and(login)
        // A version ends with a number, a file with a known ending.
        || host.split('.').all(label)
            && host.rsplit_once('.').is_some_and(|(_, last)| {
                last.starts_with(|c: char| c.is_alphabetic()) && !FILES.contains(&last)
            })
}

/// `1`, `1.2`, `1.2.3`, `1.2.3-pre` or `1.2.3+build`. A dot after that can be a host's.
fn version(word: &str) -> bool {
    let (numbers, more) = match word.split_once(['-', '+']) {
        Some((numbers, more)) => (numbers, Some(more)),
        None => (word, None),
    };
    let number = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let tag = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-+".contains(c))
    };
    let count = numbers.split('.').count();
    numbers.split('.').all(number) && more.map_or(count <= 3, |m| count == 3 && tag(m))
}

#[test]
fn a_reason_keeps_its_words_and_loses_every_address() {
    for (text, shown) in [
        (
            "could not provide Node v26.13.0 on node@abc.guest.example: squeal remote-tunnel: tunnel to abc-22022.guest.example: refused: HTTP 502 until the time was up",
            "could not provide Node v26.13.0 on <host>: squeal remote-tunnel: tunnel to <host>: refused: HTTP 502 until the time was up",
        ),
        (
            "tunnel to a.example.org:443: proxy 10.0.0.1:3128 refused CONNECT a.example.org:443: 407",
            "tunnel to <host>: proxy <host> refused CONNECT <host>: 407",
        ),
        (
            "ssh: connect to host box port 22: Connection refused",
            "ssh: connect to host <host> port 22: Connection refused",
        ),
        (
            "ssh: Could not resolve hostname box: Name or service not known",
            "ssh: Could not resolve hostname <host>: Name or service not known",
        ),
        (
            "GET https://u:p@pve.example:8006/api2 (fe80::1, [::1]:22, 192.168.1.4)",
            "GET <host> (<host>, [<host>]:22, <host>)",
        ),
        (
            "the host ended: vitest@4.1.0 of squeal.config.json exited 255; no free port",
            "the host ended: vitest@4.1.0 of squeal.config.json exited 255; no free port",
        ),
    ] {
        assert_eq!(masked(text), shown);
    }
}

/// A name can begin as a version does. Only a whole version stays, and in doubt none does.
#[test]
fn a_login_is_hidden_and_only_a_whole_version_stays() {
    for version in [
        "1",
        "1.2",
        "1.2.3",
        "1.2.3-pre",
        "1.2.3+build",
        "1.2.3-pre-2+b",
    ] {
        let text = format!("vitest@{version} exited 255");
        assert_eq!(masked(&text), text);
    }
    for host in [
        "123-worker.example.org",
        "123-worker",
        "1.example.org",
        "1.2.example.org",
        "1.2.3.example.org",
        "1.2.3-worker.example.org",
        "1.2.3+worker.example.org",
        "1.2.3-pre.1",
        "1.2.3-",
        "1.2-pre",
        "1.2.3.4",
        "999.2.3.4",
        "1.2.3:22",
        "123-worker.example.org:/srv/a.js",
        "1..2",
        "box",
    ] {
        let text = format!("node@{host}: Permission denied (publickey).");
        assert_eq!(masked(&text), "<host>: Permission denied (publickey).");
    }
}

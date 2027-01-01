import sys
f = sys.argv[1]; s = open(f).read()
def r(a, b):
    global s
    assert s.count(a) == 1, (s.count(a), a)
    s = s.replace(a, b)
r('    n=$(($(/usr/bin/wc -l < "$0.calls")))\n', '    n=$(($(/usr/bin/wc -l < "$0.calls")))\n    echo "$n:$PPID:$(echo "$*" | /usr/bin/tr " " "_")" >> "$0.args"\n')
r('''    assert!(reply.is_err(), "{published} publications in {took:?}");
''', '''    println!(
        "GITCALLS {}",
        fs::read_to_string(p.file(".args")).unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ")
    );
    if let Ok(reply) = reply {
        let (report, text) = told(reply);
        let now = p.published();
        println!(
            "ANSWERED published={published} took={took:?} confirmed={} recorded={} calls={} target_is_last={} text={:?}",
            text.contains(CONFIRMED), text.contains(RECORDED), p.calls(),
            now.0 == squeal_store::layout::worktree_id_of_real_path(p.f.settings.root.to_str().unwrap()),
            text.chars().take(700).collect::<String>()
        );
        // Delivered: nothing more. Not delivered: once more, and then nothing.
        if std::env::var("PROBE_LOSE").is_ok() {
            vote(&p.f, &p.id, &hook, report, false);
            let (_, again) = told(p.batch());
            println!("AGAIN confirmed={} recorded={}", again.contains(CONFIRMED), again.contains(RECORDED));
        } else {
            vote(&p.f, &p.id, &hook, report, true);
        }
        p.silent();
        println!("ONCE");
        return;
    }
''')
open(f, "w").write(s)

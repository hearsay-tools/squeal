//! What a run left behind is ended before its caller hears of the answer.
use super::*;
use crate::leftovers::{Mark, VARIABLE};

fn marks(runner: HostRunner) -> Marks {
    let launch = Launch {
        program: "/no/node".into(),
        cli: "/no/cli".into(),
        cwd: "/some/tree".into(),
        temp: "/tmp".into(),
        env: Default::default(),
        nice: 0,
        sweeps: true,
    };
    Marks::of(&launch, runner).unwrap()
}
/// Answers each run with the pid of a process that carries `mark`. A new child
/// has no mark of its own up to its last exec, so `is` waits for that.
fn leaves(marks: Marks, mark: &Mark, trap: &str, body: &str) -> Client {
    let mut client = peer(&format!(
        r#"
        is() {{ until /usr/bin/grep -qs "^$1" /proc/${{2:-$!}}/cmdline; do /bin/sleep 0.01; done; }}
        leave() {{ {VARIABLE}='{}' /bin/sh -c "{trap}exec /bin/sleep 60" </dev/null >/dev/null 2>&1 & is /bin/sleep; }}
        {body}
        "#,
        mark.value()
    ));
    client.marks = Some(marks);
    client
}
/// Every test has an `id` of its own: one mark is shared by the whole process,
/// and a sweep would end what the test beside it left.
fn run(client: &mut Client, id: &str) -> Call {
    let options = object! {"runId" => id};
    client
        .request_run(squeal_json::array![], options, WAIT)
        .unwrap()
}
/// A killed process that only frees its memory is ended, as for the stop.
fn alive(pid: &Value) -> bool {
    unix::left_of(&[pid.as_i64().unwrap() as i32]).is_some()
}

#[test]
fn other_calls_go_on_while_a_deaf_process_ends() {
    let marks = marks(HostRunner::NodeTest);
    let mark = marks.run(&object! {"runId" => "one"});
    let body = r#"
        read -r a; leave; send "{\"id\":2,\"r\":$!}"
        read -r b; send '{"id":3,"r":[]}'
        read -r tail
    "#;
    let mut client = leaves(marks, &mark, "trap '' TERM; ", body);
    let call = run(&mut client, "one");
    while !call.answered() {
        assert_eq!(call.try_take(), None);
    }
    let start = Instant::now();
    let files = client.request(Method::TestFiles, vec![], WAIT).unwrap();
    assert_eq!(files.wait().unwrap(), squeal_json::array![]);
    assert!(start.elapsed() < Duration::from_millis(700));
    assert!(call.try_take().is_none(), "its process still runs");
    assert!(!alive(&call.wait().unwrap()));
}

/// The processes of both runs of a Vitest host carry one mark.
#[test]
fn a_run_beside_another_on_one_mark_ends_nothing_of_it() {
    let marks = marks(HostRunner::Vitest);
    let mark = marks.host().unwrap().clone();
    let body = r#"
        read -r a; read -r b; leave
        send "{\"id\":2,\"r\":$!}"
        read -r c; send "{\"id\":3,\"r\":$!}"
        read -r tail
    "#;
    let mut client = leaves(marks, &mark, "", body);
    let first = run(&mut client, "one");
    let second = run(&mut client, "two");
    assert!(alive(&first.wait().unwrap()));
    let _ = client.request(Method::TestFiles, vec![], WAIT).unwrap();
    assert!(!alive(&second.wait().unwrap()));
}

#[test]
fn a_run_without_an_answer_leaves_nothing_either() {
    let mark = marks(HostRunner::Jest).run(&object! {"runId" => "lost"});
    let body = r#"
        read -r a; leave; printf '%s{"ev":"fileEnded","run":%s,"testFile":{}}\n' "$marker" $!
        read -r tail; exit 7
    "#;
    for lost in [true, false] {
        let mut client = leaves(marks(HostRunner::Jest), &mark, "trap '' TERM; ", body);
        let call = run(&mut client, "lost");
        let Event::FileEnded { run: pid, .. } = client.events().recv_timeout(WAIT).unwrap() else {
            panic!()
        };
        assert!(alive(&pid.into()));
        if lost {
            let _ = client.request(Method::TestFiles, vec![], WAIT).unwrap();
            assert!(call.wait().is_err());
        }
        // The next host starts after this.
        drop(client);
        assert!(!alive(&pid.into()));
    }
}

/// The stop kills the host's group. A test's server in a group of its own is
/// ended as one that its run left, and only then does the stop judge.
#[test]
fn a_stop_beside_a_run_is_no_error_for_a_detached_child_that_it_ended() {
    for trap in ["", "trap '' TERM; "] {
        let mark = marks(HostRunner::Jest).run(&object! {"runId" => "stopped"});
        let body = format!(
            r#"
            {VARIABLE}='{}' /usr/bin/setsid /bin/sh -c "{trap}/bin/sleep 60; :" </dev/null >/dev/null 2>&1 &
            until [ "$its" ]; do read -r its </proc/$!/task/$!/children; done; is /bin/sleep $its
            read -r a; printf '%s{{"ev":"fileEnded","run":%s,"testFile":{{}}}}\n' "$marker" $!
            read -r b; read -r c
            "#,
            mark.value()
        );
        let mut client = leaves(marks(HostRunner::Jest), &mark, "", &body);
        let _call = run(&mut client, "stopped");
        let Event::FileEnded { run: pid, .. } = client.events().recv_timeout(WAIT).unwrap() else {
            panic!()
        };
        assert!(alive(&pid.into()));
        client.shutdown(SHORT).unwrap();
        assert!(!alive(&pid.into()));
    }
}

use super::*;
use std::sync::mpsc;

#[test]
fn forced_waits_for_each_reading_while_other_requests_advance() {
    let mut r = Rig::new();
    let mut o = peer(
        &mut r,
        r#"
        pending ??= [];
        if (m==='run' && a[1].beforeForce !== true) throw Error('beforeForce opt-in missing');
        if (m==='run') write({ev:'beforeForce',run:id,env:{pid:id}});
        if (m==='forced') {
            pending.push(a[0]);
            write({id:a[0],r:{end:'stopped'}});
        }
        if (m==='testFiles') reply(pending);
    "#,
    );
    let (begin, readings) = mpsc::channel();
    o.launch.before_force = Arc::new(move |run, env, done| {
        assert_eq!(env.get("pid").unwrap().as_i64(), Some(run));
        begin.send((run, done)).unwrap();
    });
    let host = start_remote_host(o).unwrap();
    let run = || {
        host.run(
            array![],
            object! {"timeoutMs"=>1500,"beforeForce"=>true},
            r.env.temp(),
        )
        .unwrap()
    };
    let first = run();
    let second = run();
    let reading = || readings.recv_timeout(Duration::from_secs(3)).unwrap();
    let (a, done_a) = reading();
    let (b, done_b) = reading();
    assert_eq!((a, b), (first.id(), second.id()));
    let forced = || host.call(Method::TestFiles, vec![]).unwrap();
    assert_eq!(forced(), array![]);
    done_b();
    assert_eq!(second.wait().unwrap()["end"], Value::from("stopped"));
    assert_eq!(forced(), array![b]);
    done_a();
    assert_eq!(first.wait().unwrap()["end"], Value::from("stopped"));
    assert_eq!(forced(), array![b, a]);
    host.close().unwrap();
}

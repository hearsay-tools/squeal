//! 032-393 (decision 22294): a committed serving registration at or after the
//! told start ends the grace, as 0.1.812's registration heartbeat does. It
//! changes nothing else in the header.
use squeal_hooks::header::Header;
use squeal_json::{Value, object};
use squeal_text::daemon::{Daemon, Down};

fn header(daemon: Value) -> Header {
    Header::decode(&object! {"revision"=>3,"daemon"=>daemon}, false).unwrap()
}

fn held() -> Value {
    object! {"state"=>"down","since"=>Value::Null,"stopped"=>true,"untilStart"=>true}
}

fn told(daemon: Value, at: i64, serving: Option<i64>) -> Down {
    let mut h = header(daemon);
    h.with_told_start(&object! {"startingSince"=>1000}, at, serving);
    let Some(Daemon::Down(d)) = h.daemon else {
        panic!()
    };
    d
}

#[test]
fn a_registration_at_or_after_the_told_start_ends_grace() {
    for serving in [1000, 1001, 9_000] {
        let d = told(held(), 2000, Some(serving));
        assert!(d.stopped && d.until_start, "{serving}");
        assert_eq!(d.starting_since, None);
        assert_eq!(d.since, None, "never a heartbeat");
    }
}

#[test]
fn an_earlier_or_missing_registration_keeps_grace_for_ten_seconds() {
    for serving in [None, Some(0), Some(999)] {
        let d = told(held(), 2000, serving);
        assert!(!d.stopped && !d.until_start, "{serving:?}");
        assert_eq!(d.starting_since, Some(1000.));
        let d = told(held(), 11_001, serving);
        assert!(d.stopped && d.until_start && d.starting_since.is_none());
    }
}

#[test]
fn a_running_start_and_an_alive_view_are_untouched() {
    let mut start = held();
    if let Value::Object(o) = &mut start {
        o.insert("startingSince", 1500);
        o.insert("startMark", "start");
    }
    for serving in [None, Some(1000), Some(5000)] {
        let d = told(start.clone(), 2000, serving);
        assert_eq!(d, told(start.clone(), 2000, None));
        let alive = || header(object! {"state"=>"alive","lastHeartbeatAt"=>1500});
        let mut told = alive();
        told.with_told_start(&object! {"startingSince"=>1000}, 2000, serving);
        assert_eq!(told.daemon, alive().daemon);
    }
}

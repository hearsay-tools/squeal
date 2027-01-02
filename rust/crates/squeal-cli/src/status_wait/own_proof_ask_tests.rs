//! When the daemon is asked, and for how long.
use super::{tests::*, *};

fn later() -> Instant {
    Instant::now() + Duration::from_secs(60)
}

/// The same rows, of which the daemon said no, are not worth a second comparison.
#[test]
fn a_wait_asks_once_for_the_same_rows() {
    let mut s = seen(false);
    let (mut ask, mut asked) = (Ask::new(), 0);
    let yes = s.now.clone();
    insert(&mut s.now, "named", vec![row("", "old", false)]);
    let mut look = |s: &Seen, answer: &io::Result<Value>| {
        ask.proves(
            &s.look(),
            later(),
            |_| true,
            |_| {
                asked += 1;
                match answer {
                    Ok(v) => Ok(v.clone()),
                    Err(e) => Err(e.kind().into()),
                }
            },
        )
        .is_some()
    };
    // Nothing was compared for this one.
    let mut lists = s.now.clone();
    insert(&mut lists, "ready", false);
    assert!(!look(&s, &Ok(lists)));
    // Nor does it know every test of a source all the time.
    let mut unknown = s.now.clone();
    insert(&mut unknown, "named", Value::Null);
    assert!(!look(&s, &Ok(unknown)));
    for _ in 0..3 {
        assert!(!look(&s, &Ok(s.now.clone())));
    }
    // The same rows once more, when an edit was taken back.
    insert(&mut s.status, "revision", 3i64);
    assert!(!look(&s, &Ok(s.now.clone())));
    s.selected.rows = vec!["a new run".into()];
    assert!(look(&s, &Ok(yes)));
    assert_eq!(asked, 5);
}

/// The daemon refuses while another reader has its turn, or an edit begins a new list.
#[test]
fn a_refused_question_is_asked_again_beside_the_next_list() {
    let (s, mut ask) = (seen(false), Ask::new());
    let (mut lists, mut asked) = (0, 0);
    let told = ask.proves(
        &s.look(),
        later(),
        |_| {
            lists += 1;
            true
        },
        |_| {
            asked += 1;
            match asked {
                1 | 2 => Err(io::ErrorKind::WouldBlock.into()),
                _ => Ok(s.now.clone()),
            }
        },
    );
    assert!(told.is_some());
    assert_eq!((lists, asked), (3, 3));
    // Each costs of the same time, and no look does this for long.
    let (mut ask, began) = (Ask::new(), Instant::now());
    let told = ask.proves(
        &s.look(),
        later(),
        |_| true,
        |_| {
            std::thread::sleep(Duration::from_millis(40));
            Err(io::ErrorKind::WouldBlock.into())
        },
    );
    assert!(told.is_none() && ask.left.is_zero());
    assert!(began.elapsed() < MOST_LISTING);
}

/// All its comparisons together get half a second, and as much for those of others that
/// they stand behind. Then the others have a pause from them. One that needs more than a whole round gets more in the next.
#[test]
fn a_slow_comparison_is_given_up_until_the_next_round() {
    let mut s = seen(false);
    let mut ask = Ask::new();
    let mut left = vec![];
    for n in 0..8 {
        if n == 4 || n == 6 {
            assert_eq!(left.len(), n / 2, "{left:?}");
            assert!(ask.next > Instant::now() + ROUND * 2);
            ask.next = Instant::now();
        }
        let one = if n < 4 { 600 } else { 9000 };
        s.selected.rows = vec![format!("run {n}")];
        assert!(
            !ask.proves(
                &s.look(),
                later(),
                |_| true,
                |end| {
                    let time = end.saturating_duration_since(Instant::now());
                    left.push(time);
                    std::thread::sleep(time.min(Duration::from_millis(one)));
                    Err(io::ErrorKind::TimedOut.into())
                }
            )
            .is_some()
        );
    }
    assert_eq!(left.len(), 4, "{left:?}");
    let most = [ROUND * 2, Duration::from_millis(400), ROUND * 2, ROUND * 4];
    assert!(left.iter().zip(most).all(|(a, b)| *a <= b), "{left:?}");
    assert!(left[2] > ROUND && left[3] > ROUND * 2, "{left:?}");
}

/// The question about the list and the one about the files have that half together.
#[test]
fn a_question_near_the_deadline_leaves_time_for_one_more_look() {
    for list in [0, 50] {
        let by = Instant::now() + Duration::from_millis(200);
        let mut at = by;
        Ask::new().proves(
            &seen(false).look(),
            by,
            |_| {
                std::thread::sleep(Duration::from_millis(list));
                true
            },
            |end| {
                at = end;
                Err(io::ErrorKind::TimedOut.into())
            },
        );
        assert!(
            by - at >= Duration::from_millis(95),
            "{list}: {:?}",
            by - at
        );
    }
}

/// The list that an edit began is not the daemon's comparison, so it costs nothing of
/// the time for that. But no look waits long for it.
#[test]
fn the_time_until_there_is_a_list_is_not_the_time_to_compare() {
    let (s, mut ask) = (seen(false), Ask::new());
    for _ in 0..2 {
        let (mut asked, began) = (false, Instant::now());
        let no = |end: Instant| {
            assert!(end <= began + MOST_LISTING + Duration::from_millis(50));
            std::thread::sleep(ROUND / 2);
            false
        };
        let told = ask.proves(&s.look(), later(), no, |_| {
            asked = true;
            Ok(s.now.clone())
        });
        assert!(told.is_none() && !asked);
    }
    let slow = |_| {
        std::thread::sleep(ROUND);
        true
    };
    let told = ask.proves(&s.look(), later(), slow, |end| {
        assert!(end.saturating_duration_since(Instant::now()) > ROUND / 2);
        Ok(s.now.clone())
    });
    assert!(told.is_some());
}

use super::*;
use squeal_hooks::header;

/// The unguarded H text is the TS contract even when D cannot safely charge it.
fn registration(primer: bool, failure: bool, pad: usize, accept: bool) -> J {
    let r = Rig::new();
    if failure {
        pass(&r, 1);
        fail(&r);
    }
    let why = format!("💡{}", "a".repeat(pad));
    r.sql(
        StoreKind::Lint,
        &format!("INSERT INTO meta VALUES('lint-failed:@wt','{why}')"),
    );
    let source = if primer { "startup" } else { "resume" };
    let (p, c) = r.start("a", H, source);
    let lease = r.book.reserve(&p, end()).unwrap();
    let raw = r.read(|tx| {
        let owed = context::owed(tx, &c)?.unwrap();
        assert_eq!(owed.primer, primer);
        let lint = lifecycle::lines(tx, &c, "my sq")?.lint.unwrap().into();
        let text = header::with_tail(H, display().command, primer, |room| {
            owed.seed.render(&display(), None, Some(&lint), room)
        })
        .unwrap();
        if !accept {
            assert!(delivery::registration(tx, &c, H, &display()).is_err());
        }
        Ok(text)
    });
    r.book.release(lease).unwrap();
    let owed = || r.read(|tx| Ok(context::owed(tx, &c)?.is_some()));
    if accept {
        assert_eq!(raw, r.header(&p, &c, H, false).as_str());
        assert!(owed());
        assert_eq!(raw, r.header(&p, &c, H, true).as_str());
    }
    assert_eq!(owed(), !accept);
    r.writers.close().unwrap();
    raw
}

pub(super) fn head(primer: bool, size: usize) -> J {
    let pad = size - if primer { 576 } else { 200 };
    let text = registration(primer, false, pad, size <= 10_000);
    assert_eq!(text.len_utf16(), size);
    text
}

#[test]
fn uncut_no_failure_heads_price_the_whole_primer() {
    for primer in [true, false] {
        for size in [9_999, 10_000, 10_001] {
            head(primer, size);
        }
    }
}

pub(super) fn disclosure(intact: bool) -> J {
    let text = registration(false, true, if intact { 9515 } else { 9535 }, intact);
    assert_eq!(text.len_utf16(), 10_000);
    let t = text.as_str().unwrap();
    assert!(t.contains("Not shown: 1 more known failure (1 test). `my sq status`"));
    assert_eq!(t.contains("lists every known failure."), intact);
    assert!(t.contains("Full output: my sq why '[app] x > case 01"));
    text
}

#[test]
fn the_same_length_and_intact_why_do_not_prove_disclosure() {
    disclosure(true);
    disclosure(false);
}

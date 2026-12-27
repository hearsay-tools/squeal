#[cfg(test)]
mod independent_review {
    use super::*;
    use std::{collections::BTreeSet, ffi::CString, thread};

    fn deliver(inbox: &Inbox, names: &[String], bits: u32) {
        let paths: Vec<_> = names.iter().map(|n| CString::new(n.as_bytes()).unwrap()).collect();
        let mut ptrs: Vec<_> = paths.iter().map(|p| p.as_ptr()).collect();
        let mut flags = vec![bits; names.len()];
        assert!(!paths.is_empty());
        let news = unsafe { collect(inbox, paths.len(), NonNull::new(ptrs.as_mut_ptr().cast()).unwrap(), NonNull::new(flags.as_mut_ptr()).unwrap()) };
        if news { inbox.bell(0, libc::NOTE_TRIGGER).unwrap(); }
    }

    fn fixture() -> (tempfile::TempDir, Native, Feed) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let rules = Rules::new(Default::default()).unwrap();
        let native = Native::new(&root, &rules).unwrap();
        let feed = Feed::new(0, Default::default()).unwrap();
        (tmp, native, feed)
    }

    #[test]
    fn each_system_overflow_flag_is_loss_even_for_git_noise() {
        let (_tmp, mut native, mut feed) = fixture();
        let bits = [kFSEventStreamEventFlagMustScanSubDirs, kFSEventStreamEventFlagKernelDropped, kFSEventStreamEventFlagUserDropped, kFSEventStreamEventFlagRootChanged, kFSEventStreamEventFlagEventIdsWrapped, kFSEventStreamEventFlagUnmount];
        for flag in bits {
            let name = native.inbox.root.join(".git/noise").to_string_lossy().into_owned();
            deliver(&native.inbox, &[name], flag);
            native.pump(&mut feed).unwrap();
            let batch = feed.drain(feed.now).expect("loss requests immediate full observation");
            assert!(batch.reconcile && batch.lost.is_some(), "lost flag {flag}");
        }
    }

    #[test]
    fn oversized_callback_and_full_inbox_cannot_be_clean() {
        let (_tmp, mut native, mut feed) = fixture();
        let path = native.inbox.root.join("dep.mjs").to_string_lossy().into_owned();
        deliver(&native.inbox, &vec![path.clone(); QUEUE + 1], 0);
        native.pump(&mut feed).unwrap();
        let batch = feed.drain(0).unwrap();
        assert!(batch.reconcile && batch.lost.is_some());
        for _ in 0..QUEUE { assert!(native.inbox.put(Path::new("same.mjs"))); }
        assert!(!native.inbox.put(Path::new("one-more.mjs")));
        assert_eq!(native.inbox.waiting.load(Ordering::Acquire), QUEUE);
        deliver(&native.inbox, &[path], 0);
        native.pump(&mut feed).unwrap();
        let batch = feed.drain(0).unwrap();
        assert!(batch.reconcile && batch.lost.is_some());
    }

    #[test]
    fn chunks_and_second_callback_retain_every_distinct_name() {
        let (_tmp, mut native, mut feed) = fixture();
        let root = native.inbox.root.clone();
        let names = |start, end| (start..end).map(|i| root.join(format!("f{i}.mjs")).to_string_lossy().into_owned()).collect::<Vec<_>>();
        deliver(&native.inbox, &names(0, 1300), 0);
        assert!(native.pump(&mut feed).unwrap());
        let mut got = BTreeSet::new();
        let first = feed.drain(1000).unwrap();
        assert!(first.lost.is_none());
        got.extend(first.paths);
        deliver(&native.inbox, &names(1300, 2600), 0);
        for step in 1..8 {
            native.pump(&mut feed).unwrap();
            if let Some(batch) = feed.drain(1000 + step * 1000) {
                assert!(batch.lost.is_none());
                got.extend(batch.paths);
            }
        }
        assert_eq!(native.inbox.waiting.load(Ordering::Acquire), 0);
        for i in 0..2600 { assert!(got.contains(Path::new(&format!("f{i}.mjs"))), "missing {i}"); }
        // A later edit to an already consumed name must be visible again.
        deliver(&native.inbox, &names(1200, 1201), 0);
        native.pump(&mut feed).unwrap();
        assert!(feed.drain(10000).unwrap().paths.contains(&PathBuf::from("f1200.mjs")));
    }

    #[test]
    fn concurrent_producer_and_chunk_consumer_do_not_lose_or_underflow() {
        let (_tmp, mut native, mut feed) = fixture();
        let inbox = native.inbox.clone();
        let producer = thread::spawn(move || {
            for i in 0..10000 { assert!(inbox.put(Path::new(&format!("parallel-{i}.mjs")))); }
            inbox.bell(0, libc::NOTE_TRIGGER).unwrap();
        });
        let mut got = BTreeSet::new();
        let mut now = 1000;
        while !producer.is_finished() || native.inbox.waiting.load(Ordering::Acquire) > 0 {
            native.pump(&mut feed).unwrap();
            if let Some(batch) = feed.drain(now) { assert!(batch.lost.is_none()); got.extend(batch.paths); }
            now += 1000;
            assert!(native.inbox.waiting.load(Ordering::Acquire) <= QUEUE);
        }
        producer.join().unwrap();
        assert_eq!(native.inbox.waiting.load(Ordering::Acquire), 0);
        assert_eq!(got.len(), 10000);
    }
}

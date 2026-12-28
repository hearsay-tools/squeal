//! 032-1104: the scheduler may sleep with a file queued for Stop.
use super::*;

fn channel(settings: &Settings) -> (Handle, Mailbox) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    let temp = Arc::new(Temp::create(&root).unwrap());
    Handle::channel(&temp, settings, Instant::now()).unwrap()
}

impl Handle {
    // Freeze the handoff for the two registry cuts. No owner thread to
    // accept a ring or withdraw the offer halfway through the assertion.
    pub(crate) fn offered(settings: &Settings) -> Self {
        let (handle, _) = channel(settings);
        *handle.0.shared.rest.lock().unwrap() = Rest::Offered;
        handle
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_queued_file_keeps_its_place_at_rest() {
    let repo = Repo::live(PASS, true);
    let path = repo.root.join("squeal.config.json");
    let with_group = r#"{"checks":[{"name":"suite","runner":"nodeTest","at":"stop"}],"#;
    fs::write(
        &path,
        fs::read_to_string(&path)
            .unwrap()
            .replacen('{', with_group, 1),
    )
    .unwrap();
    let mut j = repo.start("queued");
    j.engine_mut().set_paused(Some(false));
    crate::registration::faults::fixture::journal::drive(&mut j, |j| j.engine().rest().is_some());
    assert_eq!(
        j.engine().status().files[0].phase,
        Some(squeal_scheduler::Phase::Queued)
    );
    let (h, mail) = channel(&settings(&repo.root));
    *h.0.shared.rest.lock().unwrap() = Rest::Asked(Instant::now());
    thread::scope(|s| {
        s.spawn(|| {
            wait(|| h.0.shared.bell.asleep());
            let took = h.take_rest();
            h.0.shared.bell.ring();
            assert_eq!(took, None);
        });
        assert!(mail.offer(&[], Duration::from_secs(5), &j).is_ok());
    });
}

use super::*;

// Primitive-only probes do not retain service inputs.
impl Challenges {
    pub(crate) fn open(
        &self,
        binding: Binding,
        opening: Opening,
        commitment: Bytes,
        window: Window,
    ) -> Option<Echo> {
        self.retain(binding, opening, commitment, window, ())
    }

    pub(crate) fn finish<'a>(
        &self,
        nonce: Nonce,
        binding: Binding,
        server: &str,
        secret: &[u8],
        progress: &'a [u8],
    ) -> Option<(&'a [u8], Instant)> {
        self.redeem(server, nonce, secret, progress)?
            .1
            .for_binding(binding)
    }
}

const SERVER: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "1123456789abcdef0123456789abcdef";
const P: &[u8] = b"asked:a;down:100";
const B: Bytes = [9; 32];

fn binding() -> Binding {
    Binding::new(b"settings and turn").unwrap()
}

fn window() -> Window {
    let start = Instant::now();
    Window::new(start, start + Duration::from_secs(60)).unwrap()
}

fn commit(secret: Bytes) -> Bytes {
    Sha256::digest(secret).into()
}

fn accept(table: &Challenges, packet: &Finish<'_>) -> Option<Instant> {
    let (progress, end) = table.finish(
        packet.nonce,
        binding(),
        SERVER,
        &packet.secret,
        packet.progress,
    )?;
    assert!(progress == packet.progress);
    Some(end)
}

fn exchange(table: &Challenges, window: Window) -> Finish<'static> {
    let frozen = Frozen::new(binding(), SERVER, P, B, window).unwrap();
    let echo = table
        .open(binding(), frozen.opening(), commit(B), window)
        .unwrap();
    frozen.answer(SERVER, echo).unwrap()
}

#[test]
fn a_failed_finish_burns_the_nonce_before_an_intact_replay() {
    let table = Challenges::new(SERVER).unwrap();
    let finish = exchange(&table, window());
    let attempt = |p: &[u8]| {
        table
            .finish(finish.nonce, binding(), SERVER, &finish.secret, p)
            .is_some()
    };
    assert!(!attempt(b"asked:b;down:100"));
    assert!(!attempt(finish.progress));
}

#[test]
fn intact_once_unless_cancelled_first() {
    let table = Challenges::new(SERVER).unwrap();
    for cancel in [false, true] {
        let window = window();
        let packet = exchange(&table, window);
        if cancel {
            assert!(table.cancel(packet.nonce));
        } else {
            assert_eq!(accept(&table, &packet), Some(window.deadline()));
        }
        assert!(accept(&table, &packet).is_none());
        assert!(!table.cancel(packet.nonce));
    }
}

#[test]
fn exact_domain_framing_and_bounds() {
    // Independently computed using Python hashlib and struct.pack('>I', len(field)).
    let hex = |bytes: Bytes| bytes.map(|b| format!("{b:02x}")).concat();
    assert!(
        hex(binding().bytes())
            == "0c99811327679cc01365e924a970fe0a84e5fd0b8353a8bd0227df805a6df5c2"
    );
    let freeze = |server: &str, p: &[u8]| {
        Frozen::new(binding(), server, p, B, window()).map(|f| f.opening())
    };
    let opening = freeze(SERVER, P).unwrap();
    assert!(hex(opening.0) == "f56b09a6998d0c90e085ac4ab5ad9ad3a005419b1c04fecf4612d9ffe36512d7");
    assert!(opening != freeze(OTHER, P).unwrap());
    assert!(opening != freeze(SERVER, b"asked:a;down:100\0").unwrap());
    let changed = Binding::new(b"settings and turn ").unwrap();
    let other = Frozen::new(changed, SERVER, P, B, window()).unwrap();
    assert!(opening != other.opening());
    for id in [&SERVER[1..], &SERVER.to_uppercase(), &format!("{SERVER}0")] {
        assert!(Challenges::<()>::new(id).is_none());
        assert!(freeze(id, P).is_none());
    }
    let buf = vec![0; 256 * 1024 + 1];
    for (n, valid) in [(0, false), (buf.len() - 1, true), (buf.len(), false)] {
        assert_eq!(Binding::new(&buf[..n]).is_some(), valid);
        assert_eq!(freeze(SERVER, &buf[..n]).is_some(), valid);
    }
}

#[test]
fn forged_opening_or_changed_service_cannot_release_the_secret() {
    for server in [SERVER, OTHER] {
        let table = Challenges::new(SERVER).unwrap();
        let window = window();
        let child = Frozen::new(binding(), SERVER, P, B, window).unwrap();
        let mut d = child.opening();
        if server == SERVER {
            d.0[0] ^= 1;
        }
        let echo = table.open(binding(), d, commit(B), window).unwrap();
        let nonce = echo.nonce;
        assert!(child.answer(server, echo).is_none());
        // Enforce D independently at the service, even with correct b and P.
        if server == SERVER {
            assert!(table.finish(nonce, binding(), SERVER, &B, P).is_none());
        }
    }
}

#[test]
fn dropped_child_and_service_restart_have_no_fallback() {
    let table = Challenges::new(SERVER).unwrap();
    let end = window();
    let d = Frozen::new(binding(), SERVER, P, B, end).unwrap().opening();
    // Leaked opener can obtain an echo, but not the missing second secret.
    let lost = table.open(binding(), d, commit(B), end).unwrap();
    assert!(
        table
            .finish(lost.nonce, binding(), SERVER, &commit(B), P)
            .is_none()
    );
    assert!(table.finish(lost.nonce, binding(), SERVER, &B, P).is_none());

    let packet = exchange(&table, end);
    drop(table);
    let successor = Challenges::new(OTHER).unwrap();
    assert!(
        successor
            .finish(packet.nonce, binding(), OTHER, &B, P)
            .is_none()
    );
}

#[test]
fn every_bad_finish_spends_only_the_named_challenge() {
    let table = Challenges::new(SERVER).unwrap();
    let changed = Binding::new(b"successor").unwrap();
    let excess = vec![0; MAX_BYTES + 1];
    for (key, server, b, p) in [
        (changed, SERVER, B.as_slice(), P),
        (binding(), OTHER, &B, P),
        (binding(), "?", &B, P),
        (binding(), SERVER, &B[..31], P),
        (binding(), SERVER, &[99; 32], P),
        (binding(), SERVER, &B, b""),
        (binding(), SERVER, &B, &excess),
    ] {
        let nonce = exchange(&table, window()).nonce;
        assert!(table.finish(nonce, key, server, b, p).is_none());
        assert!(table.finish(nonce, binding(), SERVER, &B, P).is_none());
    }
}

#[test]
fn concurrent_finish_and_cancellation_have_one_winner() {
    use std::sync::Barrier;
    for cancel in [false, true] {
        let table = Challenges::new(SERVER).unwrap();
        let packet = exchange(&table, window());
        let gate = Barrier::new(2);
        let contend = |cancel| {
            gate.wait();
            if cancel {
                table.cancel(packet.nonce)
            } else {
                accept(&table, &packet).is_some()
            }
        };
        std::thread::scope(|s| {
            let first = s.spawn(|| contend(false));
            let second = contend(cancel);
            assert_ne!(first.join().unwrap(), second);
        });
        assert!(!table.cancel(packet.nonce));
    }
}

#[test]
fn collisions_and_swapped_nonces_never_overwrite_another_event() {
    let table = Challenges::new(SERVER).unwrap();
    let window = window();
    let packet = exchange(&table, window);
    let other = Frozen::new(binding(), SERVER, b"asked:b", [2; 32], window).unwrap();
    let opening = other.opening();
    let collision = Pending {
        retained: (),
        binding: binding(),
        opening,
        commitment: commit([2; 32]),
        window,
    };
    assert!(table.insert(packet.nonce, collision).is_none());
    assert!(table.open(binding(), opening, commit(B), window).is_none());
    let echo = table
        .open(binding(), opening, commit([2; 32]), window)
        .unwrap();
    let second = other.answer(SERVER, echo).unwrap();
    assert!(second.nonce != packet.nonce);
    assert!(
        table
            .finish(second.nonce, binding(), SERVER, &B, P)
            .is_none()
    );
    assert!(accept(&table, &second).is_none());
    assert!(accept(&table, &packet).is_some());
}

#[test]
fn original_expiry_and_single_contact_budget_are_exclusive() {
    let start = Instant::now();
    let original = start + Duration::from_secs(1);
    let short = Window::new(start, original).unwrap();
    assert_eq!(short.deadline(), original);
    assert!(!short.live(original));
    assert!(Window::new(start, start).is_none());
    assert!(Window::new(original, original + Duration::from_secs(1)).is_none());
    let capped = Window::new(start, start + Duration::from_secs(60)).unwrap();
    assert_eq!(capped.deadline(), start + Duration::from_secs(2));
    assert!(!capped.live(capped.deadline()));

    // Force expiry at each cut without timing sleeps or changing a global clock.
    let table = Challenges::new(SERVER).unwrap();
    let mut child = Frozen::new(binding(), SERVER, P, B, capped).unwrap();
    let d = child.opening();
    child.window.end = Instant::now();
    assert!(table.open(binding(), d, commit(B), child.window).is_none());
    let echo = table.open(binding(), d, commit(B), capped).unwrap();
    let nonce = echo.nonce;
    assert!(child.answer(SERVER, echo).is_none());
    expire(&table, nonce);
    assert!(table.finish(nonce, binding(), SERVER, &B, P).is_none());
    assert!(!table.cancel(nonce));
}

fn expire(table: &Challenges, nonce: Nonce) {
    table
        .pending
        .lock()
        .unwrap()
        .get_mut(&nonce)
        .unwrap()
        .window
        .end = Instant::now();
}

#[test]
fn lost_replies_fill_exactly_32_slots_until_expiry() {
    let table = Challenges::new(SERVER).unwrap();
    let window = window();
    let opening = Frozen::new(binding(), SERVER, P, B, window)
        .unwrap()
        .opening();
    let open = |i| table.open(binding(), opening, commit([i; 32]), window);
    let slots: Vec<_> = (0..32).map(|i| open(i).unwrap().nonce).collect();
    assert!(open(32).is_none());
    expire(&table, slots[7]);
    assert!(open(33).is_some());
    assert!(open(34).is_none());
    for (i, n) in slots.into_iter().enumerate() {
        assert_eq!(
            table
                .finish(n, binding(), SERVER, &[i as u8; 32], P)
                .is_some(),
            i != 7
        );
    }
}

#[test]
fn finish_takes_the_original_input_once_without_a_binding_from_the_wire() {
    let table = Challenges::new(SERVER).unwrap();
    let window = window();
    let child = Frozen::new(binding(), SERVER, P, B, window).unwrap();
    let echo = table
        .retain(
            binding(),
            child.opening(),
            commit(B),
            window,
            String::from("original"),
        )
        .unwrap();
    let packet = child.answer(SERVER, echo).unwrap();
    let (state, verified) = table.redeem(SERVER, packet.nonce, &B, P).unwrap();
    let (progress, end) = verified.for_binding(binding()).unwrap();
    assert_eq!(progress, P);
    assert_eq!(state, "original");
    assert_eq!(end, window.deadline());
    assert!(table.redeem(SERVER, packet.nonce, &B, P).is_none());
}

use super::*;

const SERVER: &str = "0123456789abcdef0123456789abcdef";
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
        let finish = || {
            table.finish(
                packet.nonce,
                binding(),
                SERVER,
                &packet.secret,
                packet.progress,
            )
        };
        if cancel {
            assert!(table.cancel(packet.nonce));
        } else {
            assert!(finish() == Some((P, window.deadline())));
        }
        assert!(finish().is_none());
        assert!(!table.cancel(packet.nonce));
    }
}

use super::*;

#[test]
fn selection_names_are_bounded_even_before_framing() {
    // These bodies cannot fit on the socket. Exercise the decoded selection
    // separately so a transport rejection cannot hide a missing byte limit.
    let run = |extra: usize| {
        let token = "ab".repeat(16);
        let files = array![
            array!["", "x"],
            array!["é", "x".repeat(256 * 1024 - 3 + extra)]
        ];
        let params = array!["/root", &token, files, 1];
        let body = array![
            1,
            VERSION,
            "clone",
            &token,
            now_ms().unwrap() + 5000,
            params
        ];
        Request::decode(RUN, &body, "clone", &token)
    };
    assert!(matches!(run(0), Ok((Request::Run { .. }, _))));
    assert!(run(1).is_err());
}

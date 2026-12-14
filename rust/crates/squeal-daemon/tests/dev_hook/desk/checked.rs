use super::*;
use squeal_daemon::lifecycle::{OpenPrior, OpenTarget};

#[test]
fn a_preflight_does_not_replace_the_original_turn_or_fenced_absence() {
    for present in [false, true] {
        let f = Fixture::new();
        f.schema();
        if present {
            silent(f.run("codex", "session-start", event(&f.root, "startup")));
            fs::remove_file(f.file.with_file_name("launched")).unwrap();
        }
        let before = f.debt("main");
        let g = before
            .clone()
            .map_or_else(generation, |(id, _)| Generation(id));
        serve(
            &f,
            2,
            move |n, req, server| match (n, req) {
                (1, Request::Stats) => peer(server),
                (
                    2,
                    Request::Native {
                        op: Operation::Preflight,
                        ..
                    },
                ) => {
                    object! {"native"=>array!["preflight",true,array![&g.0,"1",Value::Null]]}
                }
                _ => panic!("must not open or ensure after a raced stamp"),
            },
            || silent(f.run("codex", "session-start", event(&f.root, "resume"))),
        );
        assert_eq!(f.debt("main"), before);
    }
}

#[test]
fn checked_compact_pins_engine_and_rejects_another_generations_kept_reply() {
    let f = Fixture::new();
    f.schema();
    silent(f.run("codex", "session-start", event(&f.root, "startup")));
    fs::remove_file(f.file.with_file_name("launched")).unwrap();
    let g = Generation(f.debt("main").unwrap().0);
    let root = f.root.clone();
    serve(
        &f,
        3,
        move |n, req, server| match (n, req) {
            (1, Request::Stats) => stats(server, &root),
            (
                2,
                Request::Native {
                    op: Operation::EnginePreflight(id),
                    ..
                },
            ) if id == REG => {
                object! {"native"=>array!["preflight",false,array![&g.0,"0",Value::Null]]}
            }
            (3, Request::HookOpen { check, .. }) => {
                assert!(matches!(check.target(), OpenTarget::Engine(REG)));
                assert!(
                    matches!(check.prior, OpenPrior::Present(p) if p.generation == g && p.turn == 0)
                );
                LifecycleReply::Kept(generation()).encode().unwrap()
            }
            _ => panic!("must not prepare with a different generation"),
        },
        || silent(f.run("codex", "session-start", event(&f.root, "compact"))),
    );
}

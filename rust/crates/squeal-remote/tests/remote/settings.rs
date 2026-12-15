use squeal_remote::settings::*;

#[test]
fn shared_pool_takes_the_default_of_each_stack() {
    let settings = parse_settings(
        r#"{
        "pools":{"here":{"provider":"local"},"lan":{"target":"box"}},
        "repositories":{"a":{"stack":["here","lan"]},"b":{"stack":["lan"]}}
    }"#,
    );
    assert!(settings.problems.is_empty());
    let mode = |key| {
        settings.stacks[key]
            .pools
            .last()
            .unwrap()
            .lane()
            .unwrap()
            .environment_mode
    };
    assert_eq!(mode("a"), EnvironmentMode::MatchLocal);
    assert_eq!(mode("b"), EnvironmentMode::RemoteKey);
}

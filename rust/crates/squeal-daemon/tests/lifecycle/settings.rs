use super::*;
use socket::Settings;

fn inputs(root: PathBuf) -> Settings {
    Settings {
        root,
        home: "/home/./fixture".into(),
        git: "/tools//git".into(),
        node: "/tools/node".into(),
        bundle: "/bundle/cli".into(),
        env: [
            ("PATH".into(), "/tools::/bin".into()),
            ("X".into(), "λ=1".into()),
        ]
        .into(),
    }
}

#[test]
fn offline_open_uses_the_same_root_without_a_transferable_server() {
    let (tmp, scratch) = fixture();
    let settings = inputs(tmp.path().canonicalize().unwrap());
    init(&scratch, &settings.root);
    let result = lifecycle::open_with(
        &scratch,
        &settings,
        start("resume"),
        deadline(),
        forget,
        |owner, root, hook, end| {
            assert_eq!(root.as_os_str(), settings.root.as_os_str());
            assert!(hook == start("resume"));
            serve(owner, root, hook, end)
        },
    );
    assert!(matches!(result, Ok((None, Ok(LifecycleReply::Opened(_))))));
    let _guard = acquire(&scratch);
    assert!(!scratch.socket().unwrap().exists());
}

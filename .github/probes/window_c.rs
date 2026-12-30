// Independent 1188 C probes. Appended only to the disposable test checkout.
#[allow(unsafe_code)] // Private serialized test process only; no product source changes.
mod review_c {
    use super::*;

    fn start(held: &Held, tree: &Path) -> Output {
        held.hook(tree, Form::Interactive, "session-start", "SessionStart", object! {})
    }
    fn ready(held: &Held) {
        let by = Instant::now() + Duration::from_secs(15);
        while held.lifecycle() != Some(Lifecycle::Ready) {
            assert!(Instant::now() < by, "never ready");
            thread::sleep(Duration::from_millis(20));
        }
    }
    fn preserved(held: &Held, name: &str, before: &[u8]) {
        let dir = held.root.join(".git/squeal");
        let saves: Vec<_> = fs::read_dir(dir).unwrap().flatten().filter(|e| {
            let n=e.file_name().to_string_lossy().into_owned();
            n.starts_with(&format!("{name}.sqlite.corrupt-")) && !n.ends_with("-wal") && !n.ends_with("-shm")
        }).collect();
        assert_eq!(saves.len(), 1, "saved {name}: {saves:?}");
        assert_eq!(fs::read(saves[0].path()).unwrap(), before);
    }
    struct RuntimeEnv(Option<std::ffi::OsString>);
    impl RuntimeEnv {
        fn align(path: &Path) -> Self {
            let previous=std::env::var_os("XDG_RUNTIME_DIR");
            // Disposable probe process, tests serialized. The recovery API
            // reopens Scratch with the process runtime, not the helper override.
            unsafe { std::env::set_var("XDG_RUNTIME_DIR",path); }
            Self(previous)
        }
    }
    impl Drop for RuntimeEnv {
        fn drop(&mut self) {
            unsafe { match &self.0 {
                Some(value)=>std::env::set_var("XDG_RUNTIME_DIR",value),
                None=>std::env::remove_var("XDG_RUNTIME_DIR"),
            } }
        }
    }
    fn recovery(name: &str) {
        let (held, trees) = prior();
        let _runtime=RuntimeEnv::align(&held.runtime);
        let before = vec![42; 500];
        fs::write(held.root.join(format!(".git/squeal/{name}.sqlite")), &before).unwrap();
        let held = held.held(Some(true));
        for (i,t) in trees.iter().enumerate() {
            let began=Instant::now(); let out=start(&held,t);
            eprintln!("{name} start {i} {:?}: {out:?}", began.elapsed());
            assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("Preparing the old store once"));
            fs::write(t.join("x.test.mjs"), FAILING.replace("intentional", &format!("intentional {i}"))).unwrap();
        }
        held.release(); ready(&held);
        let by=Instant::now()+Duration::from_secs(12);
        while !trees.iter().all(|t|held.ran(t)) && Instant::now()<by { thread::sleep(Duration::from_millis(50)); }
        let automatic=trees.each_ref().map(|t|held.ran(t));
        eprintln!("{name} ran without another hook: {automatic:?}");
        let mut told=[String::new(),String::new()];
        for _ in 0..6 {
            thread::sleep(Duration::from_millis(1000));
            for (i,t) in trees.iter().enumerate() {
                let out=held.hook(t,Form::Interactive,"post-tool-batch","PostToolBatch",object! {"tool_calls"=>vec![object!{"tool_name"=>"Edit"}]});
                told[i].push_str(&String::from_utf8_lossy(&out.stdout));
            }
        }
        preserved(&held,name,&before);
        eprintln!("{name} later output: {told:#?}");
        assert!(automatic.iter().all(|x|*x), "accepted registration lost across {name} recovery: {automatic:?}");
        for text in told { for word in ["registered at revision","intentional"] { assert_eq!(text.matches(word).count(),1,"{text}"); } }
    }
    #[test] fn damaged_code_keeps_accepted_registration() { recovery("code"); }
    #[test] fn damaged_main_keeps_accepted_registration() { recovery("store"); }

    #[test] fn future_schema_preserves_bytes_and_removes_socket() {
        let (held,trees)=prior(); let file=held.root.join(".git/squeal/store.sqlite");
        let db=rusqlite::Connection::open(&file).unwrap();db.execute_batch("PRAGMA user_version=999").unwrap();drop(db);
        let before=fs::read(&file).unwrap();let mut held=held.held(Some(true));
        let out=start(&held,&trees[0]);eprintln!("future start: {out:?}");
        assert!(!String::from_utf8_lossy(&out.stdout).contains("registered"));
        held.release();let result=held.daemon.take().unwrap().join().unwrap();
        eprintln!("future open: {result:?}");assert!(result.is_err());
        assert_eq!(fs::read(&file).unwrap(),before);assert!(!held.scratch().socket().unwrap().exists());
    }
    #[test] fn second_owner_cannot_replace_starting_socket() {
        let (held,trees)=prior();let held=held.held(Some(true));
        let scratch=held.scratch();let end=Instant::now()+Duration::from_secs(5);
        let before=socket::ping(&scratch,end).unwrap();
        let second=service::serve_live_upgrading(true,&held.root,Some(held.runtime.clone()),&||panic!("second owner bound"));
        eprintln!("second owner {second:?}");assert!(second.is_err());
        let after=socket::ping(&scratch,end).unwrap();assert_eq!(format!("{before:?}"),format!("{after:?}"));
        let out=start(&held,&trees[0]);assert!(String::from_utf8_lossy(&out.stdout).contains("Preparing"));
        held.release();ready(&held);
    }
    #[test] fn old_client_in_new_window_does_not_claim_current_results() {
        let (held,trees)=prior();let held=held.held(Some(true));
        let path=std::env::var("REVIEW_STABLE_CLAUDE").unwrap();
        let payload=held.payload(&trees[0],"SessionStart",object!{});
        let mut child=held.command("node",&trees[0]).arg(&path).env("CLAUDE_PLUGIN_ROOT",Path::new(&path).parent().unwrap().parent().unwrap())
            .env("CLAUDE_CODE_SESSION_ATTENDED","1").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(to_string(&payload).as_bytes()).unwrap();
        let out=child.wait_with_output().unwrap();eprintln!("old client: {out:?}");
        let text=String::from_utf8_lossy(&out.stdout);assert!(out.status.success());assert!(!text.contains("current pass") && text.contains("still starting") && text.contains("no results yet"));
        fs::write(trees[0].join("x.test.mjs"),FAILING).unwrap();held.release();ready(&held);
        expect_once(&held,&trees[0],Form::Interactive);
    }
    #[test] fn opening_child() {
        let Ok(root)=std::env::var("REVIEW_OPEN_ROOT") else { return; };
        let runtime=PathBuf::from(std::env::var("REVIEW_OPEN_RUNTIME").unwrap());let marker=runtime.join("bound");
        service::serve_live_upgrading(true,Path::new(&root),Some(runtime),&||{
            fs::write(&marker,b"bound").unwrap();loop{thread::sleep(Duration::from_secs(1));}
        }).unwrap();
    }
    #[test] fn kill_between_bind_and_open_recovers_on_next_start() {
        let (held,trees)=prior();
        let mut child=held.command(std::env::current_exe().unwrap().to_str().unwrap(),&held.root)
            .args(["first_edit::cold::review_c::opening_child","--exact","--nocapture"])
            .env("REVIEW_OPEN_ROOT",&held.root).env("REVIEW_OPEN_RUNTIME",&held.runtime).spawn().unwrap();
        let by=Instant::now()+Duration::from_secs(10);while !held.runtime.join("bound").exists(){assert!(Instant::now()<by);thread::sleep(Duration::from_millis(10));}
        let out=start(&held,&trees[0]);eprintln!("before kill: {out:?}");assert!(String::from_utf8_lossy(&out.stdout).contains("Preparing"));
        child.kill().unwrap();child.wait().unwrap();
        let held=held.held(Some(true));held.release();ready(&held);
        let db=rusqlite::Connection::open(held.root.join(".git/squeal/store.sqlite")).unwrap();
        assert!(db.prepare("SELECT 1 FROM meta WHERE key='remote-machine:old'").unwrap().exists([]).unwrap());drop(db);
        let end=Instant::now()+Duration::from_secs(8);let owner=socket::ping(&held.scratch(),end).unwrap();
        socket::call(&held.scratch(),&owner,&Request::Shutdown,end).unwrap().unwrap();
        let by=Instant::now()+Duration::from_secs(8);while held.scratch().socket().unwrap().exists(){assert!(Instant::now()<by);thread::sleep(Duration::from_millis(20));}
    }
}

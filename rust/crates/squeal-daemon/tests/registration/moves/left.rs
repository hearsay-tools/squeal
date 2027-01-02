//! 032-1376: a hook waits for the report of a commit for 0.5 s at most. As long
//! as there was none, each later hook waited as long again for the same commit.
use super::*;

impl Bed {
    fn commit(&self) -> String {
        self.git(&["commit", "-q", "--allow-empty", "-m", "nothing"]);
        self.head()
    }
    fn head(&self) -> String {
        let head = squeal_presence::read_git_head(&self.repo.root).unwrap();
        head.unwrap()
    }
    /// Git answers the engine only after `go`.
    fn stop(&self) {
        fs::write(self.hold(), "").unwrap();
    }
    fn go(&self) {
        fs::remove_file(self.hold()).unwrap();
    }
    /// A hook that waited in vain: its look has found nothing yet.
    fn in_vain(&self) {
        let took = self.hook();
        assert!(took >= WHOLE_WAIT, "{took:?}");
        assert!(!self.reported());
    }
    fn at_once(&self) {
        let took = self.hook();
        assert!(took < NO_WAIT, "{took:?}");
    }
    /// Lines at the begin of the engine's Git. The daemon may run it at this moment,
    /// so the new file takes its place whole.
    fn git_first(&self, lines: &str) {
        let git = self.repo.root.parent().unwrap().join("git");
        let (text, new) = (fs::read_to_string(&git).unwrap(), git.with_extension("new"));
        fs::write(&new, text.replacen('\n', lines, 1)).unwrap();
        fs::set_permissions(&new, fs::metadata(&git).unwrap().permissions()).unwrap();
        fs::rename(new, git).unwrap();
    }
    /// The commits with a report, the newest first.
    fn told(&self) -> Vec<String> {
        let row = reports(&self.repo).unwrap();
        let of = |r: &Value| r["commit"].as_str().unwrap().to_owned();
        row["reports"].as_array().unwrap().iter().map(of).collect()
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_commit_is_waited_for_once_and_reported_without_a_hook() {
    let bed = Bed::new();
    bed.stop();
    let first = bed.commit();
    bed.in_vain();
    for _ in 0..3 {
        bed.at_once();
    }
    bed.go();
    // No hook asks again.
    wait(|| bed.reported());
    assert_eq!(bed.told(), std::slice::from_ref(&first));
    // A new commit has a wait of its own.
    bed.stop();
    let second = bed.commit();
    bed.in_vain();
    bed.at_once();
    bed.go();
    wait(|| bed.reported());
    assert_eq!(bed.told(), [second, first]);
    bed.ends();
}

#[test]
#[ignore = "requires paired Node executables"]
fn two_sessions_that_ask_together_get_one_report() {
    let bed = Bed::new();
    bed.stop();
    let commit = bed.commit();
    let sessions = [(); 2].map(|()| {
        let hook = bed.owner.clone();
        std::thread::spawn(move || {
            let began = Instant::now();
            hook.sync_on_head_move(end());
            began.elapsed()
        })
    });
    for session in sessions {
        assert!(session.join().unwrap() >= WHOLE_WAIT);
    }
    bed.at_once();
    bed.go();
    wait(|| bed.reported());
    assert_eq!(bed.told(), [commit]);
    bed.ends();
}

/// What moves `HEAD` while the look for a commit goes on has its own report,
/// and the commit that it left behind has none that says too much.
#[test]
#[ignore = "requires paired Node executables"]
fn a_move_during_the_look_is_reported_as_well() {
    let moves: [&[&str]; 4] = [
        &["commit", "-q", "--allow-empty", "-m", "second"],
        &["commit", "-q", "--amend", "--allow-empty", "-m", "other"],
        &["checkout", "-q", "one"],
        &["rebase", "-q", "one"],
    ];
    for args in moves {
        for asks in [true, false] {
            let bed = Bed::new();
            bed.stop();
            let first = bed.commit();
            bed.in_vain();
            bed.git(args);
            let last = bed.head();
            if asks {
                bed.hook();
            }
            bed.go();
            wait(|| bed.reported());
            let told = bed.told();
            assert_eq!(told[0], last, "{args:?}");
            let others = &told[1..];
            assert!(others.iter().all(|c| *c == first), "{args:?}: {told:?}");
            assert!(others.len() < 2, "{args:?}: {told:?}");
            bed.ends();
        }
    }
}

/// A rebase that waits for its user has no report, and its end has one.
#[test]
#[ignore = "requires paired Node executables"]
fn a_rebase_that_stops_halfway_is_reported_at_its_end() {
    let bed = Bed::new();
    bed.commit();
    bed.hook();
    wait(|| bed.reported());
    bed.commit();
    // Else the same commit comes out of it in the same second.
    let who = "user.name=another";
    let edit = "core.editor=true";
    let todo = "sequence.editor=sed -i.bak '1s/^pick/edit/'";
    let rebase = [
        "rebase",
        "-q",
        "-i",
        "--keep-empty",
        "--force-rebase",
        "HEAD~2",
    ];
    bed.git(&[&["-c", who, "-c", edit, "-c", todo][..], &rebase].concat());
    let half = bed.head();
    for n in 0..4 {
        assert!(bed.hook() < NO_WAIT || n == 0);
    }
    assert!(!bed.told().contains(&half));
    bed.git(&["-c", edit, "rebase", "--continue"]);
    bed.hook();
    wait(|| bed.reported());
    assert!(!bed.told().contains(&half));
    bed.ends();
}

/// The owner ends before its look. The next one finds the commit at its start.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_during_the_look_loses_no_report() {
    let bed = Bed::new();
    bed.stop();
    let commit = bed.commit();
    bed.in_vain();
    bed.go();
    bed.owner.retire(end()).unwrap();
    let Bed { repo, _pool, .. } = bed;
    let owner = _pool.start(settings(&repo.root)).unwrap();
    let bed = Bed { repo, owner, _pool };
    wait(|| {
        bed.hook();
        bed.reported()
    });
    assert_eq!(bed.told(), [commit]);
    bed.ends();
}

/// Git fails for longer than a whole look has tries. A later hook begins anew.
#[test]
#[ignore = "requires paired Node executables"]
fn a_look_that_fails_silences_no_later_one() {
    let bed = Bed::new();
    let fails = bed.repo.root.parent().unwrap().join("fails");
    bed.git_first("\n[ -e ../fails ] && exit 128\n");
    fs::write(&fails, "").unwrap();
    let commit = bed.commit();
    bed.hook();
    // Its tries and the pauses between them take 10.25 s.
    std::thread::sleep(Duration::from_secs(12));
    assert!(!bed.reported());
    fs::remove_file(&fails).unwrap();
    wait(|| {
        bed.hook();
        bed.reported()
    });
    assert_eq!(bed.told(), [commit]);
    bed.ends();
}

/// Each call of Git takes longer than a hook waits, as on a large repository or
/// a loaded computer. The report comes without another hook. No other session
/// is without an answer for longer than one listing. That is five calls of Git
/// on the engine's thread, 3.0 s here: the four of beta.266 and `git config`,
/// which takes a few milliseconds and spares other calls (032-1357).
#[test]
#[ignore = "requires paired Node executables"]
fn a_look_that_is_cut_off_has_its_report_and_silences_no_session() {
    let bed = Bed::new();
    let home = bed.repo.root.parent().unwrap();
    bed.git_first("\n[ -e ../slow ] && /bin/sleep .6\n");
    fs::write(home.join("slow"), "").unwrap();
    let commit = bed.commit();
    let (hook, began) = (bed.owner.clone(), Instant::now());
    let hook = std::thread::spawn(move || {
        hook.sync_on_head_move(end());
        began.elapsed()
    });
    let mut longest = Duration::ZERO;
    wait(|| {
        let asked = Instant::now();
        bed.owner.status(true, end()).unwrap();
        longest = longest.max(asked.elapsed());
        bed.reported()
    });
    assert!(hook.join().unwrap() >= WHOLE_WAIT);
    println!("longest time without an answer: {longest:?}");
    assert!(longest < Duration::from_millis(3500), "{longest:?}");
    assert_eq!(bed.told(), [commit]);
    bed.ends();
}

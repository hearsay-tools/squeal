#[test]
fn review1131_cleaner_static_guards() {
 use std::os::unix::fs::symlink;
 let top=tempfile::tempdir().unwrap(); let runs=top.path().join("runs");fs::create_dir(&runs).unwrap();
 let foreign=tempfile::tempdir().unwrap(); let child=foreign.path().join("id");fs::create_dir(&child).unwrap();fs::write(child.join("sentinel"),"keep").unwrap();
 for id in ["", ".", "..", "../id", "two/parts"] {remove_log(&runs,id).unwrap();assert!(runs.is_dir());}
 symlink(&child,runs.join("leaf")).unwrap();remove_log(&runs,"leaf").unwrap();assert!(child.join("sentinel").is_file());
 fs::remove_dir(&runs).unwrap_err();fs::remove_file(runs.join("leaf")).unwrap();fs::remove_dir(&runs).unwrap();symlink(foreign.path(),&runs).unwrap();remove_log(&runs,"id").unwrap();assert!(child.join("sentinel").is_file());
 fs::remove_file(&runs).unwrap();fs::create_dir(&runs).unwrap();fs::create_dir(runs.join("id")).unwrap();fs::write(runs.join("id/real"),"owned").unwrap();remove_log(&runs,"id").unwrap();assert!(!runs.join("id").exists());
 println!("RAW static_remove cases=8 pass=8");
}

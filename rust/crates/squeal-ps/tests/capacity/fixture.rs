//! A `/proc` tree from a scenario's process list, written as `oracle.mjs` writes it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use squeal_json::Value;

/// A private directory under the system's temp dir, removed on drop.
pub struct Root(PathBuf);

impl Root {
    pub fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "squeal-ps-capacity-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir(&path).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        }
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Replaces `proc/` with `spec`: `{ stat, ps: [process], files?, none? }`.
    pub fn write(&self, spec: &Value) {
        let proc = self.0.join("proc");
        unlock(&proc);
        let _ = fs::remove_dir_all(&proc);
        if spec["none"].as_bool() == Some(true) {
            return;
        }
        fs::create_dir(&proc).unwrap();
        if let Some(stat) = spec["stat"].as_str() {
            fs::write(proc.join("stat"), stat).unwrap();
        }
        for p in spec["ps"].as_array().unwrap() {
            write_process(&proc, p);
        }
        if let Some(files) = spec["files"].as_object() {
            for (path, text) in files.iter() {
                let path = proc.join(&*path.to_string_lossy());
                fs::write(path, text.as_str().unwrap()).unwrap();
            }
        }
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        unlock(&self.0.join("proc"));
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn n(v: &Value) -> i64 {
    v.as_i64().unwrap()
}

fn write_process(proc: &Path, p: &Value) {
    let pid = n(&p["pid"]);
    let dir = proc.join(pid.to_string());
    fs::create_dir(&dir).unwrap();
    let comm = p["comm"]
        .as_str()
        .map_or_else(|| format!("p{pid}"), str::to_owned);
    let (cpu, child) = (&p["cpu"], &p["child"]);
    let line = format!(
        "{pid} ({comm}) {} {} 0 0 0 -1 0 0 0 0 0 {} {} {} {} 20 {} 1 0 {} 0 0\n",
        p["state"].as_str().unwrap(),
        n(&p["ppid"]),
        n(&cpu[0]),
        n(&cpu[1]),
        n(&child[0]),
        n(&child[1]),
        n(&p["nice"]),
        n(&p["start"]),
    );
    fs::write(dir.join("stat"), line).unwrap();
    let task = dir.join("task");
    match &p["tasks"] {
        Value::String(s) if s.as_str() == Some("file") => fs::write(&task, "").unwrap(),
        Value::Object(tasks) => {
            for (tid, kids) in tasks.iter() {
                write_task(&task.join(&*tid.to_string_lossy()), kids);
            }
        }
        _ => write_task(&task.join(pid.to_string()), &p["kids"]),
    }
}

/// One thread: `children` from a pid list, raw text, or a directory where it cannot be read.
fn write_task(dir: &Path, kids: &Value) {
    fs::create_dir_all(dir).unwrap();
    let children = dir.join("children");
    match kids {
        Value::String(s) if s.as_str() == Some("dir") => fs::create_dir(children).unwrap(),
        Value::String(s) => fs::write(children, &*s.to_string_lossy()).unwrap(),
        list => {
            let text: String = list
                .as_array()
                .unwrap()
                .iter()
                .map(|k| format!("{} ", n(k)))
                .collect();
            fs::write(children, text).unwrap();
        }
    }
}

/// A test may leave `proc/` execute-only; removing it needs it listable and writable again.
fn unlock(proc: &Path) {
    #[cfg(unix)]
    if proc.is_dir() {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(proc, fs::Permissions::from_mode(0o700));
    }
}

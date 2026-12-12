use squeal_engine::{outcomes::*, paths::PathId, revision::*};
use squeal_json::{Value, array, object};
use squeal_keys::{files::ObjectFormat, volatile::TempRoots};
use squeal_store::repos::TestFileRef;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn file() -> TestFileRef {
    TestFileRef::new("", "test.js")
}
pub fn local(_: &TestFileRef) -> Option<Current> {
    Some(Current::local("key"))
}
pub fn pass() -> Value {
    object! {
        "end" => "completed", "durationMs" => 1, "failure" => Value::Null,
        "completedFiles" => array![file().json()], "fileErrors" => array![],
        "results" => array![object!{
            "check" => object!{"kind"=>"test", "project"=>"", "testPath"=>"test.js", "fullName"=>"works"},
            "outcome"=>"pass", "durationMs"=>1, "errors"=>array![], "location"=>Value::Null
        }]
    }
}

pub fn with(mut report: Value, key: &str, value: impl Into<Value>) -> Value {
    let Value::Object(ref mut obj) = report else {
        panic!("expected object")
    };
    obj.insert(key, value);
    report
}

pub fn fail(text: &str) -> Value {
    let error = object! {"message"=>text, "name"=>"Error", "stack"=>Value::Null, "location"=>Value::Null,"diff"=>Value::Null};
    let result = with(pass()["results"][0].clone(), "outcome", "fail");
    with(
        pass(),
        "results",
        array![with(result, "errors", array![error])],
    )
}

pub struct Tree {
    pub root: PathBuf,
    pub ledger: Ledger,
    pub out: Outcomes,
}
impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

pub fn disk(root: &Path) -> Disk<'_, impl FnMut() -> i64> {
    Disk::new(root, ObjectFormat::Sha1, || 4_000_000_000_000).unwrap()
}

impl Tree {
    pub fn new(name: &str) -> Self {
        let root =
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let mut tree = Self {
            root,
            ledger: Ledger::default(),
            out: Outcomes::new("tree", TempRoots::new(&["/mine"])),
        };
        tree.change("test.js", "test");
        tree.change("helper", "one");
        tree
    }
    pub fn change(&mut self, name: &str, bytes: &str) {
        self.replace(name, bytes);
        self.sync(name);
    }
    pub fn replace(&self, name: &str, bytes: &str) {
        fs::write(self.root.join("tmp"), bytes).unwrap();
        fs::rename(self.root.join("tmp"), self.root.join(name)).unwrap();
    }
    pub fn sync(&mut self, name: &str) {
        let id = self.ledger.intern(name.as_bytes()).unwrap();
        let batch = Batch {
            trigger: Trigger::Watch,
            created_at: 10,
            candidates: vec![Candidate::file(id)],
            head: HeadState {
                head: Some("base".into()),
                dirty: true,
                unmerged: None,
            },
        };
        let staged = self.ledger.stage(&mut disk(&self.root), batch).unwrap();
        self.ledger.accept(staged).unwrap();
    }
    pub fn inputs(&self) -> Vec<PathId> {
        ["test.js", "helper"]
            .map(|s| self.ledger.paths().lookup(s.as_bytes()).unwrap())
            .to_vec()
    }
    pub fn select(&self) -> Selection {
        Selection::new(file(), "key", self.inputs())
    }
    pub fn start(&mut self, seq: u64) {
        self.out
            .start(seq, format!("run{seq}"), &self.ledger, vec![self.select()])
            .unwrap();
    }
    pub fn finish(&mut self, seq: u64, c: Completion<'_>) -> ResultBatch {
        self.settle(seq, c, local)
    }
    pub fn settle(
        &mut self,
        seq: u64,
        c: Completion<'_>,
        current: impl FnMut(&TestFileRef) -> Option<Current>,
    ) -> ResultBatch {
        let batch = self
            .out
            .finish(seq, c, &self.ledger, &mut disk(&self.root), 20, current)
            .unwrap()
            .clone();
        self.out.ack(seq).unwrap();
        batch
    }
    pub fn run(&mut self, seq: u64, report: &Value) -> FileOutcome {
        self.start(seq);
        self.finish(seq, Completion::Report(report)).files.remove(0)
    }
    pub fn known(&self) -> &Known {
        self.out.known(&self.ledger, &file()).unwrap()
    }
}

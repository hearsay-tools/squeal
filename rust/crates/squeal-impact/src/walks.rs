//! Only a walk at the listed key is exact. A fallback keeps its own
//! environment hash, even if a newer setup was stored for the project.
use crate::model::{Id, Paths, Stale};
use miniz_oxide::inflate::{TINFLStatus, decompress_to_vec};
use rusqlite::{OptionalExtension, params};
use squeal_store::{Snapshot, StoreError, repos::TestFileKey};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    rc::Rc,
};

type Edges = HashMap<Id, Vec<Id>>;
#[derive(Default)]
pub struct Walk {
    pub edges: Edges,
    roots: Vec<Id>,
    pub parents: HashMap<Id, Id>,
}
impl Walk {
    fn new(edges: Edges, roots: Vec<Id>) -> Self {
        let mut walk = Self {
            edges,
            roots,
            parents: HashMap::new(),
        };
        walk.parents = walk.search(|_, _| false);
        walk
    }
    pub fn reaches(&self, p: Id) -> bool {
        self.parents.contains_key(&p)
    }
    /// A root is its own parent. Static imports precede dynamic imports when
    /// two shortest chains tie. Never remove the node itself on a node cut.
    pub fn search(&self, cut: impl Fn(Id, Id) -> bool) -> HashMap<Id, Id> {
        let mut queue = VecDeque::from(self.roots.clone());
        let mut parents: HashMap<_, _> = self.roots.iter().map(|&p| (p, p)).collect();
        while let Some(p) = queue.pop_front() {
            for &q in self.edges.get(&p).into_iter().flatten() {
                if !parents.contains_key(&q) && !cut(p, q) {
                    parents.insert(q, p);
                    queue.push_back(q);
                }
            }
        }
        parents
    }
}
#[derive(Default)]
pub struct Environment {
    pub files: HashSet<Id>,
    pub ordered: Vec<Id>,
    pub walk: Walk,
}
pub struct Graph {
    pub imports: Walk,
    pub env: Rc<Environment>,
}

pub const UNEXPECTED_EOF: &str = "unexpected end of file";

fn decode(db: &Snapshot, paths: &mut Paths, bytes: &[u8]) -> Result<Edges, StoreError> {
    let bad = |reason| StoreError::Decode {
        store: db.store().into(),
        column: "imports".into(),
        reason,
    };
    let raw = decompress_to_vec(bytes).map_err(|error| match error.status {
        TINFLStatus::FailedCannotMakeProgress | TINFLStatus::NeedsMoreInput => {
            bad(UNEXPECTED_EOF.into())
        }
        status => bad(format!("raw deflate does not inflate: {status:?}")),
    })?;
    let value = db.json("imports", &String::from_utf8_lossy(&raw))?;
    let mut edges = Edges::new();
    for row in value
        .as_array()
        .ok_or_else(|| bad("expected walk".into()))?
    {
        let from = paths.intern(
            row[0]
                .as_js_str()
                .ok_or_else(|| bad("expected importer".into()))?,
        );
        let mut targets = paths.list(&row[1]);
        targets.extend(paths.list(&row[2]));
        edges.insert(from, targets);
    }
    Ok(edges)
}

fn environment(
    db: &Snapshot,
    paths: &mut Paths,
    project: &str,
    hash: &str,
) -> Result<Environment, StoreError> {
    let row = db
        .connection()
        .query_row(
            "SELECT files,roots,imports FROM environment_walks WHERE project=? AND environment=?",
            [project, hash],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Vec<u8>>(2)?,
                ))
            },
        )
        .optional()
        .map_err(|e| db.error(e))?;
    let Some((files, roots, imports)) = row else {
        return Ok(Environment::default());
    };
    let ordered = paths.list(&db.json("files", &files)?);
    let roots = paths.list(&db.json("roots", &roots)?);
    let walk = Walk::new(decode(db, paths, &imports)?, roots);
    Ok(Environment {
        files: ordered.iter().copied().collect(),
        ordered,
        walk,
    })
}

#[derive(Default)]
pub struct Environments(HashMap<(String, String), Rc<Environment>>);
impl Environments {
    pub fn read(
        &mut self,
        db: &Snapshot,
        paths: &mut Paths,
        row: &TestFileKey,
        fallback: bool,
        stale: &mut Stale,
    ) -> Result<Option<(Graph, Option<i64>)>, StoreError> {
        let file = &row.test_file;
        let fetch = |sql, args: &[&dyn rusqlite::ToSql]| {
            db.connection()
                .query_row(sql, args, |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Vec<u8>>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .optional()
                .map_err(|e| db.error(e))
        };
        let exact = fetch(
            "SELECT environment,imports,recorded_at FROM test_file_imports WHERE project=? AND path=? AND key=?",
            params![file.project, file.path, row.key],
        )?;
        let (data, time) = match exact {
            Some(found) => (found, None),
            None if fallback => {
                let Some(found) = fetch(
                    "SELECT environment,imports,recorded_at FROM test_file_imports
                     WHERE project=? AND path=? ORDER BY recorded_at DESC,key DESC LIMIT 1",
                    params![file.project, file.path],
                )?
                else {
                    return Ok(None);
                };
                stale.walks.push(found.2);
                let time = found.2;
                (found, Some(time))
            }
            None => return Ok(None),
        };
        let (hash, bytes, _) = data;
        let key = (file.project.clone(), hash);
        if !self.0.contains_key(&key) {
            let env = environment(db, paths, &key.0, &key.1)?;
            self.0.insert(key.clone(), Rc::new(env));
        }
        let imports = Walk::new(decode(db, paths, &bytes)?, vec![paths.id(&file.path)]);
        Ok(Some((
            Graph {
                imports,
                env: Rc::clone(&self.0[&key]),
            },
            time,
        )))
    }
}

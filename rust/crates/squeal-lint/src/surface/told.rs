//! The delivery cursor is a transition id, never a wall clock. ESLint keeps its original key.
use super::*;

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct LintToldMark {
    pub transition: i64,
    pub keying: i64,
    pub deferred: Vec<(LintCheckId, i64)>,
    pub failures: i64,
    pub offs: i64,
}
pub fn lint_check_name(id: &LintCheckId) -> String {
    match id.tool {
        LintTool::Eslint => id.path.clone(),
        LintTool::Oxlint => format!("{}\0oxlint", id.path),
    }
}
pub fn lint_check_of(name: &str) -> Option<LintCheckId> {
    let (path, tool) = name.split_once('\0').unwrap_or((name, "eslint"));
    Some(LintCheckId {
        path: path.into(),
        tool: LintTool::parse(tool)?,
    })
}
pub fn told_key(c: &Consumer) -> String {
    format!("lint-told:{}", c.keys().join(":"))
}
pub fn read_told(
    db: &LintStore<impl LintConnection>,
    c: &Consumer,
) -> Result<Option<LintToldMark>> {
    let Some(raw) = db.meta(&told_key(c))? else {
        return Ok(None);
    };
    let decode = || {
        let v = parse(&raw).ok()?;
        let deferred = v["deferred"]
            .as_array()?
            .iter()
            .filter_map(|row| {
                let check = LintCheckId {
                    path: row[0].as_str()?.into(),
                    tool: LintTool::parse(row[2].as_str().unwrap_or("eslint"))?,
                };
                Some((check, row[1].as_i64()?))
            })
            .collect();
        Some(LintToldMark {
            transition: v["transition"].as_i64()?,
            keying: v["keying"].as_i64()?,
            deferred,
            failures: v["failures"].as_i64().unwrap_or(0),
            offs: v["offs"].as_i64().unwrap_or(0),
        })
    };
    Ok(decode())
}
pub fn write_told(
    db: &LintStore<impl LintConnection>,
    c: &Consumer,
    m: &LintToldMark,
) -> Result<()> {
    let deferred: Vec<_> = m
        .deferred
        .iter()
        .map(|(check, id)| match check.tool {
            LintTool::Eslint => array![&check.path, *id],
            LintTool::Oxlint => array![&check.path, *id, "oxlint"],
        })
        .collect();
    let mark = object! {"transition"=>m.transition,"keying"=>m.keying,"deferred"=>deferred,"failures"=>m.failures,"offs"=>m.offs};
    db.set_meta(&told_key(c), &to_string(&mark))
}
pub fn forget_told(db: &LintStore<impl LintConnection>, c: &Consumer) -> Result<()> {
    db.delete_meta(&told_key(c))
}
pub fn from_id(m: &LintToldMark) -> i64 {
    m.deferred
        .iter()
        .fold(m.transition, |n, (_, id)| n.min(*id))
}

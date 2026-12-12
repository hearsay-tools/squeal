//! `store-processes.ts` (spec 021 D22.2): the store processes, read from the process table by
//! their command line, `node <squeal> store-process <common dir> --store code`.

/// `PsStoreProcess`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsStoreProcess {
    pub pid: f64,
    /// The store file it writes: `code` for `code.sqlite`.
    pub file: String,
    /// The clone's common dir from its command line; `None` when it names none.
    pub common_dir: Option<String>,
}

/// `SCRIPT`: `/(?:^|\/)(?:squeal|squeal\.mjs|squeal\/dist\/cli\/index\.js)$/`, the `squeal`
/// scripts a process of Squeal runs.
pub fn is_script(arg: &str) -> bool {
    ["squeal", "squeal.mjs", "squeal/dist/cli/index.js"]
        .iter()
        .any(|s| arg == *s || arg.strip_suffix(s).is_some_and(|head| head.ends_with('/')))
}

/// `storeProcessOf`: the store process whose arguments are `args`; `None` for any other.
pub fn store_process_of(pid: f64, args: &[String]) -> Option<PsStoreProcess> {
    let at = args.iter().position(|a| a == "store-process")?;
    if at < 1 || !is_script(&args[at - 1]) {
        return None;
    }
    let flag = args[at..]
        .iter()
        .position(|a| a == "--store")
        .map(|i| i + at);
    Some(PsStoreProcess {
        pid,
        file: match flag {
            None => "code".to_owned(),
            Some(f) => args
                .get(f + 1)
                .cloned()
                .unwrap_or_else(|| "code".to_owned()),
        },
        common_dir: args.get(at + 1).cloned(),
    })
}

/// `storeProcessLines`: the lines `squeal ps` shows for them; none with none.
pub fn store_process_lines(stores: &[PsStoreProcess]) -> Vec<String> {
    if stores.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![String::new(), "Store processes".to_owned()];
    for s in stores {
        lines.push(format!(
            "  {}  {}.sqlite of {}",
            squeal_json::number(s.pid),
            s.file,
            s.common_dir.as_deref().unwrap_or("an unknown clone")
        ));
    }
    lines
}

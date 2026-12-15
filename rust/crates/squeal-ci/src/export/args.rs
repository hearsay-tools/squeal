#[derive(Default)]
pub struct ExportArgs {
    pub parts: Vec<String>,
    pub carry: Vec<String>,
    pub out: Option<String>,
    pub select: Option<String>,
    pub with_input_hashes: bool,
}
pub fn parse_export(args: &[String]) -> Result<ExportArgs, String> {
    let mut a = ExportArgs::default();
    let mut rest = args.iter().peekable();
    while let Some(arg) = rest.next() {
        let (k, v) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v.to_owned())));
        match k {
            "--parts" | "--carry" => {
                let list = v.map_or_else(
                    || {
                        let mut list = vec![];
                        while let Some(s) = rest.next_if(|s| !s.starts_with("--")) {
                            list.push(s.clone());
                        }
                        list
                    },
                    |s| vec![s],
                );
                if list.is_empty() || list.iter().any(String::is_empty) {
                    return Err(if k == "--parts" {
                        "--parts names no directory"
                    } else {
                        "--carry names no export"
                    }
                    .into());
                }
                if k == "--parts" {
                    a.parts.extend(list)
                } else {
                    a.carry.extend(list)
                }
            }
            "--out" | "--select" => {
                let value = v
                    .or_else(|| rest.next().cloned())
                    .filter(|s| !s.is_empty())
                    .ok_or(if k == "--out" {
                        "--out names no file"
                    } else {
                        "--select names no manifest"
                    })?;
                if k == "--out" {
                    a.out = Some(value)
                } else {
                    a.select = Some(value)
                }
            }
            _ if arg == "--with-input-hashes" => a.with_input_hashes = true,
            _ => return Err(format!("unknown argument \"{arg}\"")),
        }
    }
    if a.parts.is_empty() && (a.carry.is_empty() || a.select.is_none()) {
        return Err("no --parts: name the directories the shards wrote".into());
    }
    Ok(a)
}

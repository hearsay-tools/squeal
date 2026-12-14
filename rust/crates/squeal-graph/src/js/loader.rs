use std::path::PathBuf;

#[derive(Default, Debug)]
pub struct LoaderChain {
    pub tsx: bool,
    pub preloads: Vec<Preload>,
    pub conditions: Vec<String>,
    pub unrecognized: Vec<String>,
}

#[derive(Debug)]
pub struct Preload {
    pub specifier: String,
    pub require: bool,
    pub path: bool,
}

/// `TSX_TSCONFIG_PATH` (relative to cwd or absolute) and optional runner
/// overrides such as Jest's moduleFileExtensions and empty alias list.
#[derive(Default, Debug)]
pub struct GraphOptions {
    pub tsconfig_path: Option<PathBuf>,
    pub extensions: Option<Vec<String>>,
    pub extension_alias: Option<Vec<(String, Vec<String>)>>,
}

pub fn read_loader_chain(argv: &[&str]) -> LoaderChain {
    let mut chain = LoaderChain::default();
    let mut args = argv.iter().copied();
    while let Some(arg) = args.next() {
        let (flag, value) = arg
            .split_once('=')
            .map_or((arg, None), |(f, v)| (f, Some(v)));
        if !matches!(
            flag,
            "--import"
                | "--require"
                | "-r"
                | "--loader"
                | "--experimental-loader"
                | "--conditions"
                | "-C"
        ) {
            continue;
        }
        let Some(value) = value.or_else(|| args.next()) else {
            break;
        };
        if matches!(flag, "--conditions" | "-C") {
            chain.conditions.push(value.into());
        } else if matches!(value, "tsx" | "tsx/esm") {
            chain.tsx = true;
        } else if matches!(flag, "--loader" | "--experimental-loader") {
            chain.unrecognized.push(value.into());
        } else {
            chain.preloads.push(Preload {
                specifier: value.into(),
                require: flag != "--import",
                path: value.starts_with(['.', '/']) || value.starts_with("file:"),
            });
        }
    }
    chain
}

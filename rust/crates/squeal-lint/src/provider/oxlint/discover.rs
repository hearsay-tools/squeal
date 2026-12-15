use super::*;

#[derive(Debug, Clone)]
pub struct OxlintInstall {
    pub version: String,
    pub package_dir: PathBuf,
    pub bin: PathBuf,
}

/// Resolve the project's own tool, not a global binary on PATH.
pub fn discover_oxlint(root: &Path) -> Result<OxlintInstall, LintOff> {
    let path = root
        .ancestors()
        .map(|dir| dir.join("node_modules/oxlint"))
        .find(|dir| dir.join("package.json").exists())
        .ok_or_else(|| LintOff {
            off: format!("no oxlint installed in {}", root.display()),
        })?;
    let error = |msg: String| LintOff {
        off: format!("oxlint's package.json does not read: {msg}"),
    };
    let package_dir = path.canonicalize().map_err(|e| error(e.to_string()))?;
    let raw = fs::read_to_string(path.join("package.json")).map_err(|e| error(e.to_string()))?;
    let manifest = squeal_json::parse(&raw).map_err(|e| error(e.to_string()))?;
    let version = manifest["version"].as_str().unwrap_or("");
    let parsed = version.split_once('.').and_then(|(a, b)| {
        let minor = b.split(|c: char| !c.is_ascii_digit()).next()?;
        if !a.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        Some((a.parse::<u32>().ok()?, minor.parse::<u32>().ok()?))
    });
    if parsed.is_none_or(|v| v < (1, 65)) {
        return Err(LintOff {
            off: "oxlint 1.65 or later is needed".into(),
        });
    }
    let bin = &manifest["bin"];
    let bin = package_dir.join(
        bin.as_str()
            .or_else(|| bin["oxlint"].as_str())
            .unwrap_or("bin/oxlint"),
    );
    Ok(OxlintInstall {
        version: version.into(),
        package_dir,
        bin,
    })
}

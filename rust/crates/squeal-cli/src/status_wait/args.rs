use super::{Duration, NEEDS_TEST, Options};

pub(super) fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let (flag, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        let mut value = || {
            inline
                .or_else(|| args.next().map(String::as_str))
                .filter(|s| !s.is_empty())
        };
        match flag {
            "--wait" if options.wait.is_none() => {
                let ms = value()
                    .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
                    .and_then(|s| s.parse().ok())
                    .ok_or("--wait takes a whole number of milliseconds")?;
                options.wait = Some(Duration::from_millis(ms));
            }
            "--check" => options.checks.push(
                value()
                    .ok_or("--check takes a part of a check name")?
                    .into(),
            ),
            "--json" if inline.is_none() => options.json = true,
            "--full" if inline.is_none() => options.full = true,
            "--notes" if inline.is_none() => {
                options.notes = true;
                options.full = true;
            }
            _ if arg.starts_with("--") => return Err(format!("unknown option \"{arg}\"")),
            _ => options.paths.push(arg.clone()),
        }
    }
    if !options.checks.is_empty() && options.paths.is_empty() {
        return Err(NEEDS_TEST.into());
    }
    Ok(options)
}

//! Whose Git settings the key of a test has: those of the side where it runs
//! (032-1263). Its lane places it (`squeal_remote::places`). The live look at the
//! repository and the results of a run go by the same key.
use super::*;
use squeal_json::JsString;
use squeal_policy::InputMatcher;
use squeal_wire::runner::Places;

pub(super) struct Sides {
    here: InputMatcher,
    either: InputMatcher,
    files: HashSet<String>,
    there: Option<Arc<str>>,
}
impl Sides {
    pub fn new(places: &Places) -> io::Result<Self> {
        let globs =
            |globs: &[JsString]| InputMatcher::new(globs).map_err(|e| invalid(e.to_string()));
        let files = places.files.iter().filter_map(|f| f.as_str());
        Ok(Self {
            here: globs(&places.here)?,
            either: globs(&places.either)?,
            files: files.map(Into::into).collect(),
            there: places.settings.as_deref().map(Into::into),
        })
    }
}

/// The settings that the key of one test has.
pub(super) struct Settled {
    pub wants: Settings,
    /// A run there is a result of this key if its test found this.
    pub there: Option<Arc<str>>,
    pub segment: String,
}
impl Inputs<'_> {
    /// Without a test: of what belongs to all tests of a project.
    pub(super) fn settings(&self, test: Option<&str>) -> Settled {
        let own = match &self.head.config {
            Some(Config::Own { hash, .. }) => hash,
            _ => "",
        };
        let own = |also: &str| git_config_hash(&format!("{own}{also}"));
        let Some(sides) = &self.sides else {
            return Settled {
                wants: Settings::Own,
                there: None,
                segment: own(""),
            };
        };
        if test.is_some_and(|path| sides.here.matches(path)) {
            return Settled {
                wants: Settings::Own,
                there: None,
                segment: format!("there:{}", own("")),
            };
        }
        let there = sides.there.clone();
        let surely = |path: &str| !sides.either.matches(path) && !sides.files.contains(path);
        match &there {
            Some(hash) if test.is_some_and(surely) => Settled {
                wants: Settings::Machine,
                segment: format!("there:{}", git_config_hash(hash)),
                there,
            },
            _ => Settled {
                wants: Settings::Own,
                segment: format!("there:{}", own(&format!(" {there:?}"))),
                there,
            },
        }
    }
}

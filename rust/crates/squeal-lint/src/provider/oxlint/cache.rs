//! Cache keys match spec 026 D3. A missing, busy or malformed cache is only a miss.
use super::*;
use squeal_json::{Object, array, object, parse, to_string};
use squeal_keys::js::sorted_unique;

#[derive(Default)]
pub(super) struct Cache {
    pub store: Option<Arc<dyn LintBackend>>,
    entry: Option<Value>,
    meta: String,
    known: BTreeMap<String, bool>,
    order: Vec<String>,
}
impl Cache {
    pub fn hit(
        &mut self,
        options: &OxlintOptions,
        key: &str,
        format: ObjectFormat,
    ) -> Result<Option<Value>, LintOff> {
        self.meta = format!("oxlint.cache:{}", options.root.display());
        let Some(entry) = self.entry.clone().or_else(|| {
            let raw = self.store.as_ref()?.cache_read(&self.meta)?;
            parse(&raw).ok()
        }) else {
            return Ok(None);
        };
        if entry["key"] != key || entry["linted"].as_object().is_none() {
            return Ok(None);
        }
        let config = &entry["config"];
        if !config.is_null() {
            let (Some(_), Some(reads)) = (config["printed"].as_object(), config["held"].as_array())
            else {
                return Ok(None);
            };
            // A changed hash calls for a reload. An unprovable path forbids
            // even that reload, including when another hash changed first.
            let mut changed = false;
            for row in reads {
                let Some(path) = row[0].as_str() else {
                    return Ok(None);
                };
                let blob = disk(&options.root, path, format)?;
                changed |= row[1]["unobserved"].as_bool() == Some(true)
                    || !strings(&row[1]["others"]).any(|b| b == blob);
            }
            if changed {
                return Ok(None);
            }
        }
        Ok(Some(entry))
    }
    pub fn activate(&mut self, entry: Option<Value>, write: bool) {
        self.known.clear();
        self.order.clear();
        if let Some(obj) = entry.as_ref().and_then(|v| v["linted"].as_object()) {
            for (p, v) in obj.iter() {
                if let (Some(p), Some(v)) = (p.as_str(), v.as_bool()) {
                    self.known.insert(p.into(), v);
                    self.order.push(p.into());
                }
            }
        }
        self.entry = entry;
        if write {
            self.save();
        }
    }
    fn save(&self) {
        if let Some(entry) = &self.entry
            && let Some(store) = &self.store
        {
            // Cache writes are best effort. A busy backing leaves the memory entry valid.
            store.cache_write(&self.meta, to_string(entry));
        }
    }
    pub fn known(&self, path: &str) -> Option<bool> {
        self.known.get(path).copied()
    }
    pub fn warm(&self) -> bool {
        !self.known.is_empty()
    }
    pub fn remember(&mut self, paths: &[String], linted: impl Fn(&str) -> bool) {
        let Some(entry) = &mut self.entry else { return };
        let mut changed = false;
        for p in paths {
            let answer = linted(p);
            let prev = self.known.insert(p.clone(), answer);
            if prev.is_none() {
                self.order.push(p.clone());
            }
            changed |= prev != Some(answer);
        }
        if changed {
            let linted: Object = self
                .order
                .iter()
                .map(|p| (p.as_str(), self.known[p]))
                .collect();
            *entry = object! {"key"=>entry["key"].clone(),"config"=>entry["config"].clone(),"linted"=>linted};
            self.save();
        }
    }
}
impl OxlintProvider {
    pub(super) fn configure(
        &mut self,
        install: &OxlintInstall,
        configs: &mut ConfigSet,
    ) -> Result<BTreeMap<String, LintHeld>, LintOff> {
        if configs.above.is_some() {
            configs.native = false;
            return Ok(BTreeMap::new());
        }
        let blobs: Vec<_> = sorted_unique(configs.hashes.keys())
            .into_iter()
            .map(|p| (p.clone(), &configs.hashes[&p]))
            .collect();
        let key = squeal_keys::digest::sha256_text(&to_string(&array![
            1_i64,
            &install.version,
            install.bin.to_string_lossy().as_ref(),
            self.format_name(),
            blobs
        ]));
        configs.verify(&self.options.root, self.format, &[])?;
        let hit = self
            .cache
            .hit(&self.options, &key, self.format)?
            .filter(|v| v["config"].is_null() != configs.has_root);
        let mut held = BTreeMap::new();
        let (entry, write, keep) = if let Some(hit) = hit {
            for row in hit["config"]["held"].as_array().into_iter().flatten() {
                if let Some(p) = row[0].as_str() {
                    held.insert(
                        p.to_owned(),
                        LintHeld {
                            others: strings(&row[1]["others"]).map(str::to_owned).collect(),
                            ..Default::default()
                        },
                    );
                }
            }
            (Some(hit), false, true)
        } else if !configs.has_root {
            (
                Some(object! {"key"=>key,"config"=>Value::Null,"linted"=>Object::new()}),
                true,
                true,
            )
        } else {
            let run = self.run(
                install,
                configs,
                true,
                &["--print-config", "--threads", "1"],
                &[],
            )?;
            held = run.held;
            let printed = parse(&run.process.stdout)
                .ok()
                .filter(|v| v.as_object().is_some())
                .map(|v| {
                    object! {
                        "typeAware"=>v["options"]["typeAware"].as_bool()==Some(true),
                        "importPlugin"=>strings(&v["plugins"]).any(|s|s=="import"),
                        "javascript"=>v["jsPlugins"].as_array().is_some_and(|a|!a.is_empty())
                    }
                });
            let entry = printed.map(|printed| {
                let reads: Vec<_> = run
                    .held_order
                    .iter()
                    .map(|path| array![path, object! {"others" => &held[path].others}])
                    .collect();
                let config = object! {"printed" => printed, "held" => reads};
                object! {"key" => key, "config" => config, "linted" => Object::new()}
            });
            (entry, true, run.unknown.is_none())
        };
        if let Some(entry) = &entry {
            let p = &entry["config"]["printed"];
            if p["typeAware"].as_bool() == Some(true) {
                return Err(LintOff {
                    off: "oxlint with type-aware rules is not supported yet".into(),
                });
            }
            configs.import_plugin |= p["importPlugin"].as_bool() == Some(true);
            configs.javascript |= p["javascript"].as_bool() == Some(true);
        }
        // With a config at the root, oxlint itself has to say it too.
        let printed = entry
            .as_ref()
            .map(|e| &e["config"]["printed"]["javascript"]);
        configs.native &= held.is_empty()
            && (!configs.has_root || printed.and_then(Value::as_bool) == Some(false));
        for p in held.keys() {
            if !configs.files.contains(p) {
                configs
                    .hashes
                    .insert(p.clone(), disk(&self.options.root, p, self.format)?);
                configs.closure.push(p.clone());
            }
        }
        configs.closure = sorted_unique(&configs.closure);
        self.cache.activate(if keep { entry } else { None }, write);
        Ok(held)
    }
}

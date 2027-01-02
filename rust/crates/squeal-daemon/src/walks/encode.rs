//! The bytes of one file of walks, which `decode` reads.
use super::{FORMAT, WalkPrint};
use squeal_keys::digest::sha256;
use squeal_wire::runner::{Closure, FileImports};
use std::{collections::HashMap, sync::Arc};

/// Every text, once each, in the order in which they come.
#[derive(Default)]
struct Texts<'a> {
    ids: HashMap<&'a str, u64>,
    /// Walks have most of their names in common, and one copy of each. So
    /// millions of them are known by their address, without a look at the text.
    seen: HashMap<*const u8, u64>,
    out: Vec<u8>,
}

impl<'a> Texts<'a> {
    fn id(&mut self, text: &'a str) -> u64 {
        let next = self.ids.len() as u64;
        *self.ids.entry(text).or_insert_with(|| {
            number(&mut self.out, text.len() as u64);
            self.out.extend_from_slice(text.as_bytes());
            next
        })
    }
    /// The borrow keeps the address from being used again.
    fn shared(&mut self, text: &'a Arc<str>) -> u64 {
        if let Some(&id) = self.seen.get(&text.as_ptr()) {
            return id;
        }
        let id = self.id(text);
        self.seen.insert(text.as_ptr(), id);
        id
    }
    fn all(&mut self, texts: &'a [Arc<str>]) -> Vec<u64> {
        texts.iter().map(|t| self.shared(t)).collect()
    }
}

/// The same for modules.
#[derive(Default)]
struct Modules {
    ids: HashMap<Vec<u8>, u64>,
    seen: HashMap<*const FileImports, u64>,
    out: Vec<u8>,
}

impl Modules {
    fn id<'a>(&mut self, module: &'a Arc<FileImports>, texts: &mut Texts<'a>) -> u64 {
        if let Some(&id) = self.seen.get(&Arc::as_ptr(module)) {
            return id;
        }
        let fixed = [texts.shared(&module.path), texts.id(&module.sha1)];
        let mut bytes = vec![];
        numbers(&mut bytes, &fixed);
        numbers(&mut bytes, &texts.all(&module.static_paths));
        numbers(&mut bytes, &texts.all(&module.dynamic));
        let next = self.ids.len() as u64;
        let id = *self.ids.entry(bytes).or_insert_with_key(|bytes| {
            self.out.extend_from_slice(bytes);
            next
        });
        self.seen.insert(Arc::as_ptr(module), id);
        id
    }
}

fn number(out: &mut Vec<u8>, mut n: u64) {
    while n > 0x7f {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}
fn numbers(out: &mut Vec<u8>, list: &[u64]) {
    number(out, list.len() as u64);
    list.iter().for_each(|&n| number(out, n));
}

pub(super) fn encode(rows: &[(&WalkPrint, &Closure)]) -> Vec<u8> {
    let (mut texts, mut modules) = (Texts::default(), Modules::default());
    let mut body = vec![];
    let mut count = 0;
    for (print, walk) in rows {
        // The engine offers no other.
        let (Some(imports), Some(packages)) = (&walk.imports, &walk.packages) else {
            continue;
        };
        let lists = [&packages.imports, &packages.runner];
        if lists
            .iter()
            .any(|l| l.iter().any(|p| p.name.as_str().is_none()))
        {
            continue;
        }
        count += 1;
        body.extend_from_slice(*print);
        let file = &walk.test_file;
        numbers(&mut body, &[texts.id(&file.project), texts.id(&file.path)]);
        numbers(&mut body, &texts.all(&walk.paths));
        let imports = imports.iter().map(|i| modules.id(i, &mut texts));
        numbers(&mut body, &imports.collect::<Vec<_>>());
        for list in lists {
            number(&mut body, list.len() as u64);
            for p in list {
                let name = p.name.as_str().unwrap_or_default();
                let ids = [texts.id(&p.from), texts.id(name), u64::from(p.manifest)];
                numbers(&mut body, &ids);
            }
        }
        let builtins = packages.builtins.iter().map(|b| texts.id(b));
        numbers(&mut body, &builtins.collect::<Vec<_>>());
    }
    let mut out = FORMAT.to_vec();
    for table in [texts.ids.len(), modules.ids.len(), count] {
        number(&mut out, table as u64);
    }
    out.extend(texts.out);
    out.extend(modules.out);
    out.extend(body);
    let end = sha256(&[&out]);
    out.extend_from_slice(&end);
    out
}

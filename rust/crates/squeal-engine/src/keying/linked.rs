//! A name that goes through a link of the project (032-613). What a run once read
//! stays an input, by the name that it had then. If a link stands there now, the
//! link and the file that it leads to are the inputs in its place. A name in the
//! walk of today is not one of these: with `preserveSymlinks` the runner knows
//! the module by it, and does not hear of an edit of the real file.
//! Behind a link that leads outside nothing tells of an edit, so a test that
//! imports from there keeps no result, whether the file is there or not.
use super::names::{Name, Names};
use crate::listing::{Leads, Place};
use std::{collections::HashMap, io};

#[derive(Clone)]
pub(super) enum Input {
    Plain,
    /// The inputs in place of the name.
    Linked(Box<[Name]>),
    /// Why its test keeps no result.
    Outside(String),
}

/// For one plan.
pub(super) struct Linked<'a> {
    leads: &'a Leads,
    names: HashMap<Name, Input>,
}

impl<'a> Linked<'a> {
    pub fn new(leads: &'a Leads) -> Self {
        Self {
            leads,
            names: HashMap::new(),
        }
    }
    pub fn of(&mut self, table: &mut Names, name: Name) -> io::Result<&Input> {
        if !self.leads.leading() || table.listing(name) {
            return Ok(&Input::Plain);
        }
        if !self.names.contains_key(&name) {
            let text = table.text(name);
            let input = match self.leads.place(text) {
                None => Input::Plain,
                Some(Place::Outside(link)) => {
                    Input::Outside(format!("it imports {text}, a file behind the link {link}"))
                }
                Some(Place::Inside(links, path)) => {
                    let names = links.iter().chain([&path]).map(|n| table.add(n));
                    Input::Linked(names.collect::<io::Result<_>>()?)
                }
            };
            self.names.insert(name, input);
        }
        Ok(&self.names[&name])
    }
}

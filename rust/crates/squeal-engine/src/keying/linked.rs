//! A name that goes through a link of the project (032-613). What a run once read
//! stays an input, by the name that it had then. If a link stands there now, the
//! link and the file that it leads to are the inputs in its place. A name in the
//! walk of today is not one of these: with `preserveSymlinks` the runner knows
//! the module by it, and does not hear of an edit of the real file.
//! Behind a link that leads outside nothing tells of an edit, so a test that
//! imports from there keeps no result, whether the file is there or not.
use super::names::{Name, Names};
use crate::listing::{Leads, Place};
use std::io;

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
    /// By name.
    names: Vec<Option<Input>>,
}

impl<'a> Linked<'a> {
    pub fn new(leads: &'a Leads) -> Self {
        Self {
            leads,
            names: vec![],
        }
    }
    /// False: `of` says `Plain` of every name.
    pub fn any(&self) -> bool {
        self.leads.leading()
    }
    pub fn of(&mut self, table: &mut Names, name: Name) -> io::Result<&Input> {
        if !self.any() || table.listing(name) {
            return Ok(&Input::Plain);
        }
        let slot = name.slot();
        if self.names.len() <= slot {
            self.names.resize_with(slot + 1, || None);
        }
        if self.names[slot].is_none() {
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
            self.names[slot] = Some(input);
        }
        Ok(self.names[slot].as_ref().unwrap_or(&Input::Plain))
    }
}

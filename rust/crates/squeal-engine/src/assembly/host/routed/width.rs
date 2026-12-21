//! 032-371: the local width table a routed host's local adapter sent last
//! (TS `values().widths`, `vitest/width.ts` `WidthAnswers`).
//!
//! Only the local adapter's own start reply and `values` events write it,
//! on the adapter's worker. The owner reads it for planning and remote asks
//! without the client lock. A destination's start reply never reaches it.
use squeal_json::Value;
use std::sync::{Arc, Mutex};

/// One routed instance's table. `Clone` shares it; `seeded` does not.
#[derive(Clone, Default)]
pub(in crate::assembly) struct Widths(Arc<Mutex<Option<Arc<Value>>>>);

impl Widths {
    /// The latest start or `values` event. A table that is not an object
    /// (TS `null` before a start, or a restarted host without one) resets.
    pub(super) fn set(&self, table: &Value) {
        let next = table.as_object().is_some().then(|| Arc::new(table.clone()));
        let old = std::mem::replace(&mut *self.0.lock().unwrap(), next);
        drop(old); // A large previous table is freed after the lock.
    }
    pub(in crate::assembly) fn table(&self) -> Option<Arc<Value>> {
        self.0.lock().unwrap().clone()
    }
    /// A separate instance starts from what is known now and then keeps its own.
    pub(super) fn seeded(&self) -> Self {
        Self(Arc::new(Mutex::new(self.table())))
    }
    /// TS `WidthAnswers.of(project, grant)` for one file reference.
    pub(super) fn tier_width(&self, file: &Value, grant: usize) -> usize {
        match (self.table(), file["project"].as_str()) {
            (Some(table), Some(project)) => of(&table, project, grant),
            _ => grant,
        }
    }
}

/// A project's positive `ceiling` and `floor` in `table`, if listed.
pub(in crate::assembly) fn limits(table: &Value, project: &str) -> Option<Limits> {
    let entry = table
        .get("projects")?
        .as_array()?
        .iter()
        .find(|p| p["project"] == project)?;
    let workers = |key: &str| {
        entry
            .get(key)?
            .as_i64()
            .filter(|n| *n > 0)
            .and_then(|n| usize::try_from(n).ok())
    };
    Some(Limits {
        ceiling: workers("ceiling"),
        floor: workers("floor"),
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::assembly) struct Limits {
    pub ceiling: Option<usize>,
    pub floor: Option<usize>,
}

/// TS `tierWidth(grant, ceiling, floor)`: a ceiling of 1 wins over the floor.
/// An unknown project runs at the grant, at least 1.
fn of(table: &Value, project: &str, grant: usize) -> usize {
    let Some(l) = limits(table, project) else {
        return grant.max(1);
    };
    if l.ceiling == Some(1) {
        return 1;
    }
    let width = grant.max(l.floor.unwrap_or(1));
    l.ceiling.map_or(width, |c| width.min(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use squeal_json::{array, object};

    fn table() -> Value {
        object! {"projects"=>array![
            object!{"project"=>"app","ceiling"=>2,"floor"=>2,"group"=>0},
            object!{"project"=>"one","ceiling"=>1,"floor"=>2,"group"=>0},
            object!{"project"=>"open","ceiling"=>Value::Null,"floor"=>1,"group"=>0},
        ]}
    }
    fn file(project: &str) -> Value {
        object! {"project"=>project,"path"=>"a.test.mjs"}
    }

    #[test]
    fn answers_like_ts_width_answers_of() {
        let w = Widths::default();
        w.set(&table());
        let at = |p: &str, g| w.tier_width(&file(p), g);
        assert_eq!([at("app", 1), at("app", 2), at("app", 4)], [2, 2, 2]);
        assert_eq!(
            [at("one", 1), at("one", 4)],
            [1, 1],
            "ceiling 1 beats floor"
        );
        assert_eq!([at("open", 1), at("open", 7)], [1, 7]);
        assert_eq!([at("other", 3), at("other", 0)], [3, 1], "unknown project");
    }

    #[test]
    fn no_table_answers_the_grant() {
        let w = Widths::default();
        assert_eq!(w.tier_width(&file("app"), 4), 4);
        w.set(&table());
        w.set(&Value::Null);
        assert!(w.table().is_none(), "a start without a table resets");
        assert_eq!(w.tier_width(&file("app"), 4), 4);
    }

    #[test]
    fn instances_share_only_by_clone() {
        let main = Widths::default();
        main.set(&table());
        let shared = main.clone();
        let pass = main.seeded();
        assert_eq!(pass.tier_width(&file("app"), 4), 2, "seeded from main");
        pass.set(&Value::Null);
        assert_eq!(
            main.tier_width(&file("app"), 4),
            2,
            "a pass reset stays its own"
        );
        main.set(&Value::Null);
        assert!(shared.table().is_none());
        pass.set(&table());
        assert!(main.table().is_none(), "nor does a pass start");
    }

    #[test]
    fn limits_read_positive_integers_only() {
        let t = object! {"projects"=>array![
            object!{"project"=>"x","ceiling"=>0,"floor"=>-1},
            object!{"project"=>"y","ceiling"=>"2","floor"=>1.5},
        ]};
        let none = Limits {
            ceiling: None,
            floor: None,
        };
        assert_eq!(limits(&t, "x"), Some(none));
        assert_eq!(limits(&t, "y"), Some(none));
        assert_eq!(limits(&t, "z"), None);
        assert_eq!(limits(&Value::Null, "x"), None);
    }
}

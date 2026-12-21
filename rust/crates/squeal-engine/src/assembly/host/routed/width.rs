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
    /// TS `WidthAnswers.of(project, grant)` from one view (r4): the table
    /// now, for every file and grant of one ask. The lock is released
    /// before this returns; a later `set` swaps the shared Arc only.
    pub(super) fn sizer(&self) -> impl Fn(&Value, usize) -> usize + Send + Sync + 'static {
        let view = self.table();
        move |file: &Value, grant| match (&view, file["project"].as_str()) {
            (Some(table), Some(project)) => of(table, project, grant),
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
    fn at(w: &Widths, project: &str, grant: usize) -> usize {
        w.sizer()(&file(project), grant)
    }

    #[test]
    fn answers_like_ts_width_answers_of() {
        let w = Widths::default();
        w.set(&table());
        let of = |p: &str, g| at(&w, p, g);
        assert_eq!([of("app", 1), of("app", 2), of("app", 4)], [2, 2, 2]);
        assert_eq!(
            [of("one", 1), of("one", 4)],
            [1, 1],
            "ceiling 1 beats floor"
        );
        assert_eq!([of("open", 1), of("open", 7)], [1, 7]);
        assert_eq!([of("other", 3), of("other", 0)], [3, 1], "unknown project");
    }

    #[test]
    fn no_table_answers_the_grant() {
        let w = Widths::default();
        assert_eq!(at(&w, "app", 4), 4);
        w.set(&table());
        w.set(&Value::Null);
        assert!(w.table().is_none(), "a start without a table resets");
        assert_eq!(at(&w, "app", 4), 4);
    }

    #[test]
    fn instances_share_only_by_clone() {
        let main = Widths::default();
        main.set(&table());
        let shared = main.clone();
        let pass = main.seeded();
        assert_eq!(at(&pass, "app", 4), 2, "seeded from main");
        pass.set(&Value::Null);
        assert_eq!(at(&main, "app", 4), 2, "a pass reset stays its own");
        main.set(&Value::Null);
        assert!(shared.table().is_none());
        pass.set(&table());
        assert!(main.table().is_none(), "nor does a pass start");
    }

    /// r4: a sizer keeps its view while a writer swaps the table; the
    /// writer never waits for it. A new sizer sees the update and a reset.
    #[test]
    fn a_sizer_keeps_one_view_and_a_new_one_sees_updates() {
        let w = Widths::default();
        w.set(&table());
        let old = w.sizer();
        let wider = object! {"projects"=>array![object!{"project"=>"app","ceiling"=>3,"floor"=>3}]};
        w.set(&wider);
        assert_eq!([old(&file("app"), 4), old(&file("app"), 1)], [2, 2]);
        assert_eq!([at(&w, "app", 4), at(&w, "app", 1)], [3, 3]);
        let before_reset = w.sizer();
        w.set(&Value::Null);
        assert_eq!(before_reset(&file("app"), 1), 3);
        assert_eq!([at(&w, "app", 4), at(&w, "app", 1)], [4, 1]);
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

use super::{Entry, FEW, Object, array_index};
use crate::{JsString, Value, parse, places::COMPARED, quote_js, to_string};

#[test]
fn orders_array_index_keys_first_then_insertion_order() {
    // Node 26.13: JSON.stringify(JSON.parse('{"b":1,"10":2,"2":3,"01":4,"4294967295":5,
    // "4294967294":6,"b":7}')).
    let mut object = Object::new();
    for (key, value) in [
        ("b", 1),
        ("10", 2),
        ("2", 3),
        ("01", 4),
        ("4294967295", 5),
        ("4294967294", 6),
    ] {
        object.insert(key, Value::Int(value));
    }
    object.insert("b", Value::Int(7));
    assert_eq!(
        to_string(&Value::Object(object)),
        r#"{"2":3,"10":2,"4294967294":6,"b":7,"01":4,"4294967295":5}"#
    );
}

#[test]
fn from_unique_orders_as_insert_does() {
    let entries = vec![
        ("z".into(), Value::Null),
        ("7".into(), Value::Null),
        ("a".into(), Value::Null),
        ("3".into(), Value::Null),
    ];
    let inserted: Object = entries.clone().into_iter().collect();
    assert_eq!(Object::from_unique(entries), inserted);
    let keys: Vec<&str> = inserted.iter().filter_map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["3", "7", "z", "a"]);
}

/// How an object was before 032-1355: one list, compared from its start.
#[derive(Clone, Default)]
struct Listed(Vec<Entry>);
impl Listed {
    fn insert(&mut self, key: JsString, value: Value) {
        if let Some(entry) = self.0.iter_mut().find(|(k, _)| *k == key) {
            entry.1 = value;
            return;
        }
        let at = match array_index(&key) {
            Some(index) => (self.0.iter())
                .position(|(k, _)| array_index(k).is_none_or(|other| other > index))
                .unwrap_or(self.0.len()),
            None => self.0.len(),
        };
        self.0.insert(at, (key, value));
    }
    fn get(&self, key: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
}

struct Random(u64);
impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % end as u64) as usize
    }
    /// Names of files mostly, and all that JavaScript or a hash could take for another.
    fn name(&mut self) -> JsString {
        const ODD: [&str; 16] = [
            "",
            " ",
            "__proto__",
            "constructor",
            "00",
            "01",
            "-1",
            "1.5",
            "4294967294",
            "4294967295",
            "18446744073709551616",
            "é",
            "e\u{301}",
            "日本",
            "😀",
            "\u{0}",
        ];
        match self.below(8) {
            0 => ODD[self.below(ODD.len())].into(),
            1 | 2 => self.below(300).to_string().into(),
            3 => JsString::from_utf16(vec![0xd800 + self.below(20) as u16]),
            4 => JsString::from_utf16(vec![0xd83d, 0xde00 + self.below(4) as u16]),
            _ => format!("packages/core/src/part-{:04}.ts", self.below(200)).into(),
        }
    }
}

/// `object` as anybody can see it is the list.
fn same(object: &Object, list: &Listed, absent: &JsString) {
    let seen: Vec<_> = object.iter().collect();
    let all: Vec<_> = list.0.iter().map(|(k, v)| (k, v)).collect();
    assert_eq!(seen, all);
    assert_eq!(
        (object.len(), object.is_empty()),
        (all.len(), all.is_empty())
    );
    let names = list.0.iter().map(|(k, _)| k).chain([absent]);
    for name in names.filter_map(JsString::as_str) {
        assert_eq!(object.get(name), list.get(name), "{name:?}");
    }
}

#[test]
fn random_objects_are_what_a_plain_list_was() {
    for seed in 1..=300 {
        let mut random = Random(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(seed));
        let (mut object, mut list) = (Object::new(), Listed::default());
        let mut text = Vec::new();
        for step in 0..random.below(12) * FEW {
            let (name, value) = (random.name(), Value::Int(step as i64));
            text.push(format!("{}:{step}", quote_js(&name)));
            object.insert(name.clone(), value.clone());
            list.insert(name, value);
            match random.below(40) {
                0 => object = object.clone(),
                1 => same(&object, &list, &random.name()),
                _ => {}
            }
        }
        same(&object, &list, &random.name());
        // The bytes, and a text with the same names more than once.
        let written = to_string(&Value::Object(object.clone()));
        let pairs = list
            .0
            .iter()
            .map(|(k, v)| format!("{}:{}", quote_js(k), to_string(v)));
        assert_eq!(
            written,
            format!("{{{}}}", pairs.collect::<Vec<_>>().join(","))
        );
        let Value::Object(read) = parse(&format!("{{{}}}", text.join(","))).unwrap() else {
            panic!("no object");
        };
        same(&read, &list, &random.name());
        assert_eq!(read, object);
        object.insert("one more", Value::Null);
        assert_ne!(read, object);
    }
}

/// 032-1355: each pass over a project asked for each of its files, so a project of twice the
/// files took four times as long.
#[test]
fn a_name_costs_as_much_in_a_large_object_as_in_a_small_one() {
    for files in [500, 1_000, 8_000] {
        let name = |i: usize| format!("packages/core/src/features/part-{i:05}.ts");
        let numbers = |i: usize| i.to_string();
        for name in [&name as &dyn Fn(usize) -> String, &numbers] {
            COMPARED.set(0);
            let made: Object = (0..files).map(|i| (name(i), i as i64)).collect();
            let entries = made.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            let read = Object::from_unique(entries);
            for i in 0..files {
                assert_eq!(read.get(&name(i)), Some(&Value::Int(i as i64)));
                assert_eq!(read.get(&name(files + i)), None);
            }
            // One insert, one name that is there and one that is not.
            let each = COMPARED.get() as f64 / files as f64;
            assert!((1.0..5.0).contains(&each), "{files} files: {each}");
        }
    }
}

#[test]
fn no_value_is_larger_for_the_table() {
    assert_eq!(size_of::<Object>(), size_of::<Vec<Entry>>());
    assert_eq!(
        size_of::<Value>(),
        size_of::<Vec<Entry>>() + size_of::<usize>()
    );
}

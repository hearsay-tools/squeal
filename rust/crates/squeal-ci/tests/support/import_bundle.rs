use squeal_json::{Value, array, object};

pub fn bundle(files: usize, closure: usize) -> Value {
    let paths = (0..closure)
        .map(|i| format!("src/module{i}.ts"))
        .collect::<Vec<_>>();
    let files = (0..files)
        .map(|i| {
            object! {
                "project"=>"unit", "path"=>format!("test/{i}.test.ts"), "key"=>format!("key{i}"),
                "closure"=>object!{"paths"=>paths.clone(), "complete"=>true,
                    "method"=>"static imports plus declared inputs"}, "observed"=>object!{}
            }
        })
        .collect::<Vec<_>>();
    let results = (0..files.len())
        .flat_map(|i| {
            (0..18).map(move |j| object! {
            "project"=>"unit", "testPath"=>format!("test/{i}.test.ts"), "key"=>format!("key{i}"),
            "kind"=>if j == 17 {"file"} else {"test"},
            "fullName"=>if j == 17 {Value::Null} else {format!("case{j}").into()},
            "location"=>Value::Null, "durationMs"=>1, "outcome"=>"pass"
        })
        })
        .collect::<Vec<_>>();
    object! {
        "format"=>"squeal-results/1",
        "header"=>object!{"squealVersion"=>"fixture", "keyFormat"=>21, "commit"=>Value::Null,
            "dirty"=>false, "createdAt"=>1, "wholeSets"=>true, "source"=>object!{"kind"=>"local"}},
        "environments"=>array![], "testFiles"=>files, "observedStartup"=>array![], "results"=>results
    }
}

pub fn set(value: &mut Value, path: &[&str], replacement: Value) {
    let (key, rest) = path.split_first().unwrap();
    let Value::Object(object) = value else {
        panic!("expected object at {key}");
    };
    if rest.is_empty() {
        object.insert(*key, replacement);
    } else {
        let mut child = object.get(key).unwrap().clone();
        set(&mut child, rest, replacement);
        object.insert(*key, child);
    }
}

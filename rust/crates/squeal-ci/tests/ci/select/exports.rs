use super::*;
use squeal_ci::{codec::read_bundle, export};

#[test]
fn discovers_nearest_remote_export_without_writing_a_ref_or_fetch_head() {
    let r = Repo::new(&[
        ("a.test.ts", ""),
        ("b.test.ts", ""),
        ("squeal.config.json", r#"{"shared":{"ref":"refs/results"}}"#),
    ]);
    let remote = Repo::new(&[]);
    remote.git(&["init", "-q", "--bare", "../bare.git"]);
    let bare = remote.root.parent().unwrap().join("bare.git");
    let b = bundle(
        &r.base,
        vec![file("a.test.ts", &[]), file("b.test.ts", &[])],
    );
    remote.write("squeal-results.json.gz", &b);
    let result = remote.commit(&[]);
    remote.git(&[
        "push",
        bare.to_str().unwrap(),
        &format!("{result}:refs/results/{}", r.base),
    ]);
    r.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    let base = r.commit(&[("readme", "")]);
    r.commit(&[("a.test.ts", "updated")]);
    let refs = r.git(&["show-ref"]);
    let (code, out, err) = run(&r.root, &["--base", &base]);
    assert_eq!(code, 0, "{err}");
    let plan = parse(&out).unwrap();
    assert_eq!(plan["exports"][0]["distance"], 1, "{out} {err}");
    assert_eq!(plan["projects"][0]["kept"], array!["b.test.ts"]);
    assert_eq!(refs, r.git(&["show-ref"]));
    assert!(!r.root.join(".git/FETCH_HEAD").exists());
}

#[test]
fn local_ref_must_name_a_noncarry_export_on_the_base_line() {
    let r = Repo::new(&[("a.test.ts", "")]);
    let publisher = Repo::new(&[]);
    let mut b = bundle(&r.base, vec![file("a.test.ts", &[])]);
    let side = r.commit(&[("x", "")]);
    let publish = |id: &str, b: &Value| {
        publisher.write("squeal-results.json.gz", b);
        let result = publisher.commit(&[]);
        publisher.git(&[
            "push",
            r.root.to_str().unwrap(),
            &format!("+{result}:refs/squeal/{id}"),
        ]);
    };
    let read = |id: &str| parse(&run(&r.root, &["--base", &r.base, "--export", id]).1).unwrap();
    publish(&r.base, &b);
    assert_eq!(read(&r.base)["full"], Value::Bool(false));
    let local = parse(&run(&r.root, &["--base", &r.base]).1).unwrap();
    assert_eq!(
        local["exports"][0]["source"],
        Value::from(format!("refs/squeal/{}", r.base))
    );
    publish(&side, &b);
    assert!(
        read(&side)["exports"][0]["ignored"]
            .as_str()
            .unwrap()
            .contains("not of the commit")
    );
    set(&mut b, "header", header(&side));
    publish(&side, &b);
    assert_eq!(
        read(&side)["exports"][0]["ignored"],
        "its commit is not on the base's first-parent line"
    );
    let mut h = header(&r.base);
    set(&mut h, "carry", true);
    set(&mut b, "header", h);
    publish(&r.base, &b);
    assert_eq!(
        read(&r.base)["exports"][0]["ignored"],
        "a carry export under a results ref"
    );
}

#[test]
fn carry_and_base_prove_a_union_only_with_known_blobs_and_listings() {
    let r = Repo::new(&[
        ("a.test.ts", ""),
        ("b.test.ts", ""),
        ("data/item", ""),
        ("c.test.ts", ""),
    ]);
    let b = bundle(
        &r.base,
        vec![
            file("a.test.ts", &[]),
            file("b.test.ts", &[]),
            file("c.test.ts", &["data/"]),
        ],
    );
    r.export(&b);
    r.commit(&[("a.test.ts", "new"), ("data/new", "")]);
    let mut carry = b.clone();
    let mut h = header(&"0".repeat(40));
    set(&mut h, "carry", true);
    set(&mut carry, "header", h);
    r.write("../carry.gz", &carry);
    let flags = ["--export=../carry.gz"];
    assert_eq!(
        r.plan(&flags)["exports"][1]["ignored"],
        "export-commit-unavailable"
    );
    let oid = |path: &str| r.git(&["rev-parse", &format!("HEAD:{path}")]);
    let state = object! {"blobs"=>object!{"runner.ts"=>Value::Null,"a.test.ts"=>oid("a.test.ts"),"c.test.ts"=>oid("c.test.ts")},"trees"=>object!{"data/"=>oid("data")},"triggers"=>object!{},"configHash"=>squeal_keys::digest::sha256_text("{}"),"policyInputs"=>array![]};
    set(&mut carry, "carryState", state);
    r.write("../carry.gz", &carry);
    let union = r.plan(&flags);
    assert_eq!(union["exports"][1]["viaCarryState"], Value::Bool(true));
    assert_eq!(union["projects"][0]["keptCount"], 3);
    r.commit(&[("data/new", "modified")]);
    assert_eq!(
        r.plan(&flags)["projects"][0]["selected"][0]["reason"],
        "listing"
    );
    r.export(&carry);
    assert_eq!(r.plan(&[])["projects"][0]["kept"], array!["a.test.ts"]);
    r.commit(&[("deep/uv.lock", "changed")]);
    assert_eq!(
        r.plan(&[])["reasons"],
        array!["global-trigger: deep/uv.lock"]
    );
    r.export(&bundle(&"0".repeat(40), vec![]));
    assert_eq!(r.plan(&[])["reasons"], array!["shallow-history"]);
}

/// 032-1270. A name in `.git` is in no commit, so a job in CI goes by the rest, as
/// before. The row says it on, also to those who would take the result over.
#[test]
fn a_look_into_git_keeps_no_file_from_being_kept_and_carried() {
    let r = Repo::new(&[("a.test.ts", ""), ("b.test.ts", "")]);
    let looked = file("a.test.ts", &[".git/HEAD", ".git/config"]);
    let mut asked = file("b.test.ts", &[".git"]);
    set(&mut asked, "gitKind", true);
    r.export(&bundle(&r.base, vec![looked, asked]));
    r.commit(&[("other", "1")]);
    let plan = r.plan(&[]);
    assert_eq!(plan["projects"][0]["keptCount"], 2, "{plan}");
    fs::write(r.root.join("../plan.json"), squeal_json::to_string(&plan)).unwrap();
    let argv = [
        "--select=../plan.json",
        "--carry=../export.gz",
        "--out=../out.gz",
    ];
    let (code, _, err) = export::run_cli(&argv.map(String::from), &r.root);
    assert_eq!(code, 0, "{err}");
    let carried = read_bundle(&fs::read(r.root.join("../out.gz")).unwrap()).unwrap();
    let rows = carried["testFiles"].as_array().unwrap();
    let of = |path: &str| rows.iter().find(|f| f["path"] == path).unwrap();
    assert_eq!(
        of("a.test.ts")["closure"]["paths"],
        array![".git/HEAD", ".git/config"]
    );
    assert_eq!(of("b.test.ts")["gitKind"], Value::Bool(true));
    // Its commit is not here, so the state it carries has to prove the files.
    let mut carried = carried;
    let mut h = header(&"0".repeat(40));
    set(&mut h, "carry", true);
    set(&mut carried, "header", h);
    r.write("../carry.gz", &carried);
    r.export(&bundle(&r.base, vec![]));
    r.commit(&[("other", "2")]);
    let plan = r.plan(&["--export=../carry.gz"]);
    assert_eq!(
        plan["exports"][1]["viaCarryState"],
        Value::Bool(true),
        "{plan}"
    );
    assert_eq!(plan["projects"][0]["keptCount"], 2, "{plan}");
}

use squeal_json::{Value, array, object};
use squeal_remote::{lane::*, settings::RemoteTier::*};
#[test]
fn a_beside_tier_is_an_edit_even_if_background() {
    for (name, tier) in [
        ("slow:vitest", Slow),
        ("group:smoke:pytest", Group),
        ("beside:vitest", Edit),
        ("jest", Background),
    ] {
        assert_eq!(
            remote_tier_of(&object! {"lane"=>name,"background"=>true}),
            tier
        )
    }
    assert_eq!(tiers_text(&[Edit, Slow, Group]), "edit, slow and group");
}
#[test]
fn split_reports_drop_git_failures_and_keep_remote_provenance_by_file() {
    let a = object! {"project"=>"p","path"=>"a"};
    let b = object! {"project"=>"p","path"=>"b"};
    let err = object! {"message"=>"oops","causes"=>array![object!{"message"=>"stderr\nFatal: not a git repository (or any of the parent directories): .git"}]};
    let report = object! {"remote"=>"box","executedCore"=>object!{"platform"=>"linux"},"completedFiles"=>array![a.clone(),b.clone()],"results"=>array![],"fileErrors"=>array![object!{"testFile"=>a.clone(),"errors"=>array![err]}],"remoteRuntimeUnmade"=>array![object!{"testFile"=>a.clone()}]};
    let failed = not_a_repository(&report);
    assert_eq!(failed, std::slice::from_ref(&a));
    let kept = without_files(&report, &failed);
    assert_eq!(kept["fileErrors"], array![]);
    assert_eq!(kept["remoteRuntimeUnmade"], array![]);
    let mixed = merge_reports(&[
        ("there", kept),
        (
            "here",
            object! {"completedFiles"=>array![a],"executedCore"=>object!{"platform"=>"darwin"}},
        ),
    ]);
    assert_eq!(
        mixed["fileRemotes"],
        array![object! {"testFile"=>b,"remote"=>"box"}]
    );
    assert_eq!(mixed["fileCores"].as_array().unwrap().len(), 2);
    assert_eq!(mixed["executedCore"], Value::Null);
}

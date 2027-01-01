#[test]
fn review706b_independent_fields() {
    let repo=Repo::new("review706b");
    let full=|| {
        let mut c=walk(&repo);
        let p=c.packages.as_mut().unwrap();
        p.imports.extend([package("a"),package("b"),package("b")]);
        p.builtins=vec!["url".into(),"http".into(),"http".into()];
        let i=Arc::get_mut(c.imports.as_mut().unwrap().last_mut().unwrap()).unwrap();
        i.static_paths.extend(["one".into(),"two".into()]);
        i.dynamic.push("more".into());
        c
    };
    fn last(c:&mut Closure)->&mut FileImports {
        Arc::get_mut(c.imports.as_mut().unwrap().last_mut().unwrap()).unwrap()
    }
    fn pk(c:&mut Closure)->&mut RunnerPackages {c.packages.as_mut().unwrap()}
    let check=|name:&str,f:fn(&mut Closure),want:bool| {
        let (a,mut b)=(full(),full()); f(&mut b);
        assert_eq!((same(&a,&b),same(&b,&a)),(want,want),"{name}");
        println!("WALK {name} {want}");
    };
    check("project",|c|c.test_file.project.push('1'),false);
    check("test",|c|c.test_file.path.push('1'),false);
    check("paths",|c|*c.paths.last_mut().unwrap()="xyz".into(),false);
    check("modules",|c|c.imports=None,false);
    check("path",|c|last(c).path="alt".into(),false);
    check("sha1",|c|last(c).sha1.push('0'),false);
    check("static",|c|last(c).static_paths.reverse(),false);
    check("dynamic",|c|last(c).dynamic.reverse(),false);
    check("packages",|c|c.packages=None,false);
    check("builtin_count",|c|pk(c).builtins[2]="url".into(),false);
    check("name",|c|pk(c).imports[3].name="a".into(),false);
    check("from",|c|pk(c).imports[3].from.push('1'),false);
    check("manifest",|c|{let v=&mut pk(c).imports[3].manifest;*v=!*v;},false);
    check("glob",|c|c.globs=Some(vec![]),false);
    check("own_walk",|c|c.own_walk=true,true);
    check("environment_runner",|c|pk(c).runner.push(package("jest")),true);
    check("rotation",|c|{pk(c).imports.rotate_left(2);pk(c).builtins.reverse();c.paths.rotate_right(1);c.imports.as_mut().unwrap().reverse()},true);
}

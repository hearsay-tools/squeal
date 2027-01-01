#[test]
fn review_replacement() {
    for code in [false, true] {
        let repo = Repo::live("import test from 'node:test';test('red',()=>{throw Error('fail')});",true);
        configure(&repo, &format!(r#""complexity":{{"enabled":{code}}},"lint":{{"enabled":false}}"#));
        let _guard = daemon::launch::ServerGuard::acquire(&repo.scratch).unwrap();
        let (pool, _) = single_slot(&repo);
        let s = settings(&repo.root);
        let pin = at_stop(&repo);
        let h = pool.start(s.clone()).unwrap();
        let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
        failed(&h);
        for n in [2, 65537, 215000] {
            write(&repo, move |tx,id| {
                let txt = format!("[{}\"x.test.mjs\"]", "\"src/deps/module.mjs\",".repeat(n));
                assert_eq!(tx.execute("UPDATE test_files SET closure_paths=? WHERE updated_by=?", (&txt,id))?,1);
                Ok(())
            });
            let command = "squeal".into();
            let req = request(&pin, &command);
            let mut guards = vec![];
            for plan in [Plan::News(News{edited:false,..news(Event::Tool)}),Plan::News(news(Event::Prompt)),Plan::Both(news(Event::Stop)),Plan::Facts,Plan::News(news(Event::Peek))] {
                guards.push(req.observe(&repo.scratch,Mode::Fresh(&owner),live(),plan,|step| {step.recheck()?; Ok(step.guard)}).unwrap());
            }
            write(&repo,move |tx,id| {
                for g in &guards {assert!(g.revalidate(tx)?);}
                tx.execute_batch("SAVEPOINT moved")?;
                assert_eq!(tx.execute("UPDATE test_files SET closure_paths='[\"x.test.mjs\",\"other.mjs\"]' WHERE updated_by=?",[id])?,1);
                for (i,g) in guards.iter().enumerate() {assert!(!g.revalidate(tx)?,"accepted changed failing list {code} {n} plan {i}");}
                tx.execute_batch("ROLLBACK TO moved; RELEASE moved")?;
                for g in &guards {assert!(g.revalidate(tx)?);}
                println!("5 plans refuse changed failing list and accept rollback code={code} n={n}");
                Ok(())
            });
        }
        h.retire(end()).unwrap();
    }
}

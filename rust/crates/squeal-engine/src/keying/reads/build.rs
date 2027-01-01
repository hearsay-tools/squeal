use super::*;
use crate::revision::hash_outside;
use squeal_keys::files::blob_hash;
pub(in crate::keying) fn build(
    ledger: &mut Ledger,
    listing: &Listing,
    plan: Plan<'_>,
    live: std::sync::Weak<()>,
    others: &mut [&mut crate::keying::Others],
    names: &Names,
    (memo, whole): (&mut Memo, bool),
) -> io::Result<Index> {
    // Local completion supplies an empty map. A real remote selection
    // always rebuilds its inputs and both machine-specific keys.
    let local = others.iter().all(|map| map.is_empty());
    let mut next = Memo::default();
    // A first part reads the last whole memo, but its new project inputs
    // must never be paired with the files it omits (032-1117).
    let (mut known, mut graphs) = (std::mem::take(&mut memo.graphs), Graphs::default());
    let sums = std::mem::take(&mut memo.sums);
    let mut index = Index::new(live, ledger.epoch(), plan.policy.rules);
    let named = |path| names.find(path).is_some();
    let wants = Wants {
        config: match named(GIT_CONFIG_PATH) {
            false => Settings::None,
            true => Settings::Own,
        },
        commit: named(GIT_COMMIT_PATH),
    };
    let (git, head) = index.observe_git(listing.root(), wants);
    let mut checked = BTreeSet::new();
    let mut unproved = names.marks();
    let (mut beyond, mut boundaries) = (HashSet::new(), BTreeMap::new());
    for (name, mut project_plan) in plan.projects {
        let mut inputs = Inputs {
            ledger,
            listing,
            names,
            facts: names.each(),
            git,
            head: head.clone(),
            sides: (project_plan.source.elsewhere.as_ref())
                .map(Sides::new)
                .transpose()?,
            sums: &sums,
            beyond: std::mem::take(&mut beyond),
        };
        let source = DiskInstall::new(listing.root())?;
        // 52 drops old members at scope boundaries. That is not proof of
        // absence for a path still named by a closure. Check once per id.
        let mut holds = source.absence_checks();
        for name in project_plan.inputs(names) {
            let p = names.text(name);
            if of_git(p) {
                continue;
            }
            let known = if names.is_top(name) {
                listing.top().names.is_some()
            } else if p.ends_with('/') {
                inputs.unlisted(p) || listing.hash(ledger, p).is_some()
            } else {
                let id = inputs.id(p)?;
                ledger.hash(id) != Content::Absent
                    || lockfile(p)
                    || !checked.insert(id)
                    // The plan refused its readers already.
                    || listing.closed(ledger, [p].into_iter()).is_some()
                    || !holds(p)?
            };
            if !known {
                unproved.insert(name);
                if let Some(boundary) = source.boundary(p)? {
                    boundaries.insert(name, boundary);
                    if !p.ends_with('/') {
                        inputs.beyond.insert(inputs.id(p)?);
                    }
                }
            }
        }
        drop(holds);
        project_plan.withhold(ledger, names, &unproved, &boundaries)?;
        let Project {
            source: host,
            producer,
            mut runner,
            outside,
            files,
            locks,
            imports,
            ..
        } = project_plan;
        let (installed, note, patches, mut keys) =
            if let Some(hash) = &producer.identity.native_install {
                (hash.clone(), None, "none".into(), None)
            } else {
                let deps = installed_dependencies(&source, host.root.as_deref().unwrap_or(""))?;
                (
                    deps.fingerprint.clone(),
                    deps.note.clone(),
                    deps.patches.clone(),
                    Some(deps.dependency_keys(host.packages.as_ref())),
                )
            };
        // Before any project source reads: only the install has used this disk.
        let replay = InstallReplay::capture(host, &files, index.rows().len(), &source);
        let core = producer.identity.core(
            keys.as_ref().map_or(&installed, |k| &k.environment),
            producer.variables(&plan.policy.allowlist)?,
        );
        // Of an env file only the hash is known here, and one that is not there
        // adds nothing: a project without any has the keys of before (032-1096).
        let (mut optional, mut unsent) = (vec![], HashSet::new());
        for name in host.optional_files.iter().filter(|name| nameable(name)) {
            let id = inputs.id(name)?;
            optional.push(id);
            if inputs.hash(name)?.is_some() {
                runner.files.push(name.clone());
                if host.elsewhere.is_some() && !listing.members().any(|member| member == id) {
                    unsent.insert(name.as_str());
                }
            }
        }
        // The other machine has no such file, so what passed there is no result
        // for a worktree that runs its tests with it, nor the other way round.
        let hash_of = |p: &str| {
            let hash = inputs.hash(p).ok()?;
            Some(match unsent.contains(p) {
                true => hash.map(|h| format!("unsent:{h}")),
                false => hash,
            })
        };
        // The key of a worktree that has the same environment in a folder.
        let linked = producer.identity.linked.as_ref().map(|(name, text)| {
            let hash = text
                .as_ref()
                .map(|text| blob_hash(text.as_bytes(), listing.format()));
            (name.as_str(), hash)
        });
        let outside: Vec<_> = (outside.into_iter())
            .map(|name| {
                let hash = hash_outside(listing.root(), &name, listing.format());
                (name, hash)
            })
            .collect();
        // The key has them as 0.1.812 has it: the name with the bytes.
        let hash_of = |p: &str| match outside.iter().find(|(name, _)| name == p) {
            Some((_, hash)) => Some(hash.clone()),
            None => hash_of(p),
        };
        let mut named = runner.clone();
        named
            .files
            .extend(outside.iter().map(|(name, _)| name.clone()));
        let mut own = named.clone();
        own.files
            .extend(linked.iter().map(|(name, _)| (*name).into()));
        let environment = environment_record(
            &core,
            &own,
            |p| match &linked {
                Some((name, hash)) if *name == p => Some(hash.clone()),
                _ => hash_of(p),
            },
            producer.ci(),
            KEY_FORMAT_VERSION,
        )
        .map_err(io::Error::other)?;
        let mut hashes = HashMap::new();
        let reported = host.imports.iter().flatten().map(|m| &**m);
        let modules = reported.zip(imports.iter().flatten().map(|row| row.path));
        inputs.imports(&source, modules, &mut hashes)?;
        let roots = host
            .roots
            .as_ref()
            .map(|names| {
                names
                    .iter()
                    .map(|s| inputs.id(s))
                    .collect::<io::Result<_>>()
            })
            .transpose()?;
        let walk_files = runner
            .files
            .iter()
            .map(|p| inputs.walk_path(p))
            .collect::<io::Result<Box<_>>>()?;
        let mut project = ProjectKey {
            // Record the actual observations even on a file memo hit. Equal
            // segments today need not result from the same package lookups.
            replay,
            walk_files: Some(walk_files),
            installed_inputs: source.installed_inputs(&locks),
            observed_loads: host.observed_loads,
            optional: optional.into(),
            patch_components: BTreeSet::new(),
            patch_subtrees: BTreeSet::new(),
            patch_inodes: BTreeSet::new(),
            patch_unbounded: false,
            environment,
            filters_from: host.filters_from.clone(),
            elsewhere: host.elsewhere.clone(),
            vitest_root: if runner.runner_name == "vitest" {
                squeal_json::parse(&runner.resolved_config)
                    .ok()
                    .and_then(|config| config["root"].as_str().map(str::to_owned))
            } else {
                None
            },
            installed,
            outside: outside.clone(),
            folders: Default::default(),
            note,
            patches,
            imports,
            roots,
        };
        let shared = runner
            .files
            .iter()
            .chain(&locks)
            .filter(|p| !of_git(p) && !p.ends_with('/'))
            .map(|p| inputs.id(p))
            .chain(project.optional.iter().map(|&id| Ok(id)))
            .collect::<io::Result<Vec<_>>>()?;
        index.shared.extend(&shared);
        let mut attempt = next.project(memo, &project, &shared, &inputs, whole)?;
        for mut file in files {
            let mut trees = std::mem::take(&mut file.trees);
            trees.retain(|&dir| listing.whole(dir));
            let id = inputs.id(&file.closure.test_file.path)?;
            let dependencies = keys
                .as_mut()
                .map(|k| k.of(file.closure.packages.as_ref()))
                .unwrap_or_default();
            let packages = file.closure.packages.as_ref();
            file.follow(|name| {
                let name = name.trim_start_matches('/');
                (keys.as_mut()).is_some_and(|k| k.follows(packages, &dependencies, name))
            });
            let unproven = file.partial.then(partial);
            let test = &file.closure.test_file;
            if !file.conflicts.is_empty() {
                index
                    .conflicts
                    .insert(test.clone(), std::mem::take(&mut file.conflicts));
            }
            let mut entry = inputs.cached_file(
                &source,
                file,
                (&project, &shared),
                dependencies,
                &mut hashes,
                local.then_some(&mut attempt),
            )?;
            graphs.keep(&mut known, test, &mut entry, whole);
            entry.linked = trees.clone();
            entry.linked.retain(|&dir| listing.linked(dir));
            entry.trees = trees;
            for other in others.iter_mut().filter_map(|m| m.get_mut(test)) {
                if super::super::Identity::container(
                    &other.actual.node_version,
                    &other.actual.platform,
                    &other.actual.arch,
                )
                .is_err()
                {
                    continue;
                }
                let env = environment_record(
                    &squeal_remote::remote_key::on_machine(&core, &other.actual),
                    &named,
                    hash_of,
                    producer.ci(),
                    KEY_FORMAT_VERSION,
                )
                .map_err(io::Error::other)?;
                let segments = entry
                    .closure_paths(ledger)?
                    .iter()
                    .map(|p| match &entry.top {
                        Some(top) if p == "./" => Ok(encode_segment(p, Some(top))),
                        _ if p == GIT_CONFIG_PATH => {
                            let settings = inputs.settings(Some(&test.path));
                            Ok(encode_segment(p, Some(&settings.segment)))
                        }
                        _ => Ok(encode_segment(p, inputs.segment(p)?.as_deref())),
                    })
                    .chain(unproven.clone().map(Ok))
                    .collect::<io::Result<Vec<_>>>()?;
                other.key = Some(key_from_segments(
                    &env.hash,
                    TestFile {
                        project: &test.project,
                        path: &test.path,
                    },
                    &segments,
                    &entry.dependencies,
                    &entry.runtime,
                ));
            }
            index.add((name.clone(), id), entry)?;
        }
        // Q2: lazy scans can suppress disk failures and still return a digest.
        // Nothing escapes this attempt before every source passes finish().
        drop(keys);
        beyond = inputs.beyond;
        project.folders = source.folders();
        let paths = source.finish_patches()?;
        let mut intern = |p: std::path::PathBuf| ledger.intern(p.as_os_str().as_encoded_bytes());
        project.patch_components = paths
            .components
            .into_iter()
            .map(&mut intern)
            .collect::<io::Result<_>>()?;
        project.patch_inodes = paths.inodes;
        project.patch_unbounded = paths.unbounded;
        project.patch_subtrees = paths
            .subtrees
            .into_iter()
            .map(intern)
            .collect::<io::Result<_>>()?;
        index.projects.insert(name, project);
    }
    index.beyond = beyond;
    sums.retain(|id| matches!(ledger.hash(id), Content::Present(_)));
    if whole {
        next.graphs = graphs;
        *memo = next;
    } else {
        memo.graphs = known;
    }
    memo.sums = sums;
    Ok(index)
}

#[test]
fn shared_runtime_packages_need_one_segment_replay_for_two_thousand_files() {
    let mut replay = InstallReplay {
        root: String::new(),
        environment: RunnerPackages::default(),
        runs: vec![],
        marker: None,
    };
    let mut packages = RunnerPackages {
        imports: vec![squeal_keys::packages::PackageImport {
            from: "tests".into(),
            name: "p".into(),
            manifest: false,
        }],
        ..Default::default()
    };
    // Nonzero start: an earlier project already owns the first eight slots.
    for slot in 8..2008 {
        replay.record(slot, &packages).unwrap();
    }
    assert_eq!(replay.runs.len(), 1);
    assert_eq!(replay.runs[0].0, 8..2008);
    packages.imports[0].from = "nested".into();
    replay.record(2008, &packages).unwrap();
    packages.imports[0].name = "q".into();
    replay.record(2009, &packages).unwrap();
    packages.builtins.push("child_process".into());
    replay.record(2010, &packages).unwrap();
    assert_eq!(replay.runs.len(), 4);
    packages.imports[0].manifest = true;
    assert!(replay.record(2011, &packages).is_none());
    packages.imports[0].manifest = false;
    packages.builtins.push("module".into());
    replay.record(2011, &packages).unwrap();
    assert_eq!(replay.runs.len(), 5);
}

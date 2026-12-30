use super::*;

#[test]
fn versions_are_kept_brought_back_and_never_lose_work() {
    let root = std::env::temp_dir().join(format!("thrust-versions-{}", std::process::id()));
    std::fs::create_dir_all(root.join("scenes")).unwrap();
    let scene = root.join("scenes/my scene.json");
    let git = Git::new(&root);
    assert!(!git.state().here);
    git.work(&Deed::Start).unwrap();
    git.run(&["config", "core.autocrlf", "false"]).unwrap();
    git.work(&Deed::Name("Tester".into(), "tester@example.com".into()))
        .unwrap();
    std::fs::write(&scene, "one\n").unwrap();
    let state = git.state();
    assert!(state.here && state.named && state.versions.is_empty());
    assert_eq!(
        state.changes,
        [Change {
            mark: 'A',
            path: "scenes/my scene.json".into()
        }]
    );
    git.work(&Deed::Keep("First".into())).unwrap();
    std::fs::write(&scene, "two\n").unwrap();
    assert_eq!(git.state().changes[0].mark, 'M');
    assert!(
        git.show(&Sight::File("scenes/my scene.json".into()))
            .contains(&"+two".to_owned())
    );
    let first = git.state().versions[0].hash.clone();
    git.work(&Deed::Restore(first)).unwrap();
    assert_eq!(std::fs::read_to_string(&scene).unwrap(), "one\n");
    let state = git.state();
    assert_eq!(state.versions.len(), 2);
    assert!(state.versions[0].text.starts_with("Before going back") && state.versions[1].text == "First");
    git.work(&Deed::Discard("scenes/my scene.json".into())).unwrap();
    assert_eq!(std::fs::read_to_string(&scene).unwrap(), "two\n");
    git.work(&Deed::Branch("try".into())).unwrap();
    let state = git.state();
    assert!(state.branch == "try" && state.branches.len() == 2 && state.changes.is_empty());
    assert!(git.work(&Deed::Branch("--bad".into())).is_err());
    assert!(git.work(&Deed::Home("ext::sh -c x".into())).is_err());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn renamed_and_clashing_files_are_read() {
    let text = "# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -3\0\
        1 .M N... 100644 100644 100644 a b scenes/a b.json\0\
        2 R. N... 100644 100644 100644 a b R100 new.lua\0old.lua\0\
        u UU N... 1 2 3 4 a b c thrust.json\0? x.png\0";
    let found: Vec<_> = changes_of(text)
        .into_iter()
        .map(|change| (change.mark, change.path))
        .collect();
    let want = [
        ('M', "scenes/a b.json"),
        ('R', "new.lua"),
        ('U', "thrust.json"),
        ('A', "x.png"),
    ];
    assert_eq!(found, want.map(|(mark, path)| (mark, path.to_owned())));
    let mut state = State::default();
    head_of(&mut state, text);
    assert_eq!(
        (state.branch.as_str(), state.ahead, state.behind, state.tracked),
        ("main", 2, 3, true)
    );
}

fn started(name: &str) -> (PathBuf, Git) {
    let root = std::env::temp_dir().join(format!("thrust-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let git = Git::new(&root);
    git.work(&Deed::Start).unwrap();
    git.run(&["config", "core.autocrlf", "false"]).unwrap();
    git.work(&Deed::Name("Tester".into(), "tester@example.com".into()))
        .unwrap();
    (root, git)
}

#[test]
fn a_project_inside_a_repository_discards_only_the_named_file() {
    let (root, _) = started("nested");
    let home = root.join("games/one");
    std::fs::create_dir_all(&home).unwrap();
    let git = Git::new(&home);
    let [odd, plain] = ["t[1].txt", "t1.txt"].map(|name| home.join(name));
    let fill = |text: &str| [&odd, &plain].map(|path| std::fs::write(path, text).unwrap());
    fill("one\n");
    git.work(&Deed::Keep("First".into())).unwrap();
    fill("two\n");
    let mut paths: Vec<_> = git.state().changes.into_iter().map(|own| own.path).collect();
    paths.sort();
    assert_eq!(paths, ["t1.txt", "t[1].txt"]);
    let lines = git.show(&Sight::File("t[1].txt".into()));
    assert!(lines.contains(&"+two".to_owned()));
    assert!(!lines.iter().any(|line| line.contains("t1.txt")));
    git.work(&Deed::Discard("t[1].txt".into())).unwrap();
    assert_eq!(std::fs::read_to_string(&odd).unwrap(), "one\n");
    assert_eq!(std::fs::read_to_string(&plain).unwrap(), "two\n");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_pull_leaves_an_unfinished_merge_alone_and_ends_its_own() {
    let (root, git) = started("merging");
    let far = root.with_extension("far");
    let file = root.join("a.txt");
    let keep = |text: &str| {
        std::fs::write(&file, text).unwrap();
        git.work(&Deed::Keep(text.into())).unwrap();
    };
    keep("one\n");
    let place = far.to_string_lossy().into_owned();
    git.run(&["init", "--quiet", "--bare", &place]).unwrap();
    git.work(&Deed::Home(place)).unwrap();
    git.work(&Deed::Push).unwrap();
    keep("theirs\n");
    git.work(&Deed::Push).unwrap();
    git.run(&["reset", "--quiet", "--hard", "HEAD~1"]).unwrap();
    keep("mine\n");
    assert!(git.work(&Deed::Pull).is_err());
    assert!(!git.is_merging());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "mine\n");
    assert!(git.run(&["merge", "@{upstream}"]).is_err());
    std::fs::write(&file, "solved\n").unwrap();
    assert_eq!(git.work(&Deed::Pull).unwrap_err().code, MERGING);
    assert!(git.is_merging());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "solved\n");
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(far).unwrap();
}

use super::*;
use flate2::{Compression, write::GzEncoder};

fn archive(extra: &str, link: bool) -> Vec<u8> {
    let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
    let manifest = format!(
        r#"{{"name":"@qa/orari","version":"1.0.0","pi":{{"extensions":["./test.js"]}},"scripts":{{"postinstall":"exit 13"}}{extra}}}"#
    );
    for (name, bytes) in [
        ("package/package.json", manifest.as_bytes()),
        (
            "package/test.js",
            b"export default function() {}".as_slice(),
        ),
    ] {
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append_data(&mut header, name, bytes).unwrap();
    }
    if link {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_size(0);
        tar.append_link(&mut header, "package/link", "../../outside")
            .unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap()
}

#[test]
fn npm_verifies_the_pinned_release_before_publishing_any_files() {
    let tmp = tempfile::tempdir().unwrap();
    let load = |bytes: Vec<u8>, name: &str, version: &str, corrupt: bool| {
        let integrity = format!("sha512-{}", STANDARD.encode(Sha512::digest(&bytes)));
        let metadata = json!({"name":name,"version":version,"dist":{"integrity":integrity,
            "tarball":"https://registry.npmjs.org/@qa/orari/-/orari-1.0.0.tgz"}});
        npm(tmp.path(), "@qa/orari", "1.0.0", |url, out| {
            match url {
                "https://registry.npmjs.org/@qa%2forari/1.0.0" => write(out, &metadata)?,
                "https://registry.npmjs.org/@qa/orari/-/orari-1.0.0.tgz" => {
                    fs::write(out, if corrupt { &bytes[1..] } else { &bytes })?
                }
                _ => panic!("Unexpected request {url}"),
            }
            Ok(())
        })
    };
    let bytes = archive("", false);
    assert!(load(bytes.clone(), "wrong", "1.0.0", false).is_err());
    assert!(load(bytes.clone(), "@qa/orari", "2.0.0", false).is_err());
    assert!(load(bytes.clone(), "@qa/orari", "1.0.0", true).is_err());
    assert!(load(archive("", true), "@qa/orari", "1.0.0", false).is_err());
    assert!(
        load(
            archive(r#","dependencies":{"missing":"1"}"#, false),
            "@qa/orari",
            "1.0.0",
            false
        )
        .is_err()
    );
    let path = load(bytes.clone(), "@qa/orari", "1.0.0", false).unwrap();
    assert!(path.join("test.js").is_file());
    assert_eq!(load(bytes, "@qa/orari", "1.0.0", false).unwrap(), path);
    assert!(!tmp.path().join("outside").exists());
}

#[test]
fn a_missing_built_extension_or_transitive_dependency_blocks_publication() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path();
    write(
        &path.join("package.json"),
        &json!({"name":"qa","version":"1","pi":{"extensions":["./dist/test.js"]}}),
    )
    .unwrap();
    assert!(validate(path).is_err());
    write(
        &path.join("package.json"),
        &json!({"name":"qa","version":"1","pi":{},"dependencies":{"a":"1"}}),
    )
    .unwrap();
    write(
        &path.join("node_modules/a/package.json"),
        &json!({"name":"a","version":"1.0.0","dependencies":{"b":"1"}}),
    )
    .unwrap();
    fs::write(path.join("node_modules/a/index.js"), "").unwrap();
    assert!(
        validate(path)
            .unwrap_err()
            .to_string()
            .contains("dependency b")
    );
    write(
        &path.join("node_modules/b/package.json"),
        &json!({"name":"b","version":"1.0.0","dependencies":{"a":"1"}}),
    )
    .unwrap();
    fs::write(path.join("node_modules/b/index.js"), "").unwrap();
    assert!(validate(path).is_ok());
    write(
        &path.join("node_modules/b/package.json"),
        &json!({"name":"b","version":"1.0.0","dependencies":{"a":"2.0.0"}}),
    )
    .unwrap();
    assert!(validate(path).unwrap_err().to_string().contains("2.0.0"));
}

#[test]
fn runtime_dependencies_need_the_requested_version_and_a_real_entry() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        &root.join("package.json"),
        &json!({"name":"qa","version":"1","pi":{},"dependencies":{"a":"2.0.0"}}),
    )
    .unwrap();
    let dep = root.join("node_modules/a");
    let manifest = dep.join("package.json");
    write(
        &manifest,
        &json!({"name":"a","version":"1.0.0","main":"index.js"}),
    )
    .unwrap();
    fs::write(dep.join("index.js"), "").unwrap();
    assert!(validate(root).unwrap_err().to_string().contains("2.0.0"));
    write(
        &manifest,
        &json!({"name":"a","version":"2.0.0","main":"dist/index.js"}),
    )
    .unwrap();
    assert!(
        validate(root)
            .unwrap_err()
            .to_string()
            .contains("dist/index.js")
    );
    fs::create_dir(dep.join("dist")).unwrap();
    fs::write(dep.join("dist/index.js"), "").unwrap();
    assert!(validate(root).is_ok());
    for exports in [
        json!("./missing.js"),
        json!({".":{"import":"./missing.js","require":"./dist/index.js"}}),
        json!("./../outside.js"),
    ] {
        write(
            &manifest,
            &json!({"name":"a","version":"2.0.0","exports":exports}),
        )
        .unwrap();
        assert!(validate(root).is_err());
    }
    write(&manifest, &json!({"name":"a","version":"2.0.0","exports":{".":{"import":"./dist/index.js","types":"./index.d.ts"}}})).unwrap();
    assert!(validate(root).is_ok());
}

#[test]
fn git_pins_the_checkout_retains_other_adaptations_and_rejects_links() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let url = "https://github.com/qa/orari";
    let repo = root
        .join("sources")
        .join(hash(&json!(url)))
        .join("repository");
    fs::create_dir_all(&repo).unwrap();
    let run = |args: &[&str]| git(args, Some(&repo)).unwrap();
    run(&["init", "-q"]);
    run(&["config", "user.name", "QA"]);
    run(&["config", "user.email", "qa@example.invalid"]);
    write(
        &repo.join("package.json"),
        &json!({"name":"qa","version":"1","pi":{}}),
    )
    .unwrap();
    run(&["add", "package.json"]);
    run(&["commit", "-qm", "package"]);
    let commit = run(&["rev-parse", "HEAD"]);
    let mut checkouts = Checkouts::default();
    checkouts.fetched.insert(repo.clone(), Ok(()));
    let mut resolve = |rev: &str| {
        let address = format!("git:github.com/qa/orari@{rev}");
        let plugin = json!({"id":"qa","source":address,"distributions":[
            {"harness":"codex","origin":"mukade","source_revision":rev},
            {"harness":"pi","origin":"mukade","source_revision":rev}]});
        inspect(
            &mut checkouts,
            root,
            &plugin,
            &address,
            specifier(&address)?.unwrap(),
            false,
        )
    };
    let plugin = resolve(&commit).unwrap();
    let build = &plugin["distributions"][0];
    assert_eq!(build["origin"], "native");
    assert_eq!(plugin["distributions"][1]["harness"], "codex");
    assert_eq!(
        binding(
            root,
            &plugin,
            build,
            "qa",
            build["source_digest"].as_str().unwrap()
        )
        .unwrap()
        .unwrap()["pin"],
        commit
    );
    let blob = run(&["rev-parse", "HEAD:package.json"]);
    run(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("120000,{blob},link"),
    ]);
    run(&["commit", "-qm", "link"]);
    assert!(
        resolve(&run(&["rev-parse", "HEAD"]))
            .unwrap_err()
            .to_string()
            .contains("links or submodules")
    );
}

#[test]
fn direct_pi_identities_ignore_versions_and_refs_but_not_owners() {
    assert!(matches_entry("npm:@qa/orari@1.2.3", "npm:@qa/orari@latest"));
    assert!(matches_entry("npm:orari@1.2.3", "npm:orari"));
    assert!(!matches_entry("npm:@qa/orari@1.2.3", "npm:@other/orari"));
    let pin = "git:github.com/qa/orari@1111111111111111111111111111111111111111";
    for entry in [
        "git:github.com/qa/orari.git@main",
        "ssh://git@github.com/qa/orari.git",
        "git:git@github.com:qa/orari.git@main",
        "git:ssh://git@github.com/qa/orari@release/one",
        "https://github.com/qa/orari.git",
    ] {
        assert!(matches_entry(pin, entry), "{entry}");
    }
    assert!(!matches_entry(pin, "ssh://git@github.com/other/orari.git"));
    assert!(!matches_entry(pin, "git:git@elsewhere.com:qa/orari.git"));
}

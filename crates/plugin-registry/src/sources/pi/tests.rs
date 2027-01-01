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
fn direct_pi_identities_ignore_versions_and_refs_but_not_owners() {
    assert!(matches_entry("npm:@qa/orari@1.2.3", "npm:@qa/orari@latest"));
    assert!(matches_entry("npm:orari@1.2.3", "npm:orari"));
    assert!(!matches_entry("npm:@qa/orari@1.2.3", "npm:@other/orari"));
    assert!(matches_entry(
        "git:github.com/qa/orari@1111111111111111111111111111111111111111",
        "git:github.com/qa/orari.git@main"
    ));
}

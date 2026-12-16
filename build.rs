fn main() {
    println!("cargo:rerun-if-changed=assets/windows/mukade.ico");
    println!("cargo:rerun-if-changed=assets/windows/mukade.rc");
    // `--identity` names the commit a build on GitHub Actions was made from.
    println!("cargo:rerun-if-env-changed=MUKADE_SOURCE_COMMIT");
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
    if std::env::var_os("MUKADE_SOURCE_COMMIT").is_none()
        && let Ok(commit) = std::env::var("GITHUB_SHA")
    {
        println!("cargo:rustc-env=MUKADE_SOURCE_COMMIT={commit}");
    }

    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_resource::compile("assets/windows/mukade.rc", embed_resource::NONE)
            .manifest_required()
            .unwrap();
    }
}

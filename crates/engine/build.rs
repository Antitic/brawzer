//! Avec la feature `ladybird`, lie le pont C++ compilé par scripts/build-ladybird.sh.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "ladybird")]
    link_ladybird();
}

#[cfg(feature = "ladybird")]
fn link_ladybird() {
    use std::path::PathBuf;

    println!("cargo:rerun-if-env-changed=LADYBIRD_PREFIX");
    println!("cargo:rerun-if-env-changed=BRAWZER_CHECK_ONLY");
    // Pour `cargo check`/`clippy` sans Ladybird : vérifie le code Rust sans lier le pont.
    if std::env::var_os("BRAWZER_CHECK_ONLY").is_some() {
        return;
    }
    let prefix = std::env::var("LADYBIRD_PREFIX")
        .map(PathBuf::from)
        .unwrap_or_else(|_| panic!("La feature `ladybird` demande LADYBIRD_PREFIX : le dossier où scripts/build-ladybird.sh a installé Ladybird."));
    let lib = prefix.join("lib");
    assert!(
        lib.join("libbrawzer_bridge.so").exists(),
        "{} ne contient pas libbrawzer_bridge.so : lance d'abord scripts/build-ladybird.sh.",
        lib.display()
    );
    println!("cargo:rerun-if-changed={}", lib.join("libbrawzer_bridge.so").display());
    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-lib=dylib=brawzer_bridge");
    // Le binaire installé dans <préfixe>/bin trouve ses bibliothèques dans <préfixe>/lib.
    println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN/../lib");
}

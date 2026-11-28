//! Avec la feature `ladybird`, le binaire cherche ses bibliothèques dans `<préfixe>/lib`, à côté de
//! `<préfixe>/bin` (là où `scripts/package.sh` l'installe).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=BRAWZER_CHECK_ONLY");
    if std::env::var_os("CARGO_FEATURE_LADYBIRD").is_some() && std::env::var_os("BRAWZER_CHECK_ONLY").is_none() {
        println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN/../lib");
    }
}

//! Avec la feature `ladybird`, compile le pont C++ contre une installation de Ladybird.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "ladybird")]
    ladybird::build();
}

#[cfg(feature = "ladybird")]
mod ladybird {
    use std::path::PathBuf;

    pub fn build() {
        println!("cargo:rerun-if-env-changed=LADYBIRD_PREFIX");
        println!("cargo:rerun-if-env-changed=BRAWZER_CHECK_ONLY");
        // Pour `cargo check`/`clippy` sans Ladybird : vérifie le code Rust sans compiler le pont.
        if std::env::var_os("BRAWZER_CHECK_ONLY").is_some() {
            return;
        }
        println!("cargo:rerun-if-changed=bridge/brawzer_bridge.cpp");
        println!("cargo:rerun-if-changed=bridge/brawzer_bridge.h");
        println!("cargo:rerun-if-changed=bridge/CMakeLists.txt");

        let prefix = std::env::var("LADYBIRD_PREFIX").map(PathBuf::from).unwrap_or_else(|_| {
            panic!(
                "La feature `ladybird` demande LADYBIRD_PREFIX : le dossier où Ladybird est installé \
                 (voir scripts/build-ladybird.sh)."
            )
        });
        assert!(
            prefix.join("share/Lagom/LagomConfig.cmake").exists(),
            "{} ne contient pas share/Lagom/LagomConfig.cmake : Ladybird doit être installé avec ses en-têtes.",
            prefix.display()
        );

        let mut config = cmake::Config::new("bridge");
        config.define("CMAKE_PREFIX_PATH", &prefix).generator("Ninja");
        // Le même compilateur que Ladybird (C++23 récent).
        for (var, cmake_var) in [("CC", "CMAKE_C_COMPILER"), ("CXX", "CMAKE_CXX_COMPILER")] {
            if let Ok(value) = std::env::var(var) {
                config.define(cmake_var, value);
            }
        }
        let out = config.build();

        println!("cargo:rustc-link-search=native={}", out.join("lib").display());
        println!("cargo:rustc-link-search=native={}", prefix.join("lib").display());
        println!("cargo:rustc-link-lib=dylib=brawzer_bridge");
        // Le binaire cherche ses bibliothèques dans <préfixe>/lib, à côté de <préfixe>/bin.
        println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN/../lib");
        println!("cargo:rustc-env=BRAWZER_BRIDGE_DIR={}", out.join("lib").display());
    }
}

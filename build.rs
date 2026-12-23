use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/app_icon.res");
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let res_path = std::path::Path::new(&manifest_dir)
        .join("assets")
        .join("app_icon.res");
    if res_path.is_file() {
        println!(
            "cargo:rustc-link-arg-bin=immersive-deck={}",
            res_path.display()
        );
    }

    println!("cargo:rerun-if-env-changed=IMDECK_EMBED_BRIDGE_EXE");
    println!("cargo:rustc-check-cfg=cfg(imdeck_embedded_bridge)");

    if let Ok(raw) = std::env::var("IMDECK_EMBED_BRIDGE_EXE") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_file() {
                let abs = std::fs::canonicalize(&p).unwrap_or(p);
                println!("cargo:rerun-if-changed={}", abs.display());
                println!("cargo:rustc-cfg=imdeck_embedded_bridge");
                println!("cargo:rustc-env=IMDECK_EMBED_BRIDGE_PATH={}", abs.display());
            } else {
                panic!(
                    "IMDECK_EMBED_BRIDGE_EXE points to missing file: {}",
                    p.display()
                );
            }
        }
    }
}

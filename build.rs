fn main() {
    println!("cargo:rerun-if-changed=assets/app_icon.res");
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let res_path = std::path::Path::new(&manifest_dir).join("assets").join("app_icon.res");
    if res_path.is_file() {
        println!("cargo:rustc-link-arg-bin=immersive-deck={}", res_path.display());
    }
}

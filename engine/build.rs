fn main() {
    // the exe's icon, compiled ahead of time (see tools/make_icon.py) so the build needs no extra crate
    println!("cargo:rustc-link-arg-bins={}/icon.res", std::env::var("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rerun-if-changed=icon.res");
}

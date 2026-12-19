fn main() {
    println!("cargo:rerun-if-changed=XINPUT1_3.def");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let def = format!("{manifest}\\XINPUT1_3.def");
        println!("cargo:rustc-link-arg-cdylib=/DEF:{def}");
    }
}

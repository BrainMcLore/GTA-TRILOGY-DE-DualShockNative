use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const PAYLOAD_FILES: [&str; 3] = [
    "XINPUT1_3.dll",
    "DS4Native.ini",
    "DS4NativePlayStation_p.pak",
];

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let repo_root = manifest_dir.parent().unwrap_or(&manifest_dir).to_path_buf();
    let payload_dir = env::var_os("DUALSHOCK_PAYLOAD_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("dist"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap()).join("payload");
    fs::create_dir_all(&out_dir).unwrap();

    let require_payload = env::var("DUALSHOCK_REQUIRE_PAYLOAD").as_deref() == Ok("1");
    let mut missing = Vec::new();
    for name in PAYLOAD_FILES {
        let src = payload_dir.join(name);
        println!("cargo:rerun-if-changed={}", src.display());
        let dst = out_dir.join(name);
        if src.is_file() {
            fs::copy(&src, &dst).unwrap_or_else(|err| {
                panic!("failed to copy payload {}: {err}", src.display());
            });
        } else {
            missing.push(name);
            fs::write(&dst, []).unwrap();
        }
    }
    println!("cargo:rerun-if-changed=build.rs");

    if !missing.is_empty() {
        let message = format!(
            "installer payload not found in {} ({}); the setup exe will be built WITHOUT embedded files. \
             Build the DLL / pak into dist/ or set DUALSHOCK_PAYLOAD_DIR.",
            payload_dir.display(),
            missing.join(", ")
        );
        if require_payload {
            panic!("{message}");
        }
        println!("cargo:warning={message}");
    }
    let _ = Path::new(".");
}

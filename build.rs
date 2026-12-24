extern crate winres;

use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::path::Path;

/// Reads a `const NAME: &str = "..."` literal straight out of src/canary.rs, so
/// the source stays the single source of truth for the build script, the binary
/// and tools/canary_check.py alike (same pattern as LICENSE_BASE_SECRET).
fn const_from_canary_rs(src: &str, name: &str) -> String {
    let needle = format!("pub const {}: &str = \"", name);
    let start = src
        .find(&needle)
        .unwrap_or_else(|| panic!("{} not found in src/canary.rs", name))
        + needle.len();
    let rest = &src[start..];
    let end = rest
        .find('"')
        .unwrap_or_else(|| panic!("unterminated {} literal in src/canary.rs", name));
    rest[..end].to_string()
}

/// Must stay identical to canary::token_for() and to tools/canary_check.py.
fn token_for(seed: &str, sep: &str, version: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(seed.as_bytes());
    hasher.update(sep.as_bytes());
    hasher.update(version.as_bytes());
    let hex = hex::encode(hasher.finalize()).to_uppercase();
    format!("AGU-{}-{}-{}", &hex[0..5], &hex[5..10], &hex[10..15])
}

fn main() {
    if env::var("TARGET").as_deref() == Ok("x86_64-apple-darwin") {
        // Leave room for LC_CODE_SIGNATURE when the Universal 2 bundle is signed.
        println!("cargo:rustc-link-arg-bin=ag_unlocker=-Wl,-headerpad,0x1000");
    }
    println!("cargo:rerun-if-changed=src/canary.rs");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=AG_FULL_VERSION");

    if let Ok(full_ver) = env::var("AG_FULL_VERSION") {
        let trimmed = full_ver.trim();
        if !trimmed.is_empty() {
            println!("cargo:rustc-env=AG_FULL_VERSION={}", trimmed);
        }
    }

    let version = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let canary_src = fs::read_to_string("src/canary.rs").expect("src/canary.rs is missing");
    let seed = const_from_canary_rs(&canary_src, "CANARY_SEED");
    let sep = const_from_canary_rs(&canary_src, "CANARY_SEP");
    let static_canary = const_from_canary_rs(&canary_src, "STATIC_CANARY");
    let release_token = token_for(&seed, &sep, &version);

    // Emitted for canary.rs to include!(), so the token itself is a literal in
    // .rdata rather than something computed at runtime - a plain `strings` dump
    // of an unpacked binary shows it.
    let out = Path::new(&env::var("OUT_DIR").expect("OUT_DIR unset")).join("canary_gen.rs");
    fs::write(
        &out,
        format!(
            "/// Canary for this exact release, derived from CANARY_SEED + version.\n\
             pub const RELEASE_TOKEN: &str = \"{}\";\n",
            release_token
        ),
    )
    .expect("failed to write canary_gen.rs");

    // Visible to anyone running the build, and to build_rust.py's release log.
    println!(
        "cargo:warning=release canary {} (v{})",
        release_token, version
    );

    // Private relay and built-in exit modules are intentionally disabled in
    // this public clean-build. Keep the cfg declarations so source-level
    // fallback implementations compile without unexpected-cfg warnings.
    println!("cargo::rustc-check-cfg=cfg(relay)");
    println!("cargo::rustc-check-cfg=cfg(exits)");

    // Group Proxy is disabled in clean-build. Keep only empty generated
    // constants so the legacy parser module remains source-compatible; never
    // read a local .group file or embed a group credential in this binary.
    let group_out = Path::new(&env::var("OUT_DIR").expect("OUT_DIR unset"))
        .join("group_gen.rs");
    fs::write(
        &group_out,
        "pub const GROUP_KEY: [u8; 32] = [0; 32];\n\
         pub const GROUP_NONCE: [u8; 12] = [0; 12];\n\
         pub const GROUP_CT: &[u8] = &[];\n",
    )
    .expect("failed to write empty group_gen.rs");

    println!("cargo:warning=private routes: relay=false exits=false group=false");

    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        let mut res = winres::WindowsResource::new();
        res.set_icon("icon.ico");
        res.set("FileDescription", "AI Unlocker");
        res.set("ProductName", "AI Unlocker");
        res.set("LegalCopyright", "Brent t.me/nova_txt");
        // Copyright management information in the version resource: survives
        // UPX (the resource directory stays readable on the packed file) and is
        // visible in the file's Properties dialog without any tooling.
        res.set(
            "LegalTrademarks",
            "AI Unlocker (c) 2026 Brent - github.com/confeden/Antigravity",
        );
        res.set(
            "Comments",
            &format!(
                "AI Unlocker (c) 2026 Brent, t.me/nova_txt. \
                 Origin: github.com/confeden/Antigravity. \
                 Modified clean-build; upstream source: github.com/confeden/Antigravity. \
                 mark {} build {}",
                static_canary, release_token
            ),
        );
        let full_version = env::var("AG_FULL_VERSION").unwrap_or_else(|_| version.clone());
        res.set("FileVersion", &full_version);
        res.set("ProductVersion", &full_version);
        res.set_manifest(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
</assembly>"#,
        );
        res.compile().unwrap();
    }
}

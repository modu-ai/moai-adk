//! The repository text pins of SPEC-20261209-windows-stack-crlf: REQ-1 pins the build
//! script's Windows stack linker argument, REQ-2 pins the checkout rules that keep the
//! tree LF and the bundle-pack snapshot byte-exact. Both tests read the repository's own
//! files; the runtime behaviour behind the pins is covered by AC-1 (cross-target clippy)
//! and AC-3 (the Windows run).

use std::{fs, path::PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// REQ-1 (SPEC-20261209-windows-stack-crlf): `build.rs` emits
/// `cargo:rustc-link-arg-bins=/STACK:8388608`, gated on the target environment through
/// `CARGO_CFG_TARGET_ENV` and naming `msvc`, so every bin target reserves an 8 MiB
/// main-thread stack on Windows. Known limit of this pin: matching the three texts cannot
/// prove the argument is emitted only for msvc at runtime — AC-1's cross-target clippy and
/// AC-3's Windows run cover that.
#[test]
fn build_script_pins_windows_stack_link_arg() {
    let build = fs::read_to_string(repo_root().join("build.rs")).expect("build.rs is shipped");
    assert!(
        build.contains("cargo:rustc-link-arg-bins=/STACK:8388608"),
        "build.rs must contain the exact directive `cargo:rustc-link-arg-bins=/STACK:8388608`: the Windows main thread starts at 1 MiB and a child moai dies of stack overflow without the 8 MiB reservation"
    );
    assert!(
        build.contains("CARGO_CFG_TARGET_ENV"),
        "build.rs must gate the stack linker argument on `CARGO_CFG_TARGET_ENV`: an unconditional directive would also fire on non-Windows targets, where `/STACK:` is not a linker argument"
    );
    assert!(
        build.contains("msvc"),
        "build.rs must name `msvc` as the gated target environment: the GNU environment takes a different linker argument form and every other target must stay untouched"
    );
}

/// REQ-2 (SPEC-20261209-windows-stack-crlf): `.gitattributes` adds `* text=auto eol=lf` so
/// text files check out LF on every host, and then `templates/bundle-packs/** -text` so the
/// Go snapshot stays byte-exact. The order is load-bearing: a later attribute line overrides
/// an earlier one, so the `-text` line must sit after the `*` line or the snapshot enters
/// the LF conversion and its sha256 entries stop matching.
#[test]
fn gitattributes_lf_default_before_bundle_pack_bytes() {
    let text =
        fs::read_to_string(repo_root().join(".gitattributes")).expect(".gitattributes is shipped");
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let star_index = lines
        .iter()
        .position(|line| *line == "* text=auto eol=lf")
        .expect(".gitattributes must contain the line `* text=auto eol=lf`: text files must check out LF on every host so byte comparisons match the stored bytes");
    let bytes_index = lines
        .iter()
        .position(|line| *line == "templates/bundle-packs/** -text")
        .expect(".gitattributes must contain the line `templates/bundle-packs/** -text`: the bundle-pack snapshot must stay byte-exact or its recorded sha256 entries stop matching");
    assert!(
        bytes_index > star_index,
        "the `templates/bundle-packs/** -text` line must come after the `* text=auto eol=lf` line: a later .gitattributes line overrides an earlier one, so the wrong order drops the byte-exact protection"
    );
}

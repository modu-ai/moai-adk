//! The Rust mutation runner suite (SPEC-20261210-rust-mutate): `runner` is the
//! port of the Python `tools/mutate.py` library surface, `runner_smoke` proves the
//! core pieces on this host. The `mutate_*_test` modules are the ports of the
//! deleted Python test modules (their method-by-method table is in the SPEC
//! Result).
// The one place a test starts cargo on a scratch crate (tests/test_scratch_cargo.rs).
#[path = "../common/cargo.rs"]
mod scratch_cargo;

mod mutate_compiler_test;
mod mutate_deadline_test;
mod mutate_gitlink_test;
mod mutate_source_safety_test;
mod mutate_test;
mod runner;
mod runner_smoke;

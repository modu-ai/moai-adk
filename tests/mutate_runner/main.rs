//! The Rust mutation runner suite (SPEC-20261210-rust-mutate): `runner` is the
//! port of the Python `tools/mutate.py` library surface, `smoke` proves the
//! core pieces on this host. The `mutate_*_test` modules are the ports of the
//! deleted Python test modules (their method-by-method table is in the SPEC
//! Result).
mod mutate_compiler_test;
mod mutate_deadline_test;
mod mutate_gitlink_test;
mod mutate_source_safety_test;
mod mutate_test;
mod runner;
mod smoke;

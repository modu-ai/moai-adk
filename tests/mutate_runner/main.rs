//! The Rust mutation runner suite (SPEC-20261210-rust-mutate): `runner` is the
//! port of the Python `tools/mutate.py` library surface, `smoke` proves the
//! core pieces on this host. The ported Python test modules join as later
//! `mod` items of this crate.
mod mutate_compiler_test;
mod mutate_deadline_test;
mod mutate_source_safety_test;
mod mutate_test;
mod runner;
mod smoke;

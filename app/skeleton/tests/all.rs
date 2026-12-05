//! Every integration test of this crate as one binary: a file under `tests/` that is not a
//! module here, or a target of its own in `Cargo.toml`, does not run.

#[path = "kept_form.rs"]
mod kept_form;

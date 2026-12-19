//! Boundary pins for the `Bytes::append` fixture stub
//! (`soroban_cost_lints/ui/bytes_append_in_loop.rs`), issue #1202.
//!
//! The `Bytes` stub in the UI fixture is a zero-sized type whose `append`
//! returns `()`, so the boundary input is an empty `Bytes` and the call must
//! complete without panicking. The representative case exercises the same
//! method through the fixture's `Vec` stub as well.

#![allow(unknown_lints, dead_code)]

#[rustfmt::skip]
#[path = "../ui/bytes_append_in_loop.rs"]
mod bytes_append_in_loop;

use bytes_append_in_loop::soroban_sdk::{Bytes, Vec};

#[test]
fn append_boundary_empty_bytes_completes_without_panic() {
    let mut target = Bytes;
    let empty = Bytes;
    target.append(&empty);
}

#[test]
fn append_representative_inputs_complete_without_panic() {
    let mut target = Bytes;
    let other = Bytes;
    target.append(&other);

    let mut values = Vec::<u8>::new();
    let more = Vec::<u8>::new();
    values.append(&more);
}

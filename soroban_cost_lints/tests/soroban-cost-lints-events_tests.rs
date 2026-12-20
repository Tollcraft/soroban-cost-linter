//! Pins the boundary behaviour of `Env::events` as defined by the shared
//! `ui/main.rs` fixture. Closes #1252.
//!
//! The accessor is a stand-in for the SDK method inside a UI fixture, so the
//! fixture is compiled in verbatim and these tests call the very definition the
//! lints are exercised against. The `.stderr` golden files only see its call
//! sites at compile time and would not notice a change in what it returns.

// The fixture carries `fn main`, unused cases and parameters, and `allow`s
// naming our lints.
#![allow(dead_code, unused_variables, unknown_lints, clippy::all)]

// `ui/main.rs` opens with inner attributes, which `include!` rejects, so it is
// mounted as a module instead.
#[rustfmt::skip]
#[path = "../ui/main.rs"]
mod main_fixture;

use main_fixture::soroban_sdk::{Env, events::Events};

#[test]
fn events_with_no_arguments_returns_an_empty_handle() {
    let signature: fn(&Env) -> Events = Env::events;
    let events = signature(&Env);

    assert_eq!(std::mem::size_of_val(&events), 0);
}

#[test]
fn events_from_a_cloned_env_publishes_without_retaining_anything() {
    let events = Env.clone().events();
    let topics = std::hint::black_box((7u32, "transfer"));

    events.publish(topics, 42u64);
    let () = events.publish((), ());

    assert_eq!(std::mem::size_of_val(&events), 0);
}

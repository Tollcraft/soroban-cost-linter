# `vec_index_in_loop`

**Default Severity:** `warn`

**Target Resource:** Compute — one host call per element.

## What it does

Flags a `for` loop that indexes a `soroban_sdk::Vec` with its own loop variable, through either `get` or `get_unchecked`, including the cast form `v.get(i as u32)`.

## Why is this bad?

A Soroban `Vec` keeps its elements on the host side, so every indexed read is a metered host call that serializes one element back into the guest. `for i in 0..v.len() { v.get(i) }` therefore crosses the guest/host boundary once per element to walk a collection the loop could visit by iterating it, or by copying it out in a single call.

## Example

```rust
for i in 0..recipients.len() {
    pay(&recipients.get(i).unwrap());
}
```

Iterate the collection instead, or copy it out once and index the native value:

```rust
for recipient in recipients.iter() {
    pay(&recipient);
}
```

The report points at the whole `for` loop because the cost is the loop shape, not one call. `std::vec::Vec`, an index that is not the loop variable, a collection the loop mutates (so the reads genuinely change), and a `while` or `loop` counter are not reported — `collection_len_in_loop_condition` covers the repeated-`len()` part of those shapes.

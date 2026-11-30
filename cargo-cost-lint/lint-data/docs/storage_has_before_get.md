# `storage_has_before_get`

| Default Severity | Category |
| ---------------- | -------- |
| `warn`           | Storage  |

## What it does

Flags a storage `has(&k)` probe used as an `if` condition or a `match` guard when the guarded body then calls `get(&k)` on the same accessor and key.

## Why is this bad?

`get` returns `Option<V>`, so it already answers the presence question. The preceding `has` is a second metered ledger read of the same entry, costing another ledger access and decode for information the `get` returns anyway.

## Example

```rust
// ❌ Bad: has() then get() reads the same key twice
if storage.has(&key) {
    let value: Option<u32> = storage.get(&key);
}
```

```rust
// ✅ Good: read once and match on the Option
if let Some(value) = storage.get::<_, u32>(&key) {
    // use value
}
```

## Scope

- The statement-pair form (`has(&k); get(&k);`) is owned by `soroban_redundant_storage_read`; this lint reports only the control-flow shape with the probe in a condition or guard.
- A different key or accessor is silent.
- A `set` of the same accessor and key before the guarded `get` suppresses the report because the write changes the observable value.
- Deeper control flow inside the guarded block is out of scope.
- Suppress with `#[allow(storage_has_before_get)]` when the presence result drives logic the `get` result cannot express.

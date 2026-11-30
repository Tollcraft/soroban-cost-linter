# `storage_read_after_write_same_key`

| Default Severity | Category |
| ---------------- | -------- |
| `warn`           | Storage  |

## What it does

Flags the first `get(&k)` after `set(&k, &v)` on the same storage accessor and key within one function body, including a `get` nested in an `if` block after the write.

## Why is this bad?

The write already supplied the value that the following read decodes. Reading it back pays a second metered ledger read and ledger round trip for a value the contract still owns.

## Example

```rust
// ❌ Bad: reading back the value just written
storage.set(&key, &value);
let again: Option<u32> = storage.get(&key);
```

```rust
// ✅ Good: reuse the value that was written
storage.set(&key, &value);
use_value(value);
```

## Scope

- Reads of a different key or a different accessor are silent.
- A `get` before the `set`, or a second `set` of the same key before the read, is silent.
- Only the first read after a write is reported; repeated unchanged reads belong to `soroban_redundant_storage_read`.
- Walking is ordered across nested blocks, so a read in a nested `if` after the write is still found.
- Suppress with `#[allow(storage_read_after_write_same_key)]` when the read intentionally observes a write made by a nested call.

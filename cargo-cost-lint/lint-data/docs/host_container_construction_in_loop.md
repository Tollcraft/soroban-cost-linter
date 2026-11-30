# `host_container_construction_in_loop`

| Default Severity | Category |
| ---------------- | -------- |
| `warn`           | Memory   |

## What it does

Flags `Vec::new()`, `Map::new()` and `Bytes::new()` calls inside `for`, `while` or `loop` bodies when the constructor resolves to a `soroban_sdk` container type.

## Why is this bad?

Each construction allocates a fresh host object and object-table handle. Repeating it per iteration churns the host object table and can force repeated guest/host crossings for a container that could be created once and reused.

## Example

```rust
// ❌ Bad: a new host Vec on every iteration
for item in items {
    let scratch = soroban_sdk::Vec::new(&env);
    scratch.push_back(item);
}
```

```rust
// ✅ Good: construct once, then clear and reuse
let mut scratch = soroban_sdk::Vec::new(&env);
for item in items {
    scratch.clear();
    scratch.push_back(item);
}
```

## Scope

- Only the three SDK container constructors named above are reported.
- `with_capacity`, `std` collections and same-named local types are silent: the callee definition and result type must resolve to `soroban_sdk::{Vec, Map, Bytes}`.
- The enclosing loop is resolved with the shared helper, so the diagnostic follows the same closure rules as the other loop-gated lints.
- Suppress with `#[allow(host_container_construction_in_loop)]` when a fresh container per iteration is intentional.

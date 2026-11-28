# `map_contains_key_before_get`

| Default Severity | Category |
| ---------------- | -------- |
| `warn`           | Compute  |

## What it does

Flags a `map.contains_key(&k)` statement immediately followed by `map.get(&k)` on the same resolved `soroban_sdk::Map` and the same key.

## Why is this bad?

`Map::get` returns `Option<V>`, so it already reports whether the key exists. Probing with `contains_key` first performs a second host map lookup on the hit path, doubling the metered work needed for one answer.

## Example

```rust
// ❌ Bad: two lookups for one answer
if map.contains_key(&key) {
    let value: Option<u32> = map.get(&key);
}
```

```rust
// ✅ Good: get once and inspect the Option
if let Some(value) = map.get::<_, u32>(&key) {
    // use value
}
```

## Scope

- Only adjacent top-level statements of one block are paired.
- A different key, a different map, a lone `contains_key`, or a same-named local `Map` type stays silent.
- Suppress with `#[allow(map_contains_key_before_get)]` when the presence check has semantics beyond the following lookup.

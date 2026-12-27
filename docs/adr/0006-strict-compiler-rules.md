# 0006. The compiler enforces the rules, and `unsafe` has one place

Accepted, 2026-12-27.

**Context.** Outside `unsafe`, Rust rules out invalid memory accesses and data races. ESP-IDF is
written in C, so some call has to be `unsafe`. `esp-idf-svc` already wraps most of them.

**Decision.**

- Only `crates/adapters-idf` may contain `unsafe`, in modules that ask for it with a reason. Each
  block makes one call and has a `SAFETY` comment. All the other crates forbid it.
- `allow` is not allowed. An exception is `#[expect(lint, reason = "...")]`, which fails when it
  stops being needed.
- Clippy runs with `all`, `pedantic` and a selection of `restriction`: no `unwrap`, `panic`,
  unchecked indexing, `as` or arithmetic that can overflow. Any warning fails CI.
- Release builds check overflows in our code. The dependencies do not: with Matter it takes 46 KiB.

**Not covered.** The dependencies have their own `unsafe`, and ESP-IDF is C. We review them before
adding them (see `deny.toml`), but these rules do not reach inside.

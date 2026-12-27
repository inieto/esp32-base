# 0005. MIT or Apache-2.0, and no GPL code

Accepted, 2026-12-27.

**Decision.** Dual license, as usual in Rust. Meshtastic and the Prusa styles are GPL-3.0: we take
ideas from them, never code. CI rejects dependencies whose license is not in `deny.toml`.

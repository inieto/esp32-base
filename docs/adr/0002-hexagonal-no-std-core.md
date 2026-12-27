# 0002. Hexagonal architecture with a `no_std` core

Accepted, 2026-12-27.

**Decision.** `crates/core` holds the domain and the ports. It is `no_std`, has no `unsafe` and never
depends on ESP-IDF. Adapters implement the ports, and only `firmware/src/main.rs` puts them together.

**Consequences.** The logic is tested on a computer. CI builds the core for a target without `std`,
so a dependency on it cannot slip in. Another platform needs new adapters only.

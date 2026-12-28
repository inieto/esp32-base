# 0004. Matter first, MQTT optional

Accepted, 2026-12-27. The C3 part is settled in [0007](0007-matter-on-the-c3.md).

**Context.** The target home has Google Home speakers and no Home Assistant.

**Decision.** Matter, with `rs-matter`, is the main way into Google Home. MQTT with Home Assistant
discovery is an optional module.

**Limits.** Phase 1 measures web, BLE and Matter together. Matter stays on the C3 if the image leaves
15 % of the partition free and 40 KB of RAM remain free at the worst moment. Otherwise an S3 acts as
a bridge.

**Known risks.** `rs-matter` pulls in three small MPL-2.0 crates (`brownstone`, `indent_write`,
`nom-supreme`). They only run at build time, and `deny.toml` accepts them by name.

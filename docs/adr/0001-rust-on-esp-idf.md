# 0001. Rust on ESP-IDF

Accepted, 2026-12-27.

**Context.** The base needs HTTP, BLE, ESP-NOW, MQTT, OTA, PPP and a camera, on the ESP32, C3 and S3.

**Decision.** Rust with `std` on ESP-IDF v5.5.5, through `esp-idf-svc`. Not `esp-hal`: its radio crate
is still a release candidate and we found no mature camera driver.

**Consequences.** Mature services from day one, and larger images than bare metal. The `esp-idf-*`
crates are community maintained, so versions are pinned and the core does not know them (0002).

# 0007. Matter runs on the C3

Accepted, 2026-12-28. It settles the open part of [0004](0004-matter-first.md). To be confirmed by
adding a light to Google Home; if that fails, an S3 acts as a bridge.

**Context.** The limits were 15 % of the partition and 40 KB of RAM free at the worst moment. With the
default settings of ESP-IDF, pairing over BLE and WiFi at once left 22 KB. On the C3, code that runs
from RAM takes the place of data.

**Decision.** Matter stays on the C3, with three conditions:

- `sdkconfig.defaults.esp32c3` moves the code of WiFi, FreeRTOS and the heap from RAM to flash, and
  uses 6 fixed WiFi buffers instead of 10.
- The web server is off while pairing.
- Matter is built with `opt-level = "z"`.

**Consequences.** Measured on a board ([details](../MEDICIONES.md)):

- 118 KB of RAM free in normal use with the web, and 70 KB while pairing without it.
- 16 % of the partition is free, just above the limit: there is little room for more features next to
  Matter, web and BLE. CI builds that image and fails below 15 %.
- Over WiFi, a page takes 82 ms instead of 57, and transfers are about a fifth slower.

**Not known yet.** The RAM used by a real pairing and by the sessions of a home, and whether Matter and
MQTT fit together.

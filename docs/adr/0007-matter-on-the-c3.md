# 0007. Matter runs on the C3

Accepted, 2026-12-28. It settles the open part of [0004](0004-matter-first.md). Confirmed the same day
by adding a light to Google Home and switching the LED of the board from the app.

**Context.** The limits were 15 % of the partition and 40 KB of RAM free at the worst moment. With the
default settings of ESP-IDF, pairing over BLE and WiFi at once left 22 KB. On the C3, code that runs
from RAM takes the place of data.

**Decision.** Matter stays on the C3, with these conditions:

- `sdkconfig.defaults.esp32c3` moves the code of WiFi, FreeRTOS and the heap from RAM to flash, and
  uses 6 fixed WiFi buffers instead of 10.
- The web server is off while pairing.
- The board pairs over BLE and then restarts without it. BLE only starts on a board with no home.
- Holding the BOOT button for five seconds makes the board forget its home and WiFi and pair again. It
  waits for the button to be released: the chip would start in its flashing mode otherwise.
- The Matter task has 20 KiB of stack. The 10 KiB of the upstream example overflow while signing.
- Matter is built with `opt-level = "z"`, without enterprise WiFi and with the `printf` of the ROM.
- Each board has a random pairing code, written when it is flashed and kept in `private/boards/`. The
  names are in `firmware/identity.ini`.

**Consequences.** Measured on a board ([details](../MEDICIONES.md)):

- At the worst moment, 78 KB of RAM free in a home with the web loaded, and 47 KB while pairing. With
  BLE left on, the first one is 15 KB.
- The image takes 1625 KiB of the 1632 allowed: there is no room for more features next to Matter, web
  and BLE. CI builds that image and fails below 15 % free.
- After pairing, the light is offline for about 45 seconds.
- A BLE console or BLE sensors do not fit on a C3 with Matter and web.
- Over WiFi, a page takes 82 ms instead of 57, and transfers are about a fifth slower.

**Not known yet.** Voice control, days of use, more than one home or app at once, and whether Matter and
MQTT fit together.

**Pairing without BLE (2026-12-29).** Google Home also adds the light when it is already on the WiFi,
with an image that has no BLE. That image takes 1406 KiB, leaves 134 KB of RAM free while pairing, and
needs no restart. It worked both times with the QR read by Google Lens. It also worked with the 21-digit
code, which has the vendor and the product, pasted in Google Home. The 11-digit code never worked, and a
web page cannot open Google Home with an `MT:` link. It needs another way to enter the WiFi, such as a
setup page on the board's own network. Which of the two a C3 uses by default is still open.

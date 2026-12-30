# 0008. The board is set up on its own WiFi network

Accepted, 2026-12-29. Tested on a C3 with one phone, from the setup page to Google Home
([measurements](../MEDICIONES.md), section 9).

**Context.** Pairing without BLE saves flash and RAM ([0007](0007-matter-on-the-c3.md)), but the board
needs another way to get the WiFi of the home. It must not need an app or an account.

**Decision.** A board that knows no network creates its own, with a page to choose one.

- The board is on its own network or on the one of the home, never on both. So its address can be the
  same as the router's, and the page has to show everything before it connects.
- It saves a network only after joining it. If it cannot, its own network comes back and the page says
  why.
- After 5 minutes without the home it opens its network and takes turns, without forgetting anything.
  It does not leave while a phone is connected. Holding BOOT for 5 seconds forgets everything.
- With Matter, the page copies the 21-digit code before the phone leaves. Then the board restarts, to
  give Matter the radio and the memory.
- The label has one QR, to join the network of the board. A QR for Matter would be scanned first, and
  without BLE it only works after the WiFi. Its digits are there as a spare.
- The rules are in `core`, tested on a computer. `adapters-idf` has the radio, the page and the DNS server
  that makes phones open it.

`firmware/identity.ini` has the options, written by `tools/flash.sh` without a build:

- The password is random English words, made once per board. Capitals and spaces are fine, but the WiFi
  standard only covers ASCII, so no accents. Four words out of 2048 are 44 bits.
- It can also be open. Then anybody near can read the WiFi password while it is typed: the page has no
  HTTPS, because no browser would trust its certificate.

**Consequences.**

- The WiFi password is saved without encryption: whoever has the board can read it. Encrypting it is
  pending. It needs an eFuse, which rule 7 of `AGENTS.md` forbids, so it will be a separate decision.
- The page is only in Spanish.
- Whoever has the label can set the board up, but only while its network is on.

# 0009. What the board saves can be encrypted, but not by default

Accepted, 2026-12-30, as an option. Tested on a C3 with simulated eFuses and a test key
([measurements](../MEDICIONES.md), section 10). No real eFuse has been written.

**Context.** The board saves the WiFi password, and with Matter its keys, as they are. Reading the flash
with a cable is enough to get them. ESP-IDF can encrypt that partition with a key that the chip keeps in an
eFuse. Writing an eFuse cannot be undone, and rule 7 of `AGENTS.md` forbids it.

**Decision.** `ENCRYPTED=1` builds a firmware that encrypts that partition. Without it, the code is not
even in the image.

- **The firmware never writes the key.** ESP-IDF does it by itself on the first boot of a chip without one.
  `nvs::open` looks first, and stops with a message if there is no key.
- `tools/encryption_key.sh` writes it, in the last key block. It asks to type `BURN`, keeps no copy, and
  erases what was saved without encryption. This is the only exception to rule 7, for one board at a
  time and only run by a person who decides it.
- `ENCRYPTED=simulated` tests everything except the key of the chip: the hardware cannot read a simulated
  eFuse, so a fixed key takes its place.

**Consequences.**

- It protects from reading the flash, and not from more. Without Secure Boot, whoever has the board can
  write a program that asks the chip to decrypt. A stolen board still means changing the WiFi password.
- The ESP32 cannot do it: it has no such hardware. The C3 and the S3 can.
- The password of the setup network and the pairing code are in another partition, not encrypted. They
  are on the label too.
- A board changes from one way to the other by losing its WiFi and its pairing. The same `ENCRYPTED` has to
  be given to `tools/build.sh` and `tools/flash.sh`.

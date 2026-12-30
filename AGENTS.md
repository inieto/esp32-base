# Rules for working in this repo

A modular ESP32 base in Rust: ESP32-C3 (the floor, 4 MB of flash), ESP32 and ESP32-S3.
Plan: [`docs/PLAN.md`](docs/PLAN.md) (Spanish). Decisions: [`docs/adr/`](docs/adr/).

## Layout

- `crates/core`: domain and ports. `no_std`, no ESP-IDF, no `unsafe`.
- `crates/adapters-idf`: ESP-IDF behind safe functions, and the only place for `unsafe`.
- `firmware`: reference firmware and composition root. A separate cargo workspace.
- `firmware/examples` and `probes/matter`: phase 1 probes, temporary. Results in [`docs/MEDICIONES.md`](docs/MEDICIONES.md).
- `tools`: build, size check, flash and serial monitor. `flash.sh` overwrites the board: ask first.

New crates (modules, adapters, boards, testkit) are created when a phase needs them.

## Rules

1. `core` depends on nothing outside itself. Only `firmware/src/main.rs` knows concrete adapters.
2. Modules do no I/O: they receive an event and return effects.
3. `unsafe` only to call C, only in `crates/adapters-idf`, behind a safe function. Never use it to get
   around the borrow checker, lifetimes, `Send` or `Sync`, to share globals or to save memory.
   Never silence a warning: fix the cause. A real exception is `#[expect(lint, reason = "...")]`
   ([ADR 0006](docs/adr/0006-strict-compiler-rules.md)).
4. Never copy GPL code (Meshtastic, Prusa styles). Ideas are fine, code is not.
5. Review a dependency before adding it, and keep it pinned in `Cargo.lock`.
6. Never commit secrets, device backups or keys, and never log them.
7. Never write eFuses, and never enable Secure Boot or Flash Encryption: they are irreversible. Only a
   person may run `tools/encryption_key.sh` on a board ([ADR 0009](docs/adr/0009-encrypted-storage.md)).
8. Say "builds" or "tested on hardware", and never the second without having done it.
9. Code, ADRs and commits in English.

## Checks

```bash
cargo +stable fmt --check
cargo +stable clippy --all-targets --locked -- -D warnings
cargo +stable test --locked
tools/build.sh c3        # also: esp32, s3
tools/clippy.sh          # the firmware and its probes
```

## Known pins

- `nightly-2026-10-19` for the C3: newer nightlies cannot build `std` for ESP-IDF (rust-lang/rust#164555).
- `libc` 0.2.191 and `rustix` 1.1.6: `esp-idf-sys` 0.39.0 does not build with `libc` 0.2.192
  (esp-rs/esp-idf#673). Drop both when a fixed release exists.

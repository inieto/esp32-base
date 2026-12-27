# 0003. Versioned crates and a small template

Accepted, 2026-12-27.

**Decision.** Projects depend on versioned crates. A small `cargo-generate` template starts a new
project. The base is not a repository to copy.

**Consequences.** A fix reaches every project by raising a version. Public interfaces need care, and
stay at 0.x until version 0.1 has been used in a real project.

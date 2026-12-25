# SigmaOS-kernel-headers

UAPI header index: parse linux/*.h defines/enums/structs, symbol DB, header generation.

## Status & Architecture
- **Maturity:** `Beta`
- **Provides:** `uapi-parser`, `symbol-index`, `header-renderer`
- **Depends On:** None declared
- **Test Evidence:** 16 tests green; CLI e2e verified (parse/render/index/find/show/demo on futex.h fixture)
- **Source Modules:** `src/lib.rs`, `src/main.rs`, `src/uapi.rs`

## Verification
```sh
cargo fmt --check
cargo clippy --offline --all-targets -- -D warnings
cargo test --offline
```

# SigmaOS-kernel-headers

UAPI header index: parse linux/*.h defines/enums/structs, symbol DB, header generation

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `uapi-parser`, `symbol-index`, `header-renderer`
- **Depends on:** none declared
- **Test evidence:** `16 tests green; CLI e2e verified (parse/render/index/find/show/demo on futex.h fixture)`
- **Next milestone:** conditional evaluation, typedef/union, bitfields, /usr/include discovery

## Modules

- `uapi`

## Overview

UAPI header index — parse `linux/*.h`-style headers into a symbol
database and regenerate canonical header text.

- **Category:** System Services
- **Engine:** kernel-headers
- **Tier:** 2
- **Language:** Rust
- **Provides:** uapi-parser, symbol-index, header-renderer

## What it does

- **`parse_header`** — extracts the UAPI C subset: object-like
  `#define NAME value` (function-like macros skipped), `enum` blocks
  with explicit/implicit members, `struct` blocks with field decls;
  `//` and `/* */` comments stripped; `#` preprocessor lines tracked
  but not evaluated; unterminated blocks → typed `HeaderError`.
- **`SymbolIndex`** — header-path → `HeaderSymbols` map with
  `find_defines` substring search and exact `define` lookup.
- **`render_symbols`** — canonical header regeneration (defines,
  enums with values, structs with `;`-terminated fields).
- Serde JSON throughout for index persistence.

## CLI

```sh
sigmaos-kernel-headers parse /usr/include/linux/futex.h
sigmaos-kernel-headers render futex.h > futex.gen.h
sigmaos-kernel-headers index /usr/include/linux index.json
sigmaos-kernel-headers find index.json FUTEX
sigmaos-kernel-headers show index.json FUTEX_WAKE
sigmaos-kernel-headers demo
```

## Honest limits

Parses the UAPI subset only — no preprocessor evaluation
(`#ifdef`/`#if` expressions are preserved as opaque lines), no macro
expansion, no typedef/union/bitfield layout. Complements
`SigmaOS-kernel-linux` (syscall ABI/errno metadata) and
`SigmaOS-kernel-module` (kmod database tooling).

## Build & Test

```sh
cargo build
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
```

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.

## License

GPL-3.0-or-later — see [LICENSE](../LICENSE).

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector & registry
- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet status & agent guide
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-kernel-headers)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)

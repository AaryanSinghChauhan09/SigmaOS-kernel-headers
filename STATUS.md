# SigmaOS-kernel-headers — Status

> **Last Inspected:** 2026-12-25 | **Component ID:** `sigmaos-kernel-headers` | **License:** `GPL-3.0-or-later`

## 1. Current Working Status

- **Description:** UAPI header index: parse linux/*.h defines/enums/structs, symbol DB, header generation
- **Working State**: Working — CLI verified end-to-end
- **Declared Maturity**: Beta
- **Test Evidence**: 16 tests green (define/enum/struct parsing on fixture, function-like macro skip, comment stripping, index find/define, unterminated-block error); e2e: parse+render round-trip on futex.h fixture, index→find→show queries, demo output. Fixed take_member empty-member bug, E0308/E0599 type errors, clippy needless_return/manual_pattern_char_comparison.
- **Next Milestone**: #ifdef/#if conditional evaluation, typedef/union support, bitfield offsets, installed-header discovery (/usr/include/linux)
- **CI Workflows**: scaffold workflows present; candidate for `cargo test` matrix
- **Git State**: Local commit; GitHub repo creation pending (rate limit)

## 2. What's implemented

`uapi.rs` (`Define`/`EnumMember`/`EnumDef`/`StructField`/`StructDef`/`HeaderSymbols`, `parse_header`, `strip_block_comments`, `SymbolIndex` add/find_defines/define/len, `render_symbols`, `HeaderError`) · CLI `parse`/`render`/`index`/`find`/`show`/`demo`.

## 3. Architecture

Single mechanism-only module over the fleet `ComponentLifecycle` scaffold; pure parsing + serde JSON, `#![forbid(unsafe_code)]`.

## 4. Honest limits & scope split

UAPI-subset parser only — no cpp evaluation. Distinct from `SigmaOS-kernel-linux` (ABI metadata), `SigmaOS-kernel-module` (module DB), `SigmaOS-kernel-cmdline` (boot params).

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Beta`
- **Next milestone:** conditional evaluation, typedef/union, bitfields, /usr/include discovery
- **Test evidence:** 16 tests green; CLI e2e verified (parse/render/index/find/show/demo on futex.h fixture)
- Declared next milestone: conditional evaluation, typedef/union, bitfields, /usr/include discovery
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->

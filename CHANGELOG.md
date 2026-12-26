# Changelog

## 2.0.4

### Patch Changes

- [#252](https://github.com/stella/text-search/pull/252) [`e53e8fd`](https://github.com/stella/text-search/commit/e53e8fdc84d6ce893ebd8f0006b42bb0439400f6) Thanks [@jan-kubica](https://github.com/jan-kubica)! - The search engines move to `@stll/aho-corasick` 2.1.1, `@stll/fuzzy-search` 1.4.5 and `@stll/regex-set` 1.1.4, with refreshed Rust dependencies.

## 2.0.3

### Patch Changes

- [#245](https://github.com/stella/text-search/pull/245) [`ca87351`](https://github.com/stella/text-search/commit/ca873516a2828ecbaf7f8d203895ed78f58ae606) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Report all matching regular expression indices in membership queries regardless of regex chunk size.

- [#249](https://github.com/stella/text-search/pull/249) [`5091b57`](https://github.com/stella/text-search/commit/5091b575e50a36f7e597ed320d6b058e322ae8d7) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Report matching literal patterns without collecting every match, and refresh the Aho-Corasick and regex engines.

## 2.0.2

### Patch Changes

- [#229](https://github.com/stella/text-search/pull/229) [`803d80e`](https://github.com/stella/text-search/commit/803d80e250c891b74f0902f02bc51fe29b3e353a) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Expose typed bundles to Bun AOT consumers for the native search and Vite plugin entries.

- [#228](https://github.com/stella/text-search/pull/228) [`859d7bf`](https://github.com/stella/text-search/commit/859d7bf8c0fe18c956084ad2150c21cab9a0f3a9) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Build native and browser ESM packages with Bun and resolve browser declarations through the WASM engines.

- [#234](https://github.com/stella/text-search/pull/234) [`b9891ca`](https://github.com/stella/text-search/commit/b9891cac04b26395e80c8968eaea0507556c85a1) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Reduce temporary allocations when combining matches from multiple search engines for search and replacement.

- [#241](https://github.com/stella/text-search/pull/241) [`9d516b6`](https://github.com/stella/text-search/commit/9d516b6a1f1e754a044c65becd0e353fc4dd56b4) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Update the native, browser and Rust search engines to short-circuit whole-word and fuzzy presence checks and reduce copying in mixed regex searches.

- [#244](https://github.com/stella/text-search/pull/244) [`99f43d5`](https://github.com/stella/text-search/commit/99f43d533dd3b4fbc4ca950fe581b2859961f5aa) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Refresh the native, browser and Rust search engines for independent regex matches and fuzzy queries.

- [#233](https://github.com/stella/text-search/pull/233) [`8c33c30`](https://github.com/stella/text-search/commit/8c33c30d33ff5ff1bd7c90cd901cb326ee63434c) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Omit source maps from published native and browser packages. Stack traces now point to the distributed JavaScript.

- [#243](https://github.com/stella/text-search/pull/243) [`bd5fb72`](https://github.com/stella/text-search/commit/bd5fb72235ddf81b0af9648048aee57aa11c4c00) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Preserve the full span of overlapping cues in Rust windowed regex searches and reduce the work required to check matches against disjoint windows.

- [#209](https://github.com/stella/text-search/pull/209) [`8fc5805`](https://github.com/stella/text-search/commit/8fc58058e9c69639458f126d5183623fb3dbd625) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Apply the shared library lint rules to the search core; behaviour is unchanged.

- [#235](https://github.com/stella/text-search/pull/235) [`a3498d4`](https://github.com/stella/text-search/commit/a3498d43038438df1793157877f7b5f59042089d) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Preserve matches on later regex alternatives and optional supplementary Unicode characters when inferring required prefixes.

## 2.0.1

### Patch Changes

- [#204](https://github.com/stella/text-search/pull/204) [`7edc113`](https://github.com/stella/text-search/commit/7edc113a48c0d91fafae32146b2a8de87258a616) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Require the engine releases that start in a browser: `@stll/aho-corasick` 2.0.3, `@stll/fuzzy-search` 1.4.2 and `@stll/regex-set` 1.1.0, with their WebAssembly packages. Earlier releases paired emnapi 2.0.0-beta.2 with a runtime that does not match it, so the threaded WebAssembly build could fail to load.

## 2.0.0

### Major Changes

- [#202](https://github.com/stella/text-search/pull/202) [`082323b`](https://github.com/stella/text-search/commit/082323b5e6bd6a66be8cdfb1aac93c309aadbc27) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Run literal patterns on `@stll/aho-corasick` 2.0.2 in the native entry and on `@stll/aho-corasick-wasm` 2.0.2 in the WebAssembly entry. Node 20.19+, 22.13+ or 23.5+ is required, as for the engine. Overlapping and split identity routes report every index of a repeated pattern, as before.

- [#169](https://github.com/stella/text-search/pull/169) [`02ab728`](https://github.com/stella/text-search/commit/02ab728c04ac9099a80fec04eb026915365c41e5) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Select literal matches globally across engine routes, preserve every literal occurrence for overlap-all searches, and make longest selection independent of pattern order. Empty literal patterns are rejected with EmptyPatternError.

### Minor Changes

- [#194](https://github.com/stella/text-search/pull/194) [`6939e7e`](https://github.com/stella/text-search/commit/6939e7e7a501d6d24f6f4226ef0828c4d6e3ee13) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Wire the published fuzzy-search 1.4 native and WASM entity engines into EntityIndex, replacing the unavailable placeholder. Derive entity data contracts from the upstream API and gain compact postings and faster vocabulary search.

### Patch Changes

- [#192](https://github.com/stella/text-search/pull/192) [`8564460`](https://github.com/stella/text-search/commit/85644607e1e961d5701808af24366a20f670e77a) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Refresh build dependencies and generated development environment configuration.

- [#197](https://github.com/stella/text-search/pull/197) [`f488db6`](https://github.com/stella/text-search/commit/f488db6424c58cd81cac133665f037708ce087f8) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Update the native and WebAssembly regex engines to 1.0.9 while preserving the search orchestrator match and offset contracts.

## 1.1.0

### Minor Changes

- [#152](https://github.com/stella/text-search/pull/152) [`b082386`](https://github.com/stella/text-search/commit/b082386a5dc7e41c9df18042beb8c918ae5b8ea6) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Add the EntityIndex facade with boost-aware candidate thresholds, builder completion modes, serialization, and native memory accounting. The entity backend requires the forthcoming fuzzy-search 1.2.0 dependency update; the current typed stub reports that requirement explicitly.

### Patch Changes

- [#141](https://github.com/stella/text-search/pull/141) [`d5dcb96`](https://github.com/stella/text-search/commit/d5dcb964bc02e5b10ca1e3a25651e0981c491689) Thanks [@jan-kubica](https://github.com/jan-kubica)! - License the packages under Apache-2.0 and update the published license metadata.

- [#154](https://github.com/stella/text-search/pull/154) [`f7d7118`](https://github.com/stella/text-search/commit/f7d71180671427d55864a61d54e14b932918fe88) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Update the fuzzy-search engine to 1.1.5 in every package, including the minimum `@stll/fuzzy-search-wasm` version that `@stll/text-search-wasm` requires, and refresh the bon and wasm-bindgen crates.

## 1.0.11

### Patch Changes

- [#106](https://github.com/stella/text-search/pull/106) [`cc3c8ae`](https://github.com/stella/text-search/commit/cc3c8ae1019890b80e3b22bd06faaa22109ae90c) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Refresh dependencies and expose a compile-time checked Rust options builder.

## 1.0.10

### Patch Changes

- [#99](https://github.com/stella/text-search/pull/99) [`06e80b2`](https://github.com/stella/text-search/commit/06e80b27f470955e42c033d8afe0482d83053242) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Parallelize first-use searches across eligible lazy regex slots on small documents.

## 1.0.9

### Patch Changes

- [#95](https://github.com/stella/text-search/pull/95) [`2c56ed2`](https://github.com/stella/text-search/commit/2c56ed260a067bacee873efec5950fe7a0b84bff) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Make core timing and execution portable to single-thread WebAssembly hosts.

## 1.0.8

### Patch Changes

- [#88](https://github.com/stella/text-search/pull/88) [`de6319c`](https://github.com/stella/text-search/commit/de6319c6677dbec826731bed9d6c4f8c35f2f405) Thanks [@jan-kubica](https://github.com/jan-kubica)! - Reduce eager regex engine fragmentation and balance parallel work while preserving match selection.

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.6] - 2026-06-11

### Added

- Windows x64 support: require native engine versions that ship the
  `win32-x64-msvc` binding (`aho-corasick` `>=1.0.4`, `fuzzy-search`
  `>=1.1.2`, `regex-set` `>=1.0.5`).

## [1.0.4] - 2026-06-04

### Fixed

- Require faster wasm primitive versions (#47)

## [1.0.3] - 2026-06-04

### Changed

- Refresh shared tooling and AI setup (#44)

### Fixed

- Improve large search workload performance (#46)

## [1.0.2] - 2026-06-03

### Changed

- Enable Dependabot with 5-day cooldown (#27)
- Migrate publish steps to npm-publish-hardened (#31)
- Bump the oxc group across 1 directory with 2 updates (#28)
- Bump actions/setup-node in the actions group across 1 directory (#29)
- Bump the misc group across 1 directory with 5 updates (#30)
- Auto-refresh CHANGELOG.md on release (#35)
- Update deps and adopt shared tooling
- Sync shared ai prompts (#42)
- Update dependencies (#43)
- Bump oxfmt
- Bump regex-set to 1.0.2 (#45)

### Fixed

- Install unrun for tsdown 0.22 config loader (#34)
- Exclude @stll napi-rs platform sub-packages from quarantine (#33)

## [1.0.1] - 2026-04-20

### Fixed

- Bump regex-set minimum to ^1.0.1 (#26)

## [1.0.0] - 2026-04-18

### Changed

- Init
- Simplify MIT copyright notice
- Correct license holder casing and fix non-code PR checks (#24)
- Cut 1.0.0 (#25)

[1.0.4]: https://github.com/stella/text-search/compare/v1.0.3..v1.0.4
[1.0.3]: https://github.com/stella/text-search/compare/v1.0.2..v1.0.3
[1.0.2]: https://github.com/stella/text-search/compare/v1.0.1..v1.0.2
[1.0.1]: https://github.com/stella/text-search/compare/v1.0.0..v1.0.1
[1.0.0]: https://github.com/stella/text-search/compare/v1.0.0-rc.1..v1.0.0

<!-- generated by git-cliff -->

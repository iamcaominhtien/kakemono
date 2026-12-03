---
trigger: glob
globs: "bindings/**, python/**, src/lib.rs, Cargo.toml"
description: "Rules for language bindings (Node, Wasm, JVM, .NET, C ABI), Python package, and public Rust API."
---

# Bindings and Public API (`bindings/`, `python/`, `src/lib.rs`)

## Bindings (`bindings/`)

- Node.js, WebAssembly, the JVM and .NET share the façade of `bindings/core`: an option, a check
  or a default goes there (`RenderOptions`, `Target::options`), then into each binding's typed
  options (Node `#[napi(object)]` structs, the wasm TypeScript section, the Java and C# option
  classes). Keep the names camelCase and the same everywhere.
- After changing the C ABI (`bindings/c/src/lib.rs`), regenerate `include/kakemono.h` with
  cbindgen; after changing the Node binding, commit the `index.js` and `index.d.ts` that
  `napi build` writes (CI checks both).
- A change to the library's public API that the bindings use can break them: build and test
  them (docs/BINDINGS.md, "Building and testing"); the `Bindings` workflow runs them on every pull
  request.

## Public API and packages

- The crate is published on crates.io and the Python package (`python/`) on PyPI, both by the
  release workflows. Only what `src/lib.rs` re-exports, plus `config`, `model` and `source`, is
  the public API; changing it is a breaking change (`feat!:`/`fix!:`). The `#[doc(hidden)]`
  modules are internals.
- `python/` is a separate crate, not a workspace member: run its `cargo fmt`/`clippy` from inside
  it. Its version is set from the release tag when wheels are built
  (`scripts/set-python-version.py`).
- The package on crates.io holds only what `include` in `Cargo.toml` lists.

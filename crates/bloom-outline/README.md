# bloom-outline

Extract source items from a grammar inside a flora or from a native Rust test.
The library returns half-open UTF-8 ranges in the supplied text. The Rust flora
maps each item to a source slice and makes attachment, diagnostic and name
ranges local to that slice before returning it over WIT.

```rust
use bloom_outline::{Rust, outline};
let file = outline::<Rust>("fn load() {}").unwrap();
assert_eq!(file.children[0].kind, "fn");
```

The Rust profile and tagged hash encoding adapt code from
[trust-but-verify](https://github.com/nikomatsakis/habeas-codicem/tree/40279bf1/crates/trust-but-verify/src/outline)
under MIT OR Apache-2.0. Bloom versions its own digests. Cross-engine hash
equality is not guaranteed.

Run `cargo test -p bloom-outline` for the native tests. Building the Wasm
component requires a WASI SDK, as described in the Bloom Book.

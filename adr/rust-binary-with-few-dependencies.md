# mock-sso is one Rust binary with few dependencies

## Context

`rfm`, `jsonr`, `sqlr`, `todoer` and `tunnelr` are Rust binaries with the same layout: an `xtask`
crate, cargo aliases, a small HTTP server and JSON in the crate, self-update from GitHub releases.
An identity provider needs RSA signatures, which are not worth writing by hand.

## Decision

**mock-sso is one Rust binary with the user interface embedded. The crates are `rsa`, `sha1`,
`flate2`, `getrandom` and `ureq`.**

- `rsa` (pure Rust, RustCrypto) signs JWTs and SAML, makes the key and parses it. It builds for
  static musl targets with no C toolchain.
- `sha1` only gives the SHA-1 fingerprint of the certificate, which older service providers ask for.
- `flate2` inflates the `SAMLRequest` of the HTTP-Redirect binding.
- `getrandom` gives codes, tokens and ids. `ureq` downloads releases for `mock-sso update`,
  with TLS by `rustls` and `aws-lc-rs`, the default of both: `rustls` deprecated `ring`, which has no
  post-quantum key exchange.
- HTTP, JSON, base64, DER, XML escaping and the `AuthnRequest` reader are small modules with tests.
- The crypto crates run optimized in the dev profile, so tests do not wait on a debug build of RSA.

## Consequences

- The binary starts fast and has no runtime to install.
- No XML or X.509 library: see `canonical-xml-by-construction.md` and
  `signing-key-in-the-mock-sso-folder.md`.

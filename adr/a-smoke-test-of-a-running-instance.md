# A smoke test checks a running instance

## Context

The Rust tests check the server from the inside of the repository. A person also wants to know
that an installed mock-sso, or one behind a tunnel, works end to end.

## Decision

**`scripts/smoke-test.sh [base-url]` runs every flow against a running mock-sso with curl,
openssl and python3, and verifies the signatures independently of the Rust code.**

- ID and access tokens are verified with openssl against the key of the JWKS certificate.
- SAML digests and signatures are recomputed and verified with openssl; xmlsec1 verifies the
  response when it is installed.
- `cargo smoke` starts a server on a free port and runs the script; CI runs it.

## Consequences

- The script also checks a tunnel: pass the tunnel URL.

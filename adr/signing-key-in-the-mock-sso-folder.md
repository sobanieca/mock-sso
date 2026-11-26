# The signing key is kept in the mock-sso folder

## Context

An app trusts the certificate in the SAML metadata or keys from the JWKS. Some apps copy the
certificate into their configuration. A key made on each start would break them on every restart.

mock-sso is installed to `~/.mock-sso/bin`. Spreading its other files over the XDG folders
(`~/.config`, `~/.cache`) would leave three places to find, inspect and remove.

## Decision

**The first run makes a 2048-bit RSA key and a self-signed certificate and keeps them in
`~/.mock-sso/`. Every later run and every port uses them. Everything else mock-sso keeps (the
update check) goes in the same folder; the XDG variables are not read.**

- The key is a PKCS#8 PEM with mode `0600` (`signing-key.pem`); the certificate is a version 1
  X.509 certificate (`certificate.pem`), `CN=mock-sso`, valid for 20 years, encoded by
  `src/der.rs`.
- The JWKS key id is derived from the modulus, so it is stable too.
- Deleting the two files gives a new key.

## Consequences

- An app configured once keeps working across restarts, ports and tunnels.
- Removing `~/.mock-sso` removes mock-sso completely.
- The port is bound before the key is loaded, so a busy port is reported at once; the server
  answers once the key is ready.

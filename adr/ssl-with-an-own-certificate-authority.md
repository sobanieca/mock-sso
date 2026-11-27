# --ssl serves HTTPS with an own certificate authority

## Context

A TCP tunnel such as tunnelr forwards bytes: the app on the internet gets what mock-sso speaks, so
HTTPS has to come from mock-sso. A bare tunnel address (`1.2.3.4:30185`) has no public
certificate. Every machine that calls mock-sso has to trust what it serves, and trust stores are
slow to change: browsers, the system store, Node.js and Java each have their own.

## Decision

**`--ssl` serves HTTPS with rustls. mock-sso makes a certificate authority once and keeps it in
`~/.mock-sso` (`ssl-ca.pem`, `ssl-ca-key.pem`); the server certificate it signs is kept there too
(`ssl-certificate.pem`, `ssl-key.pem`).**

- The person trusts the authority, not the server certificate. A start whose hosts the stored
  server certificate does not cover (a new tunnel host), or whose certificate expires within 30
  days, gets a new one from the same authority and the same key: nothing to trust again.
- The server certificate covers `localhost`, `127.0.0.1`, `::1` and the tunnel host, is valid
  for a year (macOS accepts at most 825 days) and has the extensions browsers require: subject
  alternative names, server authentication, key usage.
- Whether the stored certificate still fits is checked with the verifier of rustls, as a client
  that trusts the authority would check it.
- The authority is limited to one level (`pathLen 0`). Its key has mode `0600` and never leaves
  the folder; `/ssl/ca.pem` and the setup page serve only its certificate.
- A plain HTTP request to an `--ssl` port is redirected to `https://` (the first byte of a TLS
  connection is a handshake record).

## Consequences

- The person trusts one certificate per machine once, also when the tunnel address changes.
- A machine that trusts the authority accepts any certificate its key signs: the key must stay in
  `~/.mock-sso`, and the authority is trusted only on machines used for testing.

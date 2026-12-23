# AGENTS.md - Project Guidelines

## Project Overview

mock-sso - a SAML 2.0 and OpenID Connect identity provider for testing single sign-on, written in
Rust and distributed as a single binary. It is built for two scenarios: local development, and an
app on the internet reaching mock-sso through a tunnel (`--tunnel <url>`).

The project has two parts:

- `src/` - the Rust server: OIDC and SAML endpoints, the JSON API of the user interface, and the
  user interface itself, embedded into the binary from `ui/dist` by `build.rs`.
- `ui/` - the user interface (setup page, users, login page, playground), a single page app built
  with imp. Run `imp skill` inside `ui/` to learn imp before changing anything there.

## Build Commands

Development tasks are cargo aliases defined in `.cargo/config.toml` (backed by the `xtask` crate):

```bash
cargo mock-sso [args] # Run mock-sso from source (fast profile, no LTO)
cargo verify          # fmt --check, clippy -D warnings and all tests
cargo build-ui        # Build ui/ with imp into ui/dist (embedded by build.rs)
cargo dev             # Build the UI and start mock-sso on port 9090
cargo smoke           # Start mock-sso on a free port and run scripts/smoke-test.sh
```

- `cargo verify` is the pre-commit check and is what CI runs, with `cargo smoke`
- `mock-sso` without options starts with the options of its last start
  (`~/.mock-sso/last-command.json`); tests and the xtask always pass `--port`
- `cargo dev` and `cargo mock-sso` start a server that runs until it is stopped (don't run them
  in the foreground)
- Format code: `cargo fmt` (server) and `imp fmt` (inside `ui/`)
- Lint code: `cargo clippy` (server) and `imp lint` (inside `ui/`)
- UI tests: `imp test --unit` and `imp test --e2e` inside `ui/` (the e2e specs use `ui/mocks/`)
- Build the UI into the server: `cargo build-ui`. Run it after every UI change. `ui/dist` is not
  committed: CI builds the UI with imp before it builds the server
- The imp version is pinned in `ui/imp.json` (`version`): any imp binary, locally and in CI,
  hands the run to that version. Move it with `imp update [version]` inside `ui/`, never by hand
- The xtask strips its own `CARGO_PKG_*` variables before it runs cargo, so the build scripts of
  the dependencies do not rebuild on every run. Keep it that way
- RSA runs optimized in the dev profile (`[profile.dev.package.*]` in `Cargo.toml`): a debug
  build of the crypto crates makes key generation and signing slow enough to stall the tests

## Architecture

`src/main.rs` parses the arguments (`src/args.rs`), loads or makes the signing key
(`src/keys.rs`), sets the context (`src/context.rs`: base URL, port, key, users file) and serves.

- `src/http/` - a small HTTP/1.1 server on `std::net`: one thread per connection, keep-alive,
  `Content-Length` and chunked request bodies, responses from memory
- `src/app.rs` - routing: OIDC, SAML, the API of the user interface, and the user interface as the
  fallback (history routing: any path that is not a file serves `index.html`)
- `src/endpoints/` - one endpoint per file, each with a `handle` function
- `src/oidc.rs` - the authorization request, grants, and the tokens; `src/jwt.rs` signs and
  verifies RS256 JWTs
- `src/saml.rs` - the `AuthnRequest`, the signed response, the metadata. The XML is written in its
  exclusive canonical form (see `adr/canonical-xml-by-construction.md`); `src/xml.rs` escapes
  and reads XML, and writes an edited response back in canonical form
- `src/store.rs` - in-memory tables with a time to live: sign-ins waiting for the login page,
  the grants of responses being edited, codes, refresh tokens, playground responses
- `src/auth.rs` - `--auth`: the secret in `~/.mock-sso/auth-secret`, and which requests carry it
  (the first segment of the path, or the cookie it sets); `app::serve` closes the others unanswered
- `src/delivery.rs` - how a finished sign-in goes back: a redirect or a form post
- `src/agent.rs` - agent mode (`--agent`): the answer in memory that every sign-in gets right
  away, its edits of the response, and the last sign-ins; `src/agent_commands.rs` - the
  `mock-sso user|error|cancel|response|status|reset` commands, a client of `/api/agent`
- `src/users.rs` - a user, its claims and SAML attributes
- `src/user_list.rs` - the users of the login page in one file (`--users`, else
  `~/.mock-sso/users/<port>.json`), served by `GET`/`PUT /api/users`, read only with `--lock`
- `src/keys.rs`, `src/der.rs`, `src/certificate.rs` - the RSA key, PEM files, and the
  self-signed X.509 certificate of the key
- `src/last_command.rs` - the options of the last start, reused by a start without options
- `src/base64.rs`, `src/json.rs`, `src/time.rs`, `src/random.rs` - small helpers
- `src/skill.rs` and `src/templates/SKILL.md` - `mock-sso skill`
- `src/settings.rs` - the `~/.mock-sso` folder
- `src/update.rs` - `mock-sso update` and the daily check for new versions
- `src/help.txt` - the help text

The login page drives every sign-in: `/oidc/authorize` and `/saml/sso` store the request and
redirect to `/login?request=<id>`. The page reads it from `GET /api/logins/<id>` and finishes it
with `POST /api/logins/<id>` (`{ user }`, `{ cancel: true }` or `{ error: { code, message } }`),
which answers
`{ redirect }` or `{ post: { action, fields } }`. With `draft: true` a user or an error answers
`{ draft }`, the response for the person to edit, and `{ response }` sends the edited draft. Scripts
and tests use the same API. In agent mode (`--agent`, see
`adr/agent-mode-answers-without-the-login-page.md`) there is no login page: the requests are
answered right away with the answer set through `/api/agent`.

## Code Style Guidelines

### Server (`src/`)

- **Dependencies**: Keep them minimal: `rsa` (signatures and keys), `sha1` (the SHA-1 certificate
  fingerprint), `flate2` (the SAML Redirect binding), `getrandom` (ids and
  tokens) and `ureq` (self-update). HTTP, JSON, base64, DER, XML and the rest are in the crate
- **Errors**: A request that cannot go back to the app redirects to `/error?message=`; an OIDC
  error that can go back is sent to the redirect URI; API errors answer `{ ok: false, message }`
- **Naming**: Rust conventions. JSON fields of the user interface API stay camelCase; OIDC fields
  follow the specifications (snake_case)
- **Formatting**: `cargo fmt`
- **Comments**: Avoid writing comments, try to write self documenting code using proper variable
  names (module doc comments are fine)

### User interface (`ui/`)

- **Framework**: imp. Never guess its API, read `imp skill <subject>` first
- **Components**: Re-use imp standard components wherever one fits. Write a component of your own
  only for what the library does not cover (the keyboard user picker)
- **Files**: Keep each component in a separate file, with a `*.skill.md` sidecar next to it
- **Style**: Follow `imp fmt` (single quotes, no semicolons)
- **Users**: the server keeps them in one file (`users` of `/api/info`, saved with
  `PUT /api/users`, refused with `--lock`). See `adr/users-in-one-file.md`

## Testing

- Unit tests live next to the code (`#[cfg(test)]`)
- `tests/api.rs` runs the compiled binary and signs in over OIDC and SAML, verifying the
  signatures (`tests/support/mod.rs` starts servers that share one signing key)
- `ui/test/` holds the unit tests and the e2e specs of the user interface
- `scripts/smoke-test.sh [base-url]` checks a running instance end to end with curl, openssl and
  python3 (and xmlsec1 when installed). Run it against a tunnel URL to check a tunnel

## Security Considerations

- mock-sso is for testing. It has no passwords and accepts any client: never present it as a real
  identity provider
- It listens on `127.0.0.1` only. A tunnel is the one way to expose it, and it prints a warning
- With `--auth` (`src/auth.rs`) a request is answered only with the secret as the first segment of
  its path, which is in the base URL, or in the cookie such a request sets; any other connection
  is closed with no answer (the handler of `src/http` returns `None`)
- It serves plain HTTP: HTTPS comes from a tunnel that serves it, never from mock-sso
- Everything mock-sso keeps is in `~/.mock-sso` (no XDG folders): the binary in `bin/`, the
  signing key and the `--auth` secret with mode `0600`, the update check, the users of each port in
  `users/`
- Codes work once and expire; PKCE is verified when the request has a challenge

## Decisions

`adr/` holds the architecture decisions. When a decision changes, replace its file.

## Landing Page

- When you add a feature or change existing behavior, update the landing page in
  `docs/index.html` as well, so it always reflects the current feature set

## Publishing

- When updating the version update `Cargo.toml` and add a `CHANGELOG.md` entry
- Every push to `main` builds binaries for Linux (musl, static), macOS (x64/arm64) and
  Android (arm64, for Termux, run in CI with the linker of Android 16) and
  publishes them as GitHub release `v<version>` (version from `Cargo.toml`). `install.sh` and
  `mock-sso update` download these release assets, so their names (`mock-sso-linux-x64`, ...)
  must not change

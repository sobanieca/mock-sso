# Architecture decisions

Each file is one accepted decision. Presence means accepted. There are no numbers and no status
field. When a decision changes, replace the file. When it is dropped, delete the file.

## Runtime

| Decision | Summary |
| --- | --- |
| [rust-binary-with-few-dependencies](rust-binary-with-few-dependencies.md) | one Rust binary; `rsa`, `sha1`, `flate2`, `getrandom`, `ureq` |
| [macos-x64-on-an-intel-runner](macos-x64-on-an-intel-runner.md) | the macOS x64 binary is built on `macos-15-intel`, not on the scarce arm64 runners |
| [signing-key-in-the-mock-sso-folder](signing-key-in-the-mock-sso-folder.md) | one RSA key and certificate, made once, kept in `~/.mock-sso` |
| [one-base-url-and-the-tunnel-flag](one-base-url-and-the-tunnel-flag.md) | every URL starts with `localhost:<port>` or the `--tunnel` URL; HTTPS comes from the tunnel |
| [a-secret-in-the-path-with-the-auth-flag](a-secret-in-the-path-with-the-auth-flag.md) | `--auth`: only `<base>/<secret>/...` or its cookie is answered, other connections are closed |
| [last-command-in-the-mock-sso-folder](last-command-in-the-mock-sso-folder.md) | a plain `mock-sso` starts with the options of the last start |

## Protocols

| Decision | Summary |
| --- | --- |
| [any-client-is-accepted](any-client-is-accepted.md) | no client registry; claims do not depend on scopes |
| [canonical-xml-by-construction](canonical-xml-by-construction.md) | SAML XML is written in exc-c14n form and signed as written |
| [no-session](no-session.md) | every sign-in shows the login page; logout only redirects |

## Sign-in

| Decision | Summary |
| --- | --- |
| [the-login-page-drives-every-sign-in](the-login-page-drives-every-sign-in.md) | requests wait for `/login`; a JSON API finishes them |
| [users-in-one-file](users-in-one-file.md) | users in the `--users` file, else `~/.mock-sso/users/<port>.json`; `--lock` makes them read only |
| [keyboard-first-login-page](keyboard-first-login-page.md) | a focused listbox; Enter signs in as the last used user |
| [responses-edited-on-the-login-page](responses-edited-on-the-login-page.md) | a draft of the response to edit; mock-sso signs what is sent |
| [agent-mode-answers-without-the-login-page](agent-mode-answers-without-the-login-page.md) | `--agent`: commands set one answer in memory; every sign-in gets it at once |

## Testing

| Decision | Summary |
| --- | --- |
| [a-smoke-test-of-a-running-instance](a-smoke-test-of-a-running-instance.md) | `scripts/smoke-test.sh` checks any running instance with openssl |

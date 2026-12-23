# mock-sso

Website: https://adam.sobaniec.com/mock-sso/

A SAML 2.0 and OpenID Connect identity provider for development, in one binary. Point your app at
it and pick who signs in on a login page: any email, any name, any attributes. No passwords, no
client registration. Or start it with `--agent` and let your coding agent pick the user, the error
or the response with commands, with no login page at all.

```bash
mock-sso                 # http://localhost:9090
```

Open `http://localhost:9090` for everything to paste into your app: the OIDC issuer and endpoints,
the SAML metadata URL, SSO URL and certificate, each with a copy button.

## Installation

`mock-sso` is a single binary for Linux and macOS (x64 and arm64) and Android (arm64, in Termux). No runtime is needed.

### Option 1: Quick Install Script (Recommended)

```bash
curl -fsSL adam.sobaniec.com/mock-sso/install.sh | bash
```

This script detects your OS and architecture and installs the binary to `~/.mock-sso/bin`, with
no `sudo` needed. If that folder is not on your `PATH`, the script asks to add it in your shell's
startup file (`~/.bashrc`, `~/.zshrc`, fish's `conf.d` or `~/.profile`). Set
`MOCK_SSO_NO_MODIFY_PATH=1` to leave the file unchanged. Run as root, the script installs to
`/usr/local/bin`.

Or install to another folder: set `INSTALL_DIR`:

```bash
curl -fsSL adam.sobaniec.com/mock-sso/install.sh | INSTALL_DIR=~/.local/bin bash
```

### Option 2: Manual Binary Installation

Download the latest binary for your operating system from the
[releases page](https://github.com/sobanieca/mock-sso/releases/latest):

**Example for Linux x64:**

```bash
curl -L -o mock-sso https://github.com/sobanieca/mock-sso/releases/latest/download/mock-sso-linux-x64
chmod +x mock-sso
sudo mv mock-sso /usr/local/bin/
```

Available binaries: `mock-sso-linux-x64`, `mock-sso-linux-arm64`, `mock-sso-macos-x64`,
`mock-sso-macos-arm64`, `mock-sso-android-arm64`

### Update

```bash
mock-sso update
```

This downloads the latest release and replaces the binary. If `mock-sso` is installed in a system
directory (like `/usr/local/bin`) run `sudo mock-sso update`. `mock-sso` checks for new versions
once a day and prints a notice when one is available (set `MOCK_SSO_NO_UPDATE_CHECK=1` to disable
it).

## Usage

```
mock-sso [options]        Start the identity provider (no options: those of the last start)
mock-sso skill [--init]   Print the instructions for AI agents, or write them as a skill
mock-sso update           Update mock-sso to the latest version

  -p, --port <port>       Port to listen on (default 9090)
  -t, --tunnel <url>      The public address of a tunnel to this port
                          (--tunnel "" for none)
      --users <file>      Keep the users in this JSON file
      --lock              The users cannot be added, edited or removed
      --auth              Answer only URLs that start with a secret, drop the rest
      --agent             Agent mode: no login page, sign-ins answered right away

mock-sso user <email> [--name <name>] [--sub <sub>] [--attr <name>=<value>]...
mock-sso error <code> [<message>]
mock-sso cancel
mock-sso response [<merge patch> | @<file> | -] [--replace <from> <to>]...
mock-sso status
mock-sso reset            Set and show the answer of agent mode (-p <port>)
```

### Local development

Start `mock-sso` and configure your app:

| OpenID Connect | Value                                                   |
| -------------- | ------------------------------------------------------- |
| Issuer         | `http://localhost:9090`                                 |
| Discovery      | `http://localhost:9090/.well-known/openid-configuration` |
| Client ID      | anything, e.g. `my-app`                                 |
| Client secret  | anything                                                |

| SAML 2.0       | Value                                        |
| -------------- | -------------------------------------------- |
| Metadata URL   | `http://localhost:9090/saml/metadata`        |
| Entity ID      | `http://localhost:9090/saml/metadata`        |
| SSO URL        | `http://localhost:9090/saml/sso`             |
| Certificate    | on the setup page and in the metadata        |

Every client ID, client secret and redirect URI is accepted. The audience of a SAML assertion is
the `Issuer` of the `AuthnRequest`, and the response goes to its `AssertionConsumerServiceURL`. A
service provider that sends no address can use `http://localhost:9090/saml/sso?acs=<acs url>` as
the SSO URL.

### Behind a tunnel

To test an app that runs on the internet, open a tunnel to the port with
[tunnelr](https://github.com/sobanieca/tunnelr) and start mock-sso with its public address:

```bash
tunnelr my-vps.example.com:20185 -p 30185:9090   # public port 30185 of the VPS -> local 9090
mock-sso -p 9090 --tunnel 1.2.3.4:30185          # 1.2.3.4 is the address of the VPS
```

The issuer, the endpoints, the metadata and the entity ID then all use that URL. An address
without a scheme, such as `--tunnel 1.2.3.4:30185`, is reached over `http://`. Anyone who reaches
the tunnel can sign in as any user, so keep it open only while you test, and protect it with
`--auth`.

### A secret URL (`--auth`)

A tunnel address such as `https://my-vps.example.com` is public and easy to guess. With `--auth`,
mock-sso answers only requests whose path starts with a secret, and closes every other connection
without a word: whoever opens the tunnel address sees nothing.

```bash
mock-sso --tunnel https://my-vps.example.com --auth
#   OIDC issuer     https://my-vps.example.com/3f9c0e…
#   SAML metadata   https://my-vps.example.com/3f9c0e…/saml/metadata
```

The secret becomes part of the base URL, so the issuer, every endpoint, the metadata and the
entity ID carry it and the app needs nothing else: discovery, the token endpoint and the JWKS that
its server calls work as they are. Open the printed `http://localhost:<port>/<secret>` (or the
tunnel one) for the setup page: it sets an HttpOnly cookie with the secret, so the pages and the
login page, which live at paths without it, work in that browser. The agent commands send the
secret themselves.

The secret is 128 random bits, made on the first `--auth` start and kept in
`~/.mock-sso/auth-secret`, so the URLs the app is configured with stay the same across restarts.
Delete the file for a new one. A secret in a URL can still leak (logs of the app, the history of
the browser): it hides mock-sso from strangers, it does not make it an identity provider to trust.

mock-sso remembers the options of the last start in `~/.mock-sso/last-command.json`: a plain
`mock-sso` starts with them again, tunnel included, and prints them. Options replace them all, and
`mock-sso --tunnel ""` starts locally on port 9090 with none. `--agent` is not remembered:
`mock-sso --agent` adds it to the options of the last start.

### HTTPS

mock-sso serves plain HTTP. When the app needs mock-sso on `https://`, use a tunnel that serves
HTTPS with a trusted certificate (such as Cloudflare Tunnel, ngrok, or a reverse proxy with a
certificate on your VPS) and pass its `https://` address:

```bash
mock-sso --tunnel https://sso.example.com
```

tunnelr forwards TCP, so a tunnelr address is `http://`.

### Users

The login page lists the users mock-sso keeps in one file: `~/.mock-sso/users/<port>.json`, or the
file given with `--users <file>`. Every browser, private window and tunnel address sees the same
list, also after a restart. The file of a port starts with two users, Jane Doe
(`jane.doe@acme.com`) and John Doe (`john.doe@acme.com`), with the standard claims only; a
`--users` file is the whole list. The user of the last sign-in comes first, then the order of the
file. With `--lock`, users cannot be added, edited or removed.

| Key          | On the login page            |
| ------------ | ---------------------------- |
| ↑ ↓          | move                         |
| Enter        | sign in as the selected user |
| 1-9          | sign in as that user         |
| E            | edit the selected user       |
| N            | add a user                   |
| X            | return an error instead      |
| R            | edit the response first      |
| Esc          | cancel the sign-in           |

A user has an email, a name, a subject (`sub`, the email by default) and attributes. Attributes
become OIDC claims and SAML attributes; a JSON array value gives several SAML values. To share a
list, keep it in a file of the project (the Users page copies its list in this format):

```json
[
  { "email": "ada@example.com", "name": "Ada Lovelace",
    "attributes": { "groups": ["admins"], "department": "R&D" } }
]
```

```bash
mock-sso --users users.json          # changes on the page are written to users.json
mock-sso --users users.json --lock   # the list stays as the file has it
```

### What is supported

- **OpenID Connect**: discovery, JWKS, authorization code with PKCE (S256, plain), implicit and
  hybrid flows, `query`, `fragment` and `form_post` response modes, refresh tokens, client
  credentials, the password grant (any password), UserInfo, introspection, revocation and
  RP-initiated logout. Tokens are RS256 JWTs. `audience=<api>` on the authorization request sets
  the `aud` of the access token, and `login_hint=<email or sub>` selects that user on the login
  page. Third-party initiated login
  (`/oidc/initiate-login?initiate_login_uri=<url>&login_hint=<email>&target_link_uri=<url>`) sends
  the browser to the login initiation endpoint of the app with `iss`.
- **SAML 2.0**: metadata, the HTTP-Redirect and HTTP-POST bindings, IdP-initiated sign-in
  (`/saml/idp-initiated?acs=<url>&audience=<entity id>&relay_state=<state>`), the email, persistent, transient and
  unspecified NameID formats, and a response and an assertion both signed with RSA-SHA256 and
  exclusive C14N.
- **Errors**: Cancel answers `access_denied` (OIDC) or the `AuthnFailed` status (SAML). Error (or
  `X`) on the login page returns the error of your choice: an OIDC `error` code with its
  `error_description`, or a SAML status (such as `RequestDenied`, or a full status URN) with its
  message. Use it to test how your app handles a failed sign-in.
- **Edited responses**: tick "Edit the response before it is sent" (or press `R`) and a sign-in
  shows its response before it goes back. SAML: the whole `Response` XML, the address it is posted
  to and the `RelayState`; mock-sso writes the XML in canonical form and signs the assertion and
  the response, or either one, or neither. OIDC: the redirect URI, the response mode and the
  parameters, with tokens shown as claims and signed on send (or a string sent as it is), and for
  a code the status and the body the token endpoint answers.

The signing key and its certificate are made on the first run and kept in `~/.mock-sso`
(`signing-key.pem`, `certificate.pem`). Delete them for a new key.

### Playground

`http://localhost:9090/playground` signs in against mock-sso as an app would, over OIDC and SAML,
and shows the tokens, the UserInfo answer and the assertion. "Start from mock-sso" and
"IdP-initiated" try the sign-ins that start at the identity provider. The setup page starts them
for your own app too: fill in its login initiation URL (OIDC) or its ACS URL (SAML).

### Testing a running instance

`scripts/smoke-test.sh [base-url]` runs every flow against a running mock-sso and verifies the
token and SAML signatures with openssl. Point it at the tunnel URL to check a tunnel end to end.
It needs `curl`, `openssl` and `python3`.

```bash
scripts/smoke-test.sh http://localhost:9090
scripts/smoke-test.sh http://1.2.3.4:30185
scripts/smoke-test.sh https://sso.example.com
scripts/smoke-test.sh https://sso.example.com/<secret>   # with --auth
```

### Agent mode

`mock-sso --agent` shows no login page and no setup page. Every sign-in (`/oidc/authorize`,
`/saml/sso`, `/saml/idp-initiated`) is answered right away with the answer that is set, so a
person asks their coding agent for a user, an error or a broken response and never deals with the
user interface. The answer lives in memory: each start begins with the first user of the users
file. `--agent` is never kept with the options of the last start, so a plain
`mock-sso` shows the login page again; `mock-sso --agent` alone starts agent mode with the other
options of the last start, such as the tunnel.

```bash
mock-sso --agent                                   # start (in the background)
mock-sso user ada@example.com --name "Ada Lovelace" --attr groups=admins --attr groups=devs
mock-sso error consent_required "Ask for consent again"   # or a SAML status: RequestDenied
mock-sso cancel                                    # access_denied / AuthnFailed
mock-sso response '{"token":{"body":{"id_token":{"exp":0}}}}'   # an expired ID token (code flow)
mock-sso response '{"token":{"body":{"id_token":{"aud":"another-app"}}}}'  # an ID token for another app
mock-sso response '{"signAssertion":false}' --replace '<saml:Audience>urn:sp</saml:Audience>' '<saml:Audience>urn:other</saml:Audience>'
mock-sso status                                    # the answer and the last sign-ins, as JSON
mock-sso reset
```

`mock-sso user <email>` starts from the user of that email in the users file. `mock-sso response` edits the response of the user or the error that is set: a JSON merge
patch (RFC 7386, `null` removes a key) on the draft that the login page edits (`{ params, token }` for OIDC, `{ xml,
signAssertion, signResponse, action, relayState }` for SAML), and `--replace` changes text of the
SAML XML in its canonical form, before mock-sso signs it. Each call replaces the edits; a new user
or error clears them. `mock-sso status` shows each sign-in with what was sent back, the SAML
response decoded. The commands talk to `http://localhost:<port>/api/agent`; `-p` picks the port,
else the one of the last start.

### AI agents

`mock-sso skill` prints how an agent configures an app, runs mock-sso in agent mode and finishes a
sign-in without a browser.
`mock-sso skill --init` writes it as a skill (`/mock-sso`) for Claude Code, Codex and Cursor.
Running it again replaces the skill files. They start with a `Generated by` line, and
`mock-sso update` rewrites them with the new version's skill and lists the files it changed: the
skill at the root of the git repository of the current folder, or (outside a repository, or when
the repository has none) the one in the home folder. Run `mock-sso skill --init` in other
repositories to update them. Delete the `Generated by`
line to keep your own changes.

## Development

```bash
cargo build-ui        # build ui/ into ui/dist (embedded into the binary)
cargo mock-sso        # run from source
cargo dev             # build the UI and run on port 9090
cargo verify          # fmt, clippy and tests
cargo smoke           # start mock-sso on a free port and run the smoke test
```

See [AGENTS.md](AGENTS.md) for the layout and [adr/](adr/README.md) for the decisions.

## Contribution

If you want to implement or request new features you are more than welcome to contribute. Please
keep in mind that this tool is supposed to be simple to use and cover the common cases of testing
single sign-on during development. Features that most users would not need day to day are likely
to be declined.

# mock-sso

Website: https://adam.sobaniec.com/mock-sso/

A SAML 2.0 and OpenID Connect identity provider for development, in one binary. Point your app at
it and pick who signs in on a login page: any email, any name, any attributes. No passwords, no
client registration.

```bash
mock-sso                 # http://localhost:9090
```

Open `http://localhost:9090` for everything to paste into your app: the OIDC issuer and endpoints,
the SAML metadata URL, SSO URL and certificate, each with a copy button.

## Installation

`mock-sso` is a single binary for Linux and macOS (x64 and arm64). No runtime is needed.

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
`mock-sso-macos-arm64`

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
mock-sso [options]        Start the identity provider
mock-sso skill [--init]   Print the instructions for AI agents, or write them as a skill
mock-sso update           Update mock-sso to the latest version

  -p, --port <port>       Port to listen on (default 9090)
  -t, --tunnel <url>      The public address of a tunnel to this port
      --ssl               Serve HTTPS with mock-sso's own certificate authority
      --users <file>      Seed users from a JSON file (can repeat)
  -u, --user <email>      Seed one user by email (can repeat)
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
without a scheme, such as `--tunnel 1.2.3.4:30185`, is reached over `http://`, or `https://` with
`--ssl`.

### HTTPS

tunnelr forwards TCP, so the app gets what mock-sso speaks. `--ssl` makes mock-sso serve HTTPS:

```bash
mock-sso -p 9090 --ssl --tunnel 1.2.3.4:30185   # https://1.2.3.4:30185
mock-sso --ssl                                  # https://localhost:9090
```

On its first `--ssl` run mock-sso makes a certificate authority and keeps it in
`~/.mock-sso/ssl-ca.pem`, with a server certificate for `localhost`, `127.0.0.1`, `::1` and the
tunnel host. Both are reused on the next runs. A new tunnel host gets a new server certificate from
the same authority, so the authority is trusted once.

Trust it on every machine that calls mock-sso: the browser, and the server of your app, which
fetches the tokens, the JWKS and the metadata. Trusting it in one place does not cover the others:
browsers on macOS and Windows and most native apps use the system store, but Chrome on Linux and
Firefox have their own, and Node.js, Java and Python requests keep their own lists.

| Where             | How                                                                                        |
| ----------------- | ------------------------------------------------------------------------------------------ |
| Linux             | `sudo cp ssl-ca.pem /usr/local/share/ca-certificates/mock-sso.crt && sudo update-ca-certificates` |
| Chrome on Linux   | `certutil -d sql:$HOME/.pki/nssdb -A -t C,, -n mock-sso -i ssl-ca.pem`                      |
| macOS             | `sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain ssl-ca.pem` |
| Windows           | `certutil -addstore -f Root ssl-ca.pem` (as administrator)                                 |
| Firefox           | Settings, Certificates, View Certificates, Authorities, Import                             |
| Node.js           | `NODE_EXTRA_CA_CERTS=ssl-ca.pem`                                                           |
| Java              | `keytool -importcert -cacerts -alias mock-sso -file ssl-ca.pem -storepass changeit -noprompt` |
| Python requests   | `REQUESTS_CA_BUNDLE=/etc/ssl/certs/ca-certificates.crt` after the Linux step               |

The setup page has an SSL tab with these commands, and `<base url>/ssl/ca.pem` serves the
authority to a machine that does not have it yet (`curl -k <base url>/ssl/ca.pem`). The key of
the authority stays in `~/.mock-sso` (mode `0600`): whoever has it can make certificates that
the machines that trust it accept, so trust it only where you test. A plain `http://` request to
an `--ssl` port is redirected to `https://`. Anyone who
reaches the tunnel can sign in as any user, so keep it open only while you test.

### Users

The login page lists the users mock-sso keeps in `~/.mock-sso/users/<port>.json`: every browser,
private window and tunnel address of a port sees the same list, also after a restart. Started with
`--users <file>`, mock-sso keeps no file and the users live in the browser (localStorage), one list
per address: each port and each tunnel. The last used user comes first. Every list starts with two
default users, Jane Doe (`jane.doe@acme.com`) and John Doe (`john.doe@acme.com`), with the standard
claims only.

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
list, seed it from a file (the Users page copies its list in this format):

```json
[
  { "email": "ada@example.com", "name": "Ada Lovelace",
    "attributes": { "groups": ["admins"], "department": "R&D" } }
]
```

```bash
mock-sso --users users.json --user alan@example.com
```

A seeded user is added to the list of a browser once, so a user you remove stays removed.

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
CURL_CA_BUNDLE=~/.mock-sso/ssl-ca.pem scripts/smoke-test.sh https://1.2.3.4:30185   # --ssl
```

### AI agents

`mock-sso skill` prints how an agent configures an app and finishes a sign-in without a browser.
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
cargo dev             # build the UI and run with a seeded user
cargo verify          # fmt, clippy and tests
cargo smoke           # start mock-sso on a free port and run the smoke test
```

See [AGENTS.md](AGENTS.md) for the layout and [adr/](adr/README.md) for the decisions.

## Contribution

If you want to implement or request new features you are more than welcome to contribute. Please
keep in mind that this tool is supposed to be simple to use and cover the common cases of testing
single sign-on during development. Features that most users would not need day to day are likely
to be declined.

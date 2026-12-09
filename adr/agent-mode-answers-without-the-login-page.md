# Agent mode answers without the login page

## Context

A person who tests sign-in with a coding agent does not want to pick users on a page: they want to
ask the agent for "an admin", "a failed sign-in" or "an expired token", click "Sign in" in their
app and land back in it. The agent runs commands, not a browser.

## Decision

**`mock-sso --agent` answers every sign-in right away with one answer, set by commands and kept in
memory. It serves no pages.**

- The answer is a user, an error (code and message), or a cancel, with optional edits of the
  response: a JSON merge patch (RFC 7386) on the draft that the login page edits, and text
  replacements in the SAML XML in canonical form, before it is signed. Edits go through the same
  `send_edited` as the login page, so signatures verify whatever the edit.
- `mock-sso user|error|cancel|response|status|reset` read and set it through `GET`, `PUT` and
  `DELETE /api/agent` on `localhost:<port>`; `-p` picks the port, else the one of the last start.
  A command is one call, so an agent needs no state of its own.
- The answer applies to every sign-in until it changes: one answer for OIDC and SAML, no queue.
- It lives in memory. A start begins with the first user of `--users`/`--user`, else Jane Doe; the
  users file of the port is neither read nor written.
- The last 20 sign-ins are kept with the request, the answer and what was sent back (the SAML
  response decoded), so the agent can check the result and find the text to replace.
- Redirects are sent as redirects; a form post (SAML HTTP-POST, OIDC `form_post`) is a page that
  posts itself. Errors that cannot go back to the app answer plain text instead of `/error`.
- `--agent` is never kept with the options of the last start: agent mode runs only when it is
  given, so a plain `mock-sso` always shows the login page. Given alone, it starts with the other
  options of the last start, so agent mode reopens the tunnel of the last start.

## Consequences

- The person never sees mock-sso; what the app got is in `mock-sso status`.
- A wrong edit (a `--replace` text that is not there, XML that does not parse) fails the sign-in
  with a message, and the record says why.
- A restart forgets the answer, by design.

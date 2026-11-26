# Responses can be edited on the login page before they are sent

## Context

An app has to cope with responses no well-behaved identity provider sends: a missing attribute, a
wrong audience, an expired assertion, an odd status, a failing token endpoint. Testing that needs
the response itself under the person's control, not only the user and the error code.

## Decision

**With "Edit the response before it is sent" ticked (`R`), picking a user or an error shows the
response for the person to edit. mock-sso signs what they send.**

- SAML: the unsigned `Response` XML, indented, with the address it is posted to and the
  `RelayState`. On send the XML is written in canonical form, the assertion and the response are
  signed as the person ticks (both by default), and an unticked one goes unsigned. Anything in the
  XML can change: the status, the NameID, the conditions, the attributes, the IDs.
- OIDC: the redirect URI, the response mode and the redirect parameters as JSON. A JWT is shown as
  its claims (an object) and signed on send; a string is sent as it is, so a broken or foreign
  token can be sent too. `at_hash` and `c_hash` are added unless the claims set them.
- OIDC with a code: the status and the JSON body of the token endpoint are edited too. The code in
  the parameters is registered with that answer, which the token endpoint gives once, after the
  usual checks of the client, the redirect URI and PKCE. A `refresh_token` string of the body works
  with the refresh token grant and issues ordinary tokens for the user.
- The draft is built by the server (`{ user|error, draft: true }`) and comes back as
  `{ response }`. The sign-in waits until a response is sent; a draft that cannot be sent (XML
  that does not parse, a redirect URI that is not absolute) is answered with a message and the
  sign-in stays open.
- Cancel is never edited.

## Consequences

- The XML of an edited response goes through a parser and a canonical writer (`src/xml.rs`), the
  one place where mock-sso canonicalizes XML it did not write itself.
- The setting is kept in the browser, so a person who tests failure cases keeps it on.

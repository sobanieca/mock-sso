# SAML XML is written in its canonical form

## Context

A SAML signature covers the Exclusive XML Canonicalization (exc-c14n) of the signed element. A
general implementation needs an XML parser and a canonicalizer, which no small crate provides.
mock-sso writes every element it signs itself.

## Decision

**mock-sso writes the response and the assertion directly in their exc-c14n form, and signs that
text.**

- Attributes are written in canonical order, every element has a start and an end tag, there is
  no whitespace between elements, and text and attribute values use the canonical escapes
  (`xml::text`, `xml::attribute`).
- A namespace is declared on the first element that uses it in each signed subtree: on
  `saml:Assertion`, on the `saml:Issuer` of the response, on each `ds:Signature`.
- The digest is the SHA-256 of the element without its signature (the enveloped-signature
  transform). The signature covers `ds:SignedInfo` with `xmlns:ds` on it, as canonicalization of
  that subtree gives it.
- Attribute values carry no `xsi:type`: a QName in an attribute value is not visibly used, so the
  `xs` prefix would need `InclusiveNamespaces`.
- The response and the assertion are both signed, which every service provider accepts.
- `AuthnRequest`s are read with a small tolerant reader: mock-sso does not verify their signatures.
- A response the person edits on the login page is the one exception: it is parsed into a tree
  (`xml::parse`), the indentation between elements is dropped, and the tree is written in exc-c14n
  form (`Node::canonical`: sorted attributes, namespaces declared where they are visibly used,
  comments dropped) before it is signed. So an edit with any attribute order, self-closing tags
  or comments still gives signatures that verify.

## Consequences

- Signatures were verified with node-saml (xml-crypto), the signatures of edited responses too;
  the smoke test checks them with openssl and, when installed, xmlsec1.
- A change to the XML of `src/saml.rs` must keep the canonical rules, or signatures break. The
  tests verify both signatures.

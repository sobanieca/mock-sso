// The AuthnRequest of the playground service provider, for the HTTP-Redirect
// binding: deflated, then base64.

import { randomHex } from '../lib/random.js'

export const PLAYGROUND_SP = 'mock-sso-playground'

const deflate = async (text) => {
  const stream = new Blob([text]).stream().pipeThrough(new CompressionStream('deflate-raw'))
  return new Uint8Array(await new Response(stream).arrayBuffer())
}

export const authnRequestUrl = async (origin, relayState) => {
  const id = `_${randomHex()}`
  const xml =
    `<samlp:AuthnRequest xmlns:samlp="urn:oasis:names:tc:SAML:2.0:protocol" xmlns:saml="urn:oasis:names:tc:SAML:2.0:assertion" ID="${id}" Version="2.0" IssueInstant="${new Date().toISOString()}" Destination="${origin}/saml/sso" AssertionConsumerServiceURL="${origin}/playground/saml" ProtocolBinding="urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST">`
    + `<saml:Issuer>${PLAYGROUND_SP}</saml:Issuer>`
    + `<samlp:NameIDPolicy Format="urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress" AllowCreate="true"/>`
    + `</samlp:AuthnRequest>`
  const bytes = await deflate(xml)
  const encoded = btoa(String.fromCharCode(...bytes))
  const query = new URLSearchParams({ SAMLRequest: encoded, RelayState: relayState })
  return `${origin}/saml/sso?${query}`
}

// The parts of a SAML response a person checks.
export const readResponse = (xml) => {
  const document = new DOMParser().parseFromString(xml, 'application/xml')
  const byName = (name) => [...document.getElementsByTagNameNS('*', name)]
  const status = byName('StatusCode')[0]?.getAttribute('Value') ?? ''
  const attributes = byName('Attribute').map((attribute) => ({
    name: attribute.getAttribute('Name'),
    values: [...attribute.getElementsByTagNameNS('*', 'AttributeValue')].map(
      (value) => value.textContent,
    ),
  }))
  return {
    status: status.split(':').at(-1),
    inResponseTo: document.documentElement.getAttribute('InResponseTo') ?? '',
    nameId: byName('NameID')[0]?.textContent ?? '',
    nameIdFormat: byName('NameID')[0]?.getAttribute('Format') ?? '',
    audience: byName('Audience')[0]?.textContent ?? '',
    signatures: byName('Signature').length,
    attributes,
  }
}

// Line breaks between elements, for reading.
export const prettyXml = (xml) => {
  let depth = 0
  return xml
    .replace(/>\s*</g, '>\n<')
    .split('\n')
    .map((line) => {
      if (line.startsWith('</')) depth -= 1
      const out = `${'  '.repeat(Math.max(depth, 0))}${line}`
      const opens = /^<[^/!?][^>]*>$/.test(line) && !line.endsWith('/>')
      if (opens && !line.includes('</')) depth += 1
      return out
    })
    .join('\n')
}

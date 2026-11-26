import { expect, test } from 'imp/test'
import { authnRequestUrl, prettyXml, readResponse } from '../src/playground/saml-request.js'

const response =
  '<samlp:Response xmlns:samlp="urn:oasis:names:tc:SAML:2.0:protocol"><samlp:Status><samlp:StatusCode Value="urn:oasis:names:tc:SAML:2.0:status:Success"></samlp:StatusCode></samlp:Status><saml:Assertion xmlns:saml="urn:oasis:names:tc:SAML:2.0:assertion"><saml:Subject><saml:NameID Format="urn:email">ada@example.com</saml:NameID></saml:Subject><saml:Conditions><saml:AudienceRestriction><saml:Audience>sp</saml:Audience></saml:AudienceRestriction></saml:Conditions><saml:AttributeStatement><saml:Attribute Name="groups"><saml:AttributeValue>a</saml:AttributeValue><saml:AttributeValue>b</saml:AttributeValue></saml:Attribute></saml:AttributeStatement></saml:Assertion></samlp:Response>'

test('reads a SAML response', () => {
  expect(readResponse(response)).toEqual({
    status: 'Success',
    inResponseTo: '',
    nameId: 'ada@example.com',
    nameIdFormat: 'urn:email',
    audience: 'sp',
    signatures: 0,
    attributes: [{ name: 'groups', values: ['a', 'b'] }],
  })
  const answer = response.replace('<samlp:Response ', '<samlp:Response InResponseTo="_r1" ')
  expect(readResponse(answer).inResponseTo).toEqual('_r1')
  expect(prettyXml('<a><b>x</b></a>')).toEqual('<a>\n  <b>x</b>\n</a>')
})

test('builds a deflated AuthnRequest', async () => {
  const url = new URL(await authnRequestUrl('http://localhost:9090', 'r1'))
  expect(url.pathname).toEqual('/saml/sso')
  expect(url.searchParams.get('RelayState')).toEqual('r1')
  const bytes = Uint8Array.from(atob(url.searchParams.get('SAMLRequest')), (c) => c.charCodeAt(0))
  const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw'))
  const xml = await new Response(stream).text()
  expect(xml).toContain('AssertionConsumerServiceURL="http://localhost:9090/playground/saml"')
  expect(xml).toContain('<saml:Issuer>mock-sso-playground</saml:Issuer>')
})

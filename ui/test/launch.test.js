import { expect, test } from 'imp/test'
import { launchUrl } from '../src/lib/launch.js'

test('puts the filled-in values in the query and leaves out empty ones', () => {
  expect(
    launchUrl('/saml/idp-initiated', {
      acs: ' https://sp.example.com/acs?a=1 ',
      audience: '',
      relay_state: undefined,
    }),
  ).toEqual('/saml/idp-initiated?acs=https%3A%2F%2Fsp.example.com%2Facs%3Fa%3D1')
})

test('gives the bare path when nothing is filled in', () => {
  expect(launchUrl('/oidc/initiate-login', { login_hint: ' ' })).toEqual('/oidc/initiate-login')
})

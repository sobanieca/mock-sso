import { appMap } from 'imp'

export const app = appMap({
  users: 'The users you sign in as, kept in this browser',
  playground: 'Try a sign-in against this server, over OpenID Connect or SAML',
  login: 'Choose who signs in',
  error: 'A sign-in that could not start',
  signedOut: 'You are signed out',
})

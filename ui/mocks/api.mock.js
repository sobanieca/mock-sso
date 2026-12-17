// The API of mock-sso for `imp start` and the e2e specs: the users file with
// one user, kept in memory, and a sign-in waiting on the login page for every
// request id.

const base = 'http://localhost:9090'

const info = {
  version: '0.1.0',
  baseUrl: base,
  port: 9090,
  tunnel: false,
  auth: false,
  oidc: {
    issuer: base,
    discovery: `${base}/.well-known/openid-configuration`,
    authorization: `${base}/oidc/authorize`,
    initiateLogin: `${base}/oidc/initiate-login`,
    token: `${base}/oidc/token`,
    userinfo: `${base}/oidc/userinfo`,
    jwks: `${base}/oidc/jwks`,
    endSession: `${base}/oidc/logout`,
    introspection: `${base}/oidc/introspect`,
    revocation: `${base}/oidc/revoke`,
    scopes: ['openid', 'profile', 'email', 'offline_access'],
    responseTypes: ['code'],
    publicKey: '-----BEGIN PUBLIC KEY-----\nMIIB\n-----END PUBLIC KEY-----\n',
    kid: 'mockKid',
  },
  saml: {
    entityId: `${base}/saml/metadata`,
    metadata: `${base}/saml/metadata`,
    sso: `${base}/saml/sso`,
    idpInitiated: `${base}/saml/idp-initiated`,
    certificate: '-----BEGIN CERTIFICATE-----\nMIIC\n-----END CERTIFICATE-----\n',
    sha256: 'AB:CD',
    sha1: 'EF:01',
    nameIdFormats: ['urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress'],
  },
}

const users = {
  file: '/home/ada/.mock-sso/users/9090.json',
  locked: false,
  users: [
    {
      email: 'ada.lovelace@example.com',
      name: 'Ada Lovelace',
      attributes: { groups: ['admins'] },
    },
  ],
  lastUsed: null,
}

export const mocks = [
  { route: 'GET /api/info', handler: () => ({ body: { ...info, users } }) },
  { route: 'GET /api/users', handler: () => ({ body: users }) },
  {
    route: 'PUT /api/users',
    handler: (request) => {
      users.users = request.body.users
      return { body: { ok: true } }
    },
  },
  {
    route: 'GET /api/logins/:id',
    handler: (request) =>
      request.params.id === 'expired'
        ? { status: 404, body: { ok: false, message: 'This sign-in has expired.' } }
        : {
            body: {
              id: request.params.id,
              protocol: 'oidc',
              app: 'shop',
              details: { clientId: 'shop' },
            },
          },
  },
  {
    route: 'POST /api/logins/:id',
    handler: (request) => {
      const { response, draft } = request.body
      if (response) {
        const params = { ...response.params, status: response.token?.status }
        const query = Object.entries(params)
          .map(([name, value]) => `${name}=${encodeURIComponent(value)}`)
          .join('&')
        return { body: { redirect: `${response.redirectUri}?${query}` } }
      }
      if (draft) {
        return {
          body: {
            draft: {
              protocol: 'oidc',
              redirectUri: '/signed-out',
              responseMode: 'query',
              params: { code: 'mock-code', state: 's1' },
              token: {
                status: 200,
                body: { access_token: { sub: request.body.user?.email }, token_type: 'Bearer' },
              },
            },
          },
        }
      }
      if (request.body.user) users.lastUsed = request.body.user.email
      return {
        body: {
          redirect: request.body.cancel
            ? '/signed-out?cancelled=1'
            : request.body.error
              ? `/signed-out?error=${encodeURIComponent(request.body.error.code)}&message=${encodeURIComponent(request.body.error.message)}`
              : `/signed-out?email=${encodeURIComponent(request.body.user.email)}&groups=${encodeURIComponent(JSON.stringify(request.body.user.attributes?.groups ?? null))}`,
        },
      }
    },
  },
]

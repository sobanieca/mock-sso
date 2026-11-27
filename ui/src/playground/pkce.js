// PKCE for the playground client (RFC 7636).

const base64Url = (bytes) =>
  btoa(String.fromCharCode(...new Uint8Array(bytes)))
    .replaceAll('+', '-')
    .replaceAll('/', '_')
    .replace(/=+$/, '')

export const randomString = () => base64Url(crypto.getRandomValues(new Uint8Array(32)))

// S256 needs crypto.subtle, which a plain http origin does not have: there
// the challenge is the verifier itself (plain).
export const challengeOf = async (verifier) =>
  crypto.subtle
    ? {
        challenge: base64Url(
          await crypto.subtle.digest('SHA-256', new TextEncoder().encode(verifier)),
        ),
        method: 'S256',
      }
    : { challenge: verifier, method: 'plain' }

// The claims of a JWT, without checking its signature.
export const decodeJwt = (token) => {
  const payload = token.split('.')[1] ?? ''
  const text = atob(payload.replaceAll('-', '+').replaceAll('_', '/'))
  return JSON.parse(new TextDecoder().decode(Uint8Array.from(text, (c) => c.charCodeAt(0))))
}

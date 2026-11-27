// Random ids that work on any origin: crypto.randomUUID and crypto.subtle
// exist only on secure origins (https or localhost), and a tunnel can be a
// plain http address.

export const randomHex = (bytes = 16) =>
  Array.from(crypto.getRandomValues(new Uint8Array(bytes)), (byte) =>
    byte.toString(16).padStart(2, '0'),
  ).join('')

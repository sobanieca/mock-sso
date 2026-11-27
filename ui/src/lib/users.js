// The users of the login page: plain data kept in localStorage, one list per
// address of mock-sso (each port and each tunnel is its own origin).

import { randomHex } from './random.js'

export const newId = () => randomHex()

// An attribute value as the person typed it: a JSON array or object stays
// JSON, anything else is text.
export const parseAttributeValue = (value) => {
  const trimmed = String(value ?? '').trim()
  if (trimmed.startsWith('[') || trimmed.startsWith('{')) {
    try {
      return JSON.parse(trimmed)
    } catch {
      return trimmed
    }
  }
  return trimmed
}

export const formatAttributeValue = (value) =>
  typeof value === 'string' ? value : JSON.stringify(value)

// `{ email, name, sub, attributes: { key: value } }` from the server or a
// seed file -> a user of the list.
export const fromSeed = (seed) => ({
  id: newId(),
  email: seed.email,
  name: seed.name ?? '',
  sub: seed.sub && seed.sub !== seed.email ? seed.sub : '',
  attributes: Object.entries(seed.attributes ?? {}).map(([name, value]) => ({
    name,
    value: formatAttributeValue(value),
  })),
  lastUsedAt: null,
})

// The user as the server reads it on a sign-in.
export const toPayload = (user) => ({
  email: user.email.trim(),
  name: user.name.trim() || undefined,
  sub: user.sub.trim() || undefined,
  attributes: Object.fromEntries(
    user.attributes
      .filter((attribute) => attribute.name.trim())
      .map((attribute) => [attribute.name.trim(), parseAttributeValue(attribute.value)]),
  ),
})

// Adds every seeded user the browser has not seen yet, once: a seeded user the
// person removed stays removed.
export const mergeSeeds = (users, seen, seeds) => {
  const fresh = seeds.filter(
    (seed) => !seen.includes(seed.email) && !users.some((user) => user.email === seed.email),
  )
  return {
    users: [...users, ...fresh.map(fromSeed)],
    seen: [...new Set([...seen, ...seeds.map((seed) => seed.email)])],
  }
}

// The last used user first, then the others by name.
export const sortUsers = (users) =>
  [...users].sort((a, b) => {
    if ((b.lastUsedAt ?? 0) !== (a.lastUsedAt ?? 0))
      return (b.lastUsedAt ?? 0) - (a.lastUsedAt ?? 0)
    return displayName(a).localeCompare(displayName(b))
  })

export const lastUsed = (users) =>
  users.reduce(
    (best, user) => (user.lastUsedAt && user.lastUsedAt > (best?.lastUsedAt ?? 0) ? user : best),
    null,
  )

// The user a login_hint names: by email (any case) or by sub.
export const hintedUser = (users, hint) => {
  const wanted = String(hint ?? '').trim()
  if (!wanted) return null
  return (
    users.find((user) => user.email.toLowerCase() === wanted.toLowerCase())
    ?? users.find((user) => user.sub === wanted)
    ?? null
  )
}

export const displayName = (user) => user.name.trim() || user.email

export const markUsed = (users, id, now = Date.now()) =>
  users.map((user) => (user.id === id ? { ...user, lastUsedAt: now } : user))

export const saveUser = (users, user) =>
  users.some((item) => item.id === user.id)
    ? users.map((item) => (item.id === user.id ? user : item))
    : [...users, user]

export const removeUser = (users, id) => users.filter((user) => user.id !== id)

export const emptyUser = () => ({
  id: newId(),
  email: '',
  name: '',
  sub: '',
  attributes: [],
  lastUsedAt: null,
})

// The list as a `--users` file.
export const toSeedFile = (users) =>
  JSON.stringify(
    users.map((user) => toPayload(user)),
    null,
    2,
  )

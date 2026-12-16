// The users of the login page: plain data, kept by the server in one file
// (`users` of /api/info, saved with PUT /api/users).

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

// `{ email, name, sub, attributes: { key: value } }` of the users file -> a
// user of the list.
export const fromFile = (user) => ({
  id: newId(),
  email: user.email,
  name: user.name ?? '',
  sub: user.sub && user.sub !== user.email ? user.sub : '',
  attributes: Object.entries(user.attributes ?? {}).map(([name, value]) => ({
    name,
    value: formatAttributeValue(value),
  })),
})

// The user as the server reads it, on a sign-in and in the users file.
export const toPayload = (user) => {
  const attributes = Object.fromEntries(
    user.attributes
      .filter((attribute) => attribute.name.trim())
      .map((attribute) => [attribute.name.trim(), parseAttributeValue(attribute.value)]),
  )
  return {
    email: user.email.trim(),
    name: user.name.trim() || undefined,
    sub: user.sub.trim() || undefined,
    attributes: Object.keys(attributes).length ? attributes : undefined,
  }
}

// The user of the last sign-in, by its email.
export const lastUsed = (users, email) =>
  (email && users.find((user) => user.email.toLowerCase() === email.toLowerCase())) || null

// The user of the last sign-in first, then the others in the order of the file.
export const sortUsers = (users, email) => {
  const recent = lastUsed(users, email)
  return recent ? [recent, ...users.filter((user) => user !== recent)] : users
}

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
})

// The list as a `--users` file.
export const toUsersFile = (users) =>
  JSON.stringify(
    users.map((user) => toPayload(user)),
    null,
    2,
  )

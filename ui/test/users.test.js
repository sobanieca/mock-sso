import { expect, test } from 'imp/test'
import {
  formatAttributeValue,
  fromSeed,
  hintedUser,
  lastUsed,
  markUsed,
  mergeSeeds,
  newId,
  parseAttributeValue,
  sortUsers,
  toPayload,
  toSeedFile,
} from '../src/lib/users.js'

const user = (email, name, extra = {}) => ({
  id: email,
  email,
  name,
  sub: '',
  attributes: [],
  lastUsedAt: null,
  ...extra,
})

test('keeps JSON arrays and objects, and text as text', () => {
  expect(parseAttributeValue('["admins","devs"]')).toEqual(['admins', 'devs'])
  expect(parseAttributeValue('{"a":1}')).toEqual({ a: 1 })
  expect(parseAttributeValue(' R&D ')).toEqual('R&D')
  expect(parseAttributeValue('[not json')).toEqual('[not json')
  expect(formatAttributeValue(['a'])).toEqual('["a"]')
  expect(formatAttributeValue('a')).toEqual('a')
})

test('turns a seed into a user and back', () => {
  const seeded = fromSeed({
    email: 'ada@example.com',
    name: 'Ada',
    sub: 'ada@example.com',
    attributes: { groups: ['admins'], level: 3 },
  })
  expect(seeded.sub).toEqual('')
  expect(seeded.attributes).toEqual([
    { name: 'groups', value: '["admins"]' },
    { name: 'level', value: '3' },
  ])
  expect(toPayload(seeded)).toEqual({
    email: 'ada@example.com',
    name: 'Ada',
    sub: undefined,
    attributes: { groups: ['admins'], level: '3' },
  })
  expect(newId()).not.toEqual(newId())
})

test('adds every seeded user once', () => {
  const seeds = [{ email: 'ada@example.com' }, { email: 'alan@example.com' }]
  const first = mergeSeeds([user('alan@example.com', 'Alan')], [], seeds)
  expect(first.users.map((item) => item.email)).toEqual(['alan@example.com', 'ada@example.com'])
  expect(first.seen).toEqual(['ada@example.com', 'alan@example.com'])
  const afterRemoval = mergeSeeds([], first.seen, seeds)
  expect(afterRemoval.users).toEqual([])
})

test('puts the last used user first', () => {
  const users = [user('b@x.io', 'Bea'), user('a@x.io', 'Ann'), user('c@x.io', 'Cy')]
  expect(sortUsers(users).map((item) => item.name)).toEqual(['Ann', 'Bea', 'Cy'])
  const used = markUsed(users, 'c@x.io', 10)
  expect(sortUsers(used).map((item) => item.name)).toEqual(['Cy', 'Ann', 'Bea'])
  expect(lastUsed(used).email).toEqual('c@x.io')
  expect(lastUsed(users)).toEqual(null)
})

test('writes a --users file', () => {
  const file = JSON.parse(toSeedFile([user('a@x.io', 'Ann', { sub: 'ann' })]))
  expect(file).toEqual([{ email: 'a@x.io', name: 'Ann', sub: 'ann', attributes: {} }])
})

test('finds the user of a login hint by email or sub', () => {
  const users = [
    user('ada@example.com', 'Ada'),
    user('alan@example.com', 'Alan', { sub: 'alan-1' }),
  ]
  expect(hintedUser(users, ' ADA@example.com ')?.name).toEqual('Ada')
  expect(hintedUser(users, 'alan-1')?.name).toEqual('Alan')
  expect(hintedUser(users, 'grace@example.com')).toEqual(null)
  expect(hintedUser(users, undefined)).toEqual(null)
})

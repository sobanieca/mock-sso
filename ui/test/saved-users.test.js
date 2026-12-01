import { expect, test } from 'imp/test'
import { savedUsers } from '../src/lib/saved-users.js'

const fakeApi = () => {
  const sent = []
  let release = []
  return {
    sent,
    releaseAll: () => {
      const waiting = release
      release = []
      for (const resolve of waiting) resolve()
    },
    put: (path, { body }) => {
      sent.push({ path, body })
      return new Promise((resolve) => release.push(resolve))
    },
  }
}

const settle = () => new Promise((resolve) => setTimeout(resolve, 0))

test('sends nothing when the list did not change', async () => {
  const api = fakeApi()
  const save = savedUsers(api, { users: [], seededEmails: [] })
  await save({ users: [], seededEmails: [] })
  expect(api.sent).toEqual([])
})

test('sends one list at a time, and then only the latest', async () => {
  const api = fakeApi()
  const save = savedUsers(api, { users: [], seededEmails: [] })
  const ada = { users: [{ email: 'ada@example.com' }], seededEmails: [] }
  const alan = { users: [{ email: 'alan@example.com' }], seededEmails: [] }
  const grace = { users: [{ email: 'grace@example.com' }], seededEmails: [] }
  const done = save(ada)
  save(alan)
  save(grace)
  expect(api.sent).toEqual([{ path: '/api/users', body: ada }])
  api.releaseAll()
  await settle()
  expect(api.sent.map((call) => call.body)).toEqual([ada, grace])
  api.releaseAll()
  await done
  save(grace)
  expect(api.sent.length).toEqual(2)
})

test('tries again on the next change after a failure', async () => {
  const sent = []
  let fail = true
  const api = {
    put: async (path, { body }) => {
      sent.push(body)
      if (fail) throw new Error('offline')
    },
  }
  const save = savedUsers(api, { users: [], seededEmails: [] })
  const ada = { users: [{ email: 'ada@example.com' }], seededEmails: [] }
  await save(ada)
  fail = false
  await save(ada)
  expect(sent).toEqual([ada, ada])
})

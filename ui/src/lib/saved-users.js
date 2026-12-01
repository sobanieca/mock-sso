// Saves the users to the server (PUT /api/users) as they change: one call
// at a time, always the latest list, and nothing when it did not change. A
// call outlives the page that made it, so a sign-in that leaves the page
// right after it still marks the last used user.

export const savedUsers = (api, initial) => {
  let stored = JSON.stringify(initial)
  let latest = stored
  let running = null
  const flush = async () => {
    while (latest !== stored) {
      const sending = latest
      try {
        await api.put('/api/users', { body: JSON.parse(sending), detached: true })
        stored = sending
      } catch {
        return
      }
    }
  }
  return (list) => {
    latest = JSON.stringify(list)
    running ??= flush().finally(() => {
      running = null
    })
    return running
  }
}

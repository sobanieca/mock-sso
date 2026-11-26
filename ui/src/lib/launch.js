// The address that starts a sign-in at mock-sso: the path with the filled-in
// values as its query, empty values left out.

export const launchUrl = (path, values) => {
  const query = new URLSearchParams()
  for (const [name, value] of Object.entries(values)) {
    const text = String(value ?? '').trim()
    if (text) query.set(name, text)
  }
  const search = query.toString()
  return search ? `${path}?${search}` : path
}

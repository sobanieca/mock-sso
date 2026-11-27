// Saves a text as a file. Unlike the clipboard, a download works on any
// origin, also a plain http tunnel.

export const downloadText = (name, text, type = 'application/json') => {
  const url = URL.createObjectURL(new Blob([text], { type }))
  const link = document.createElement('a')
  link.href = url
  link.download = name
  link.click()
  URL.revokeObjectURL(url)
}

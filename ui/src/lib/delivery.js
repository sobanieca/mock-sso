// Sends the browser back to the app the way the server asked: a redirect, or a
// form post (SAML HTTP-POST binding, OIDC form_post).

import { form, input } from 'imp/html'

// A full page load: the router would take a path of this origin, such as
// the redirect URI of the playground, as a page of the app.
export const leaveFor = (url) => location.assign(url)

export const deliver = (delivery) => {
  if (delivery.redirect) {
    location.replace(delivery.redirect)
    return
  }
  const fields = Object.entries(delivery.post.fields).map(([name, value]) =>
    input({ type: 'hidden', name, value }),
  )
  const element = form({ method: 'post', action: delivery.post.action, hidden: true }, fields)
  document.body.append(element)
  element.submit()
}

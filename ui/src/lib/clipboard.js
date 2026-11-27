// The clipboard exists only on secure origins (https or localhost), and a
// tunnel can be a plain http address: there the copy buttons are left out.

export const canCopy = () => window.isSecureContext && Boolean(navigator.clipboard)

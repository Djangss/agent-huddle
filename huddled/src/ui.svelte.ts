// Shared UI state: size preset (App sets it, Card and Chips read it; the root `data-size` drives the CSS density),
// `dictate` (a dictation tool exists: terminal mics shown) and `rec` (id of the session being recorded).
export const ui = $state({ size: "compact", dictate: false, rec: null as string | null });

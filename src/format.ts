export const amount = (n: number) =>
  n.toLocaleString('en-US', Math.abs(n) < 1 ? { maximumSignificantDigits: 2 } : { maximumFractionDigits: 1 })
export const whole = (n: number) => n.toLocaleString('en-US', { maximumFractionDigits: 0 })
/** With its sign, for what came in or went out. */
export const signed = (n: number, write = amount) => (n > 0 ? '+' : n < 0 ? '−' : '') + write(Math.abs(n))
export const day = (ms: number) => new Date(ms).toLocaleDateString('en-US', { month: 'short', day: 'numeric' })
export const time = (ms: number) =>
  new Date(ms).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' })

export function ago(ms: number, now = Date.now()) {
  const minutes = Math.floor((now - ms) / 60_000)
  if (minutes < 1) return 'just now'
  if (minutes < 60) return `${minutes} min ago`
  if (minutes < 48 * 60) return `${Math.floor(minutes / 60)} h ago`
  return `${Math.floor(minutes / 1440)} days ago`
}

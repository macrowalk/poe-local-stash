// `+ 0` turns the -0 of an empty sum into 0.
export const amount = (n: number) =>
  (n + 0).toLocaleString('en-US', Math.abs(n) < 1 ? { maximumSignificantDigits: 2 } : { maximumFractionDigits: 1 })
/** As short as it goes, for a slot of the stash tab: one decimal, or one digit when that would say 0. */
export const brief = (n: number) =>
  (n + 0).toLocaleString('en-US', Math.abs(n) < 0.1 ? { maximumSignificantDigits: 1 } : { maximumFractionDigits: 1 })
export const whole = (n: number) => (n + 0).toLocaleString('en-US', { maximumFractionDigits: 0 })
/** With its sign, for what came in or went out. What is written as 0 has none. */
export const signed = (n: number, write = amount) => {
  const text = write(Math.abs(n))
  return (text === '0' ? '' : n > 0 ? '+' : '−') + text
}
export const day = (ms: number) => new Date(ms).toLocaleDateString('en-US', { month: 'short', day: 'numeric' })
export const hour = (ms: number) => new Date(ms).toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' })
export const time = (ms: number) =>
  new Date(ms).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' })

/** How long ago, as short as it goes: now, 5m, 3h, 2d. */
export function age(ms: number, now: number) {
  const minutes = Math.floor((now - ms) / 60_000)
  if (minutes < 1) return 'now'
  if (minutes < 60) return `${minutes}m`
  if (minutes < 48 * 60) return `${Math.floor(minutes / 60)}h`
  return `${Math.floor(minutes / 1440)}d`
}

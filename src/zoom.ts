import { getCurrentWebview } from '@tauri-apps/api/webview'

const KEPT = 'zoom'

/** Ctrl with + or - makes everything larger or smaller, Ctrl+0 sets it back. The size is kept. Returns what stops it. */
export function zoomKeys() {
  let size = Number(localStorage.getItem(KEPT)) || 1
  const set = (to: number) => {
    size = Math.round(Math.min(2, Math.max(0.5, to)) * 10) / 10
    localStorage.setItem(KEPT, String(size))
    getCurrentWebview().setZoom(size).catch(console.error)
  }
  const press = (e: KeyboardEvent) => {
    if (!e.ctrlKey || e.altKey) return
    // The + key gives = without Shift.
    const to = { '+': size + 0.1, '=': size + 0.1, '-': size - 0.1, '0': 1 }[e.key]
    if (to === undefined) return
    e.preventDefault()
    set(to)
  }
  set(size)
  window.addEventListener('keydown', press)
  return () => window.removeEventListener('keydown', press)
}

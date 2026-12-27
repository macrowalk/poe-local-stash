import { useEffect, useState } from 'react'
import { getCurrentWebview } from '@tauri-apps/api/webview'

const KEPT = 'zoom'
const near = (to: number) => Math.round(Math.min(2, Math.max(0.5, to)) * 10) / 10

/** The size of everything and what changes it by a step. Ctrl with + or - does the same, Ctrl+0 sets it back. It is kept. */
export function useZoom(): [number, (by: number) => void] {
  const [size, setSize] = useState(() => near(Number(localStorage.getItem(KEPT)) || 1))
  const change = (by: number) => setSize((s) => near(s + by))
  useEffect(() => {
    localStorage.setItem(KEPT, String(size))
    getCurrentWebview().setZoom(size).catch(console.error)
  }, [size])
  useEffect(() => {
    const press = (e: KeyboardEvent) => {
      if (!e.ctrlKey || e.altKey) return
      // The + key gives = without Shift.
      const by = { '+': 0.1, '=': 0.1, '-': -0.1, '0': 0 }[e.key]
      if (by === undefined) return
      e.preventDefault()
      if (by) change(by)
      else setSize(1)
    }
    window.addEventListener('keydown', press)
    return () => window.removeEventListener('keydown', press)
  }, [])
  return [size, change]
}

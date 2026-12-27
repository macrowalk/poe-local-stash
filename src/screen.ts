import { useEffect, useLayoutEffect, useRef, useState } from 'react'

declare module 'react' {
  interface CSSProperties {
    [own: `--${string}`]: string | number | undefined
  }
}

/** One of a few choices, kept for the next start. `start` is taken when nothing is kept. */
export function useKept<T extends string>(key: string, choices: readonly T[], start = choices[0]!): [T, (to: T) => void] {
  const [chosen, setChosen] = useState(() => choices.find((c) => c === localStorage.getItem(key)) ?? start)
  return [
    chosen,
    (to) => {
      localStorage.setItem(key, to)
      setChosen(to)
    },
  ]
}

/** A number typed as a limit, or null when it is none. */
export const asLimit = (text: string | null) => (text?.trim() && Number(text) >= 0 && Number.isFinite(Number(text)) ? Number(text) : null)

/** Items worth less than this are hidden: folded in the list, with no value in the stash tab. It is kept. */
export function useLimit(): [number, (to: number) => void] {
  const [limit, setLimit] = useState(() => asLimit(localStorage.getItem('limit')) ?? 0.1)
  return [
    limit,
    (to) => {
      localStorage.setItem('limit', String(to))
      setLimit(to)
    },
  ]
}

/** The width is the one in app.css. */
const NARROW = '(max-width: 699px)'

export function useNarrow() {
  const [narrow, setNarrow] = useState(() => !!window.matchMedia?.(NARROW).matches)
  useEffect(() => {
    const width = window.matchMedia?.(NARROW)
    const change = () => setNarrow(width.matches)
    width?.addEventListener('change', change)
    return () => width?.removeEventListener('change', change)
  }, [])
  return narrow
}

/** The time now, brought up to date twice a minute and with each new reading. */
export function useNow(reading: unknown) {
  const [now, setNow] = useState(Date.now)
  useEffect(() => {
    setNow(Date.now())
    const timer = setInterval(() => setNow(Date.now()), 30_000)
    return () => clearInterval(timer)
  }, [reading])
  return now
}

/** The item pictures on the screen, the first of each item. */
function pictures() {
  const found = new Map<string, { img: HTMLElement; box: DOMRect }>()
  for (const img of document.querySelectorAll<HTMLElement>('.pane img[data-item]')) {
    const box = img.getBoundingClientRect()
    const seen = box.width > 0 && box.bottom > 0 && box.top < innerHeight
    if (seen && !found.has(img.dataset.item!)) found.set(img.dataset.item!, { img, box })
  }
  return found
}

/** Call what this returns right before a change: each item's picture then glides to its new place, and new ones fade in. */
export function useGlide() {
  const before = useRef<ReturnType<typeof pictures> | null>(null)
  useLayoutEffect(() => {
    const old = before.current
    before.current = null
    if (!old || window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) return
    for (const [item, { img, box }] of pictures()) {
      const was = old.get(item)?.box
      if (!was) {
        img.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 300 })
        continue
      }
      const x = was.x + was.width / 2 - box.x - box.width / 2
      const y = was.y + was.height / 2 - box.y - box.height / 2
      const from = `translate(${x}px, ${y}px) scale(${was.width / box.width})`
      img.animate([{ transform: from }, { transform: 'none' }], { duration: 480, easing: 'cubic-bezier(.2, .8, .2, 1)' })
    }
  })
  return () => {
    before.current = pictures()
    // A click that changes nothing draws nothing: these places must not serve a later change.
    requestAnimationFrame(() => { before.current = null })
  }
}

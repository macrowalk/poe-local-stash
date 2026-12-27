import { useState } from 'react'
import type { Place, Row, Unsure } from './api.ts'
import { amount, brief, signed, whole } from './format.ts'
import { Icon } from './Icon.tsx'

type Held = { row: Row } | { unsure: Unsure }

/** What each slot holds. Stashes saved before 1.3.0 do not say which free slot: those items take the empty ones in order. */
function filled(places: Place[], rows: Row[], unsure: Unsure[]) {
  const held: (Held | undefined)[] = places.map(() => undefined)
  const free = places.findIndex((p) => !p.name)
  const left: Held[] = []
  const put = (what: Held, name: string, slot?: number) => {
    const at = slot === undefined ? places.findIndex((p, i) => p.name === name && !held[i]) : free + slot
    if (at in held && !held[at]) held[at] = what
    else left.push(what)
  }
  for (const u of unsure) put({ unsure: u }, u.name, u.slot)
  for (const r of rows) put({ row: r }, r.item.name, r.item.slot)
  for (const what of left) {
    const at = places.findIndex((p, i) => !p.name && !held[i])
    if (at >= 0) held[at] = what
  }
  return held
}

/** Short enough for a slot; the list has the whole number. */
const short = (n: number) => (n < 10_000 ? String(n) : `${Math.floor(n / 1000)}K`)

/** The stash tab as the game lays it out, with what each stack is worth. */
export function Stash({ places, rows, unsure, unit, limit, counts, hot, point }: {
  places: Place[]
  rows: Row[]
  unsure: Unsure[]
  unit: string
  /** A stack worth less shows no value. */
  limit: number
  /** Whether each slot shows its count. */
  counts: boolean
  /** The id of the item pointed at, here or in the list. */
  hot: string
  point: (id: string) => void
}) {
  const [tip, setTip] = useState<{ id: string; x: number; y: number; under: boolean } | null>(null)
  const held = filled(places, rows, unsure)
  // The slot under the mouse can change or go without the mouse leaving it.
  const told = tip && hot === tip.id && rows.find((r) => r.item.id === tip.id)
  const left = Math.min(...places.map((p) => p.x))
  const top = Math.min(...places.map((p) => p.y))
  const width = Math.max(...places.map((p) => p.x + p.w)) - left
  const height = Math.max(...places.map((p) => p.y + p.h)) - top
  const of = (part: number, all: number) => `${(part / all) * 100}%`

  function slot(place: Place, what: Held | undefined) {
    if (!what) return <div className="slot empty" title={place.name || undefined}>{place.name && <Icon name={place.name} />}</div>
    if ('unsure' in what) {
      const { name, count } = what.unsure
      return <div className="slot unsure" title={name}>{count !== undefined && <span className="count">{short(count)}</span>}<Icon name={name} glides /><b>?</b></div>
    }
    const { row } = what
    const { id, name, stack } = row.item
    const worth = row.value === null ? '–' : row.value < limit ? '' : brief(row.value)
    return (
      <div
        className={`slot held${(row.value ?? 0) >= 1 ? ' rich' : ''}${worth ? '' : ' bare'}${hot === id ? ' hot' : ''}`}
        aria-label={name}
        role="group"
        onPointerEnter={(e) => {
          const box = e.currentTarget.getBoundingClientRect()
          const under = box.top < 90
          const middle = box.left + box.width / 2
          setTip({ id, x: Math.max(130, Math.min(innerWidth - 130, middle)), y: under ? box.bottom + 6 : box.top - 6, under })
          point(id)
        }}
        onPointerLeave={() => {
          setTip(null)
          point('')
        }}
      >
        {counts && <span className="count">{short(stack)}</span>}
        <Icon name={name} glides />
        {worth && <b>{worth}</b>}
      </div>
    )
  }

  return (
    <div className="stash">
      <div className="slots" style={{ aspectRatio: `${width} / ${height}`, '--shape': width / height }}>
        {places.map((p, i) => (
          <div
            key={i}
            className="place"
            style={{ left: of(p.x - left, width), top: of(p.y - top, height), width: of(p.w, width), height: of(p.h, height) }}
          >
            {slot(p, held[i])}
          </div>
        ))}
      </div>
      {tip && told && (
        <div className={tip.under ? 'tip under' : 'tip'} style={{ left: tip.x, top: tip.y }}>
          <b>{told.item.name}</b>
          <br />
          {told.value === null ? 'no price' : (
            <>
              <b>{amount(told.value)}</b>{' '}
              <span className="quiet">{unit}, {whole(told.item.stack)} × {amount(told.value / told.item.stack)}</span>
            </>
          )}
          {told.change !== null && told.change !== undefined && <span className="quiet">, {signed(told.change, whole)}% in 7 days</span>}
        </div>
      )}
    </div>
  )
}

import { useState, type MouseEvent } from 'react'
import type { Point } from './api.ts'
import { amount, day, time } from './format.ts'

const WIDTH = 220
const HEIGHT = 56

/** The value over time as one small line. A click picks the point under the mouse; `since` is marked. Under it: its first and last day, or the point under the mouse. */
export function Chart({ points, unit, since, pick }: {
  points: Point[]
  unit: string
  since?: number
  pick?: (at: number) => void
}) {
  const [near, setNear] = useState<number | null>(null)
  const totals = points.map((p) => p.total)
  const [low, high] = [Math.min(...totals), Math.max(...totals)]
  const [first, last] = [points[0]!, points.at(-1)!]
  const x = (at: number) => ((at - first.at) / (last.at - first.at || 1)) * WIDTH
  const y = (v: number) => HEIGHT - 4 - ((v - low) / (high - low || 1)) * (HEIGHT - 8)
  const line = points.map((p, i) => `${i ? 'L' : 'M'}${x(p.at)} ${y(p.total)}`).join('')
  const from = since === undefined ? points.length : points.findIndex((p) => p.at >= since)
  const won = from < 0 ? '' : points.slice(from).map((p, i) => `${i ? 'L' : 'M'}${x(p.at)} ${y(p.total)}`).join('')
  const shown = near === null ? null : points[near]
  function under(e: MouseEvent<SVGSVGElement>) {
    const box = e.currentTarget.getBoundingClientRect()
    const at = ((e.clientX - box.left) / box.width) * WIDTH
    const far = points.map((p) => Math.abs(x(p.at) - at))
    return far.indexOf(Math.min(...far))
  }

  return (
    <figure className="chart">
      <svg
        viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={`Value over time, now ${amount(last.total)} ${unit}`}
        onPointerLeave={() => setNear(null)}
        onPointerMove={(e) => setNear(under(e))}
        className={pick && 'picks'}
        onClick={pick && ((e) => pick(points[under(e)]!.at))}
      >
        <path className="wash" d={`${line}L${WIDTH} ${HEIGHT}L0 ${HEIGHT}Z`} />
        <path className="line" d={line} />
        {won && (
          <g className="won">
            <path className="wash" d={`${won}L${WIDTH} ${HEIGHT}L${x(points[from]!.at)} ${HEIGHT}Z`} />
            <path className="line" d={won} />
          </g>
        )}
        {since !== undefined && since >= first.at && <line className="since" x1={x(since)} x2={x(since)} y1={0} y2={HEIGHT} />}
        {shown && <line className="cross" x1={x(shown.at)} x2={x(shown.at)} y1={0} y2={HEIGHT} />}
      </svg>
      <figcaption className="quiet">
        <span>{shown ? time(shown.at) : day(first.at)}</span>
        <span className="number">
          {shown ? amount(shown.total) : day(last.at)}
        </span>
      </figcaption>
    </figure>
  )
}

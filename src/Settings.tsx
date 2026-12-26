import { useState } from 'react'
import { Notice } from './About.tsx'
import { openRepo } from './api.ts'
import { Changelog } from './Changelog.tsx'
import { Dialog } from './Dialog.tsx'

export const STYLES = ['simple', 'raised', 'bold'] as const
export type Style = (typeof STYLES)[number]
export const COLORS = ['dark', 'green'] as const
export type Color = (typeof COLORS)[number]
export const ON_OFF = ['on', 'off'] as const
export type OnOff = (typeof ON_OFF)[number]

const NAMES = { simple: 'Simple', raised: 'Raised', bold: 'Bold', dark: 'Dark', green: 'Green', on: 'On', off: 'Off' }

/** The screen in small, in a style and in the color of now. */
function Preview({ style }: { style: Style }) {
  const flat = style === 'simple'
  const round = flat ? 0 : 3
  const [ground, top, side, slot] = flat ? ['flat', 'flat', 'flat', 'part'] : ['table', 'top', 'part', 'held']
  const paint = (name: string) => `var(--${name})`
  /** Where each line of the list is, and how thick: in the bold style the first ones are larger. */
  const lines = style === 'bold' ? [[21, 9], [37, 6], [50, 5], [62, 4], [73, 4], [84, 4]] : [24, 36, 48, 60, 72, 84].map((y) => [y, 4])
  return (
    <svg viewBox="0 0 150 96" aria-hidden="true">
      <path fill={paint(ground)} d="M0 0h150v96H0z" />
      <path fill={paint(flat ? 'flat' : 'pane')} d="M96 13h54v83h-54z" />
      <path fill={paint(side)} d="M0 13h40v83H0z" />
      <path fill={paint(top)} d="M0 0h150v13H0z" />
      {flat ? <path fill="none" stroke={paint('edge')} d="M0 13.5h150M40.5 13v83M96.5 13v83" /> : (
        <g opacity=".45">
          <path d="M0 13h150v3H0zM40 16h3v80h-3zM93 16h3v80h-3z" />
        </g>
      )}
      <path fill="none" stroke={paint('chart')} strokeWidth="2" d="M5 34l10-3 10-2 10-7" />
      {[44, 55, 66, 77].map((y) => (
        <g key={y}>
          {!flat && <rect x="5" y={y + 1.5} width="30" height="7" rx={round} opacity=".5" />}
          <rect x="5" y={y} width="30" height="7" rx={round} fill={paint(flat ? 'control' : 'button')} />
        </g>
      ))}
      {[0, 1, 2, 3, 4, 5, 6, 7, 8].map((i) => (
        <rect
          key={i}
          x={48 + (i % 3) * 14}
          y={24 + Math.floor(i / 3) * 22}
          width="11"
          height="15"
          rx={round}
          fill={paint(slot)}
          stroke={flat ? paint('edge') : 'none'}
        />
      ))}
      <g fill={paint('text')} opacity=".6">
        {lines.map(([y, h]) => <path key={y} d={`M103 ${y}h${20 + h! * 1.5}v${h}h-${20 + h! * 1.5}zM${144 - h! * 1.6} ${y}H145v${h}H${144 - h! * 1.6}z`} />)}
      </g>
    </svg>
  )
}

export function Settings({ style, setStyle, color, setColor, stash, setStash, size, resize, close }: {
  style: Style
  setStyle: (style: Style) => void
  color: Color
  setColor: (color: Color) => void
  /** Whether the stash tab can be shown; off, there is only the list. */
  stash: OnOff
  setStash: (stash: OnOff) => void
  size: number
  resize: (by: number) => void
  close: () => void
}) {
  const [changes, setChanges] = useState(false)
  return (
    <>
      <Dialog title="Settings" close={close}>
        <section>
          <h3>Style</h3>
          <div className="looks">
            {STYLES.map((s) => (
              <button key={s} aria-pressed={style === s} onClick={() => setStyle(s)}>
                <Preview style={s} />
                {NAMES[s]}
              </button>
            ))}
          </div>
          <h3>Color</h3>
          <div className="looks">
            {COLORS.map((c) => (
              <button key={c} className="color" data-color={c} aria-pressed={color === c} onClick={() => setColor(c)}>
                <i />
                {NAMES[c]}
              </button>
            ))}
          </div>
        </section>
        <section className="option">
          <h3>Stash tab</h3>
          <div className="switch">
            {ON_OFF.map((s) => <button key={s} aria-pressed={stash === s} onClick={() => setStash(s)}>{NAMES[s]}</button>)}
          </div>
        </section>
        <section className="option size">
          <div>
            <h3>Size</h3>
            <span className="quiet">Also Ctrl + and Ctrl −</span>
          </div>
          <div className="switch">
            <button aria-label="Smaller" onClick={() => resize(-0.1)}>−</button>
            <span>{Math.round(size * 100)}%</span>
            <button aria-label="Larger" onClick={() => resize(0.1)}>+</button>
          </div>
        </section>
        <section className="about">
          <button onClick={() => setChanges(true)}>Changelog</button>
          <button onClick={() => void openRepo()}>GitHub</button>
          <Notice />
        </section>
      </Dialog>
      {changes && <Changelog close={() => setChanges(false)} />}
    </>
  )
}

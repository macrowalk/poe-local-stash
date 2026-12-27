import { useEffect, useState } from 'react'
import { Notice } from './About.tsx'
import { Dialog } from './Dialog.tsx'
import { asLimit } from './screen.ts'

export const STYLES = ['simple', 'raised', 'bold'] as const
export type Style = (typeof STYLES)[number]
export const COLORS = ['dark', 'green'] as const
export type Color = (typeof COLORS)[number]
export const ON_OFF = ['on', 'off'] as const
/** The same, for what is off at the start. */
export const OFF_ON = ['off', 'on'] as const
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

function Switch({ name, about, value, set }: { name: string; about: string; value: OnOff; set: (to: OnOff) => void }) {
  return (
    <section className="option">
      <div>
        <h3>{name}</h3>
        <span className="quiet">{about}</span>
      </div>
      <div className="switch" role="group" aria-label={name}>
        {ON_OFF.map((s) => <button key={s} aria-pressed={value === s} onClick={() => set(s)}>{NAMES[s]}</button>)}
      </div>
    </section>
  )
}

const HELD = ['Control', 'Alt', 'Shift', 'Meta', 'AltGraph']

/** The key pressed with what is held, as game.rs reads it. It also says which ones can be used. */
function named(e: KeyboardEvent) {
  // Windows takes a key by this number, which follows the keyboard's language; `code` does not.
  const n = e.keyCode
  const key = n >= 112 && n <= 135 ? `F${n - 111}` : (n >= 65 && n <= 90) || (n >= 48 && n <= 57) ? String.fromCharCode(n) : `Key${n}`
  return [e.metaKey && 'Win', e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', key].filter(Boolean).join('+')
}

type KeyChoice = {
  keyName: string
  /** Why the key of now cannot be used, or nothing. */
  keyProblem: string
  /** Leaves the app without a key while a new one is asked for, or the old one would read a tab. */
  letGo: () => void
  holdKey: () => void
  /** Returns why not, or nothing. */
  changeKey: (to: string) => Promise<string>
}

function ReadKey({ keyName, keyProblem, letGo, holdKey, changeKey }: KeyChoice) {
  const [asking, setAsking] = useState(false)
  const [refused, setRefused] = useState('')
  useEffect(() => {
    if (!asking) return
    let picked = false
    const stop = () => setAsking(false)
    const press = (e: KeyboardEvent) => {
      // Before the window's own keys: Escape would close Settings, and Ctrl+0 set the size.
      e.preventDefault()
      e.stopPropagation()
      if (HELD.includes(e.key)) return
      if (e.key !== 'Escape') {
        picked = true
        void changeKey(named(e)).then(setRefused)
      }
      stop()
    }
    letGo()
    window.addEventListener('keydown', press, true)
    window.addEventListener('blur', stop)
    return () => {
      window.removeEventListener('keydown', press, true)
      window.removeEventListener('blur', stop)
      if (!picked) holdKey()
    }
  }, [asking])
  const problem = !asking && (refused || keyProblem)
  return (
    <section className="option">
      <div>
        <h3>Read tab key</h3>
        <span className={problem ? 'problem' : 'quiet'}>{problem || 'Works while you are in the game'}</span>
      </div>
      <button
        aria-label={`Read tab key ${asking ? '' : keyName}`}
        aria-pressed={asking}
        onClick={() => {
          setRefused('')
          setAsking(!asking)
        }}
      >
        {asking ? 'Press a key…' : keyName}
      </button>
    </section>
  )
}

/** Each number typed is used at once; what is no limit is left out, and gone when the box is left. */
function Limit({ limit, setLimit, unit }: { limit: number; setLimit: (to: number) => void; unit: string }) {
  const [text, setText] = useState(String(limit))
  return (
    <section className="option">
      <div>
        <h3>Hide values under</h3>
        <span className="quiet">Folded in the list, no value in the stash tab</span>
      </div>
      <label className="quiet">
        <input
          type="number"
          min="0"
          step="any"
          aria-label="Hide values under"
          value={text}
          onChange={(e) => {
            setText(e.target.value)
            const to = asLimit(e.target.value)
            if (to !== null) setLimit(to)
          }}
          onBlur={() => setText(String(limit))}
        />{' '}
        {unit}
      </label>
    </section>
  )
}

export function Settings({ style, setStyle, color, setColor, stash, setStash, counts, setCounts, limit, setLimit, unit, early, setEarly, size, resize, close, ...key }: KeyChoice & {
  style: Style
  setStyle: (style: Style) => void
  color: Color
  setColor: (color: Color) => void
  /** Whether the stash tab can be shown; off, there is only the list. */
  stash: OnOff
  setStash: (stash: OnOff) => void
  /** Whether the slots of the stash tab show counts. */
  counts: OnOff
  setCounts: (counts: OnOff) => void
  limit: number
  setLimit: (limit: number) => void
  /** The currency of the limit. */
  unit: string
  /** Whether unfinished builds are offered as updates. */
  early: OnOff
  setEarly: (early: OnOff) => void
  size: number
  resize: (by: number) => void
  close: () => void
}) {
  return (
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
      <ReadKey {...key} />
      <Switch name="Show the stash tab" about="Drawn as in the game. Off leaves only the list" value={stash} set={setStash} />
      {stash === 'on' && (
        <Switch name="Counts in the stash tab" about="Off, point at an item to see its count" value={counts} set={setCounts} />
      )}
      <Limit limit={limit} setLimit={setLimit} unit={unit} />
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
      <Switch name="Early versions" about="Offers unfinished builds as updates. They can have mistakes" value={early} set={setEarly} />
      <section>
        <Notice />
      </section>
    </Dialog>
  )
}

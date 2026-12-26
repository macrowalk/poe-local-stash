import { useEffect, useRef } from 'react'
import { openRepo } from './api.ts'

export const LOOKS = ['dark', 'green'] as const
export type Look = (typeof LOOKS)[number]

const NAMES = { dark: 'Dark', green: 'Green' }
/** The window behind it all, the top, the side, the list and the line. */
const COLORS = {
  dark: ['#14161a', '#14161a', '#1b1e23', '#14161a', '#d28e05'],
  green: ['#131c18', '#27372e', '#1a2621', '#18221e', '#a8d29a'],
}

/** The screen in small, in a look's own colors. */
function Preview({ look }: { look: Look }) {
  const [back, top, side, list, line] = COLORS[look]
  return (
    <svg viewBox="0 0 180 100" aria-hidden="true">
      <path fill={back} d="M0 0h180v100H0z" />
      <path fill={top} d="M0 0h180v13H0z" />
      <path fill={side} d="M0 13h42v87H0z" />
      <path fill={list} d="M124 13h56v87h-56z" />
      <path fill="none" stroke={line} strokeWidth="2" d="M6 36l10-3 10-2 10-7" />
      <g fill={side} stroke={line} strokeOpacity=".4" strokeWidth=".6">
        {[46, 55, 64, 73].map((y) => <path key={y} d={`M5 ${y}h32v6H5z`} />)}
        {[0, 1, 2, 3, 4, 5, 6, 7, 8].map((i) => (
          <path key={i} d={`M${52 + (i % 3) * 22} ${24 + Math.floor(i / 3) * 22}h16v16h-16z`} />
        ))}
      </g>
      <g fill="#e6e3dc" opacity=".55">
        {[24, 36, 48, 60, 72, 84].map((y) => <path key={y} d={`M130 ${y}h26v3h-26zM164 ${y}h10v3h-10z`} />)}
      </g>
    </svg>
  )
}

export function Settings({ look, setLook, size, resize, version, close }: {
  look: Look
  setLook: (look: Look) => void
  size: number
  resize: (by: number) => void
  version: string
  close: () => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  useEffect(() => dialog.current!.showModal(), [])
  return (
    // The dialog itself is only hit outside its content.
    <dialog ref={dialog} aria-label="Settings" onClose={close} onClick={(e) => e.target === e.currentTarget && dialog.current!.close()}>
      <div className="settings">
        <h2>
          Settings
          <button className="plain" aria-label="Close" onClick={() => dialog.current!.close()}>×</button>
        </h2>
        <section>
          <h3>Look</h3>
          <div className="looks">
            {LOOKS.map((l) => (
              <button key={l} aria-pressed={look === l} onClick={() => setLook(l)}>
                <Preview look={l} />
                {NAMES[l]}
              </button>
            ))}
          </div>
        </section>
        <section className="size">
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
        <section className="made">
          <img src="/logo.webp" alt="" />
          <div>
            <b>PoE Local Stash</b>
            <br />
            <span className="quiet about">
              Version {version}
              <button onClick={() => void openRepo()}>GitHub</button>
            </span>
          </div>
        </section>
      </div>
    </dialog>
  )
}

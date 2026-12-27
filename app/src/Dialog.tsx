import { useEffect, useRef, type ReactNode } from 'react'

/** A window over the app. The ×, Escape and a click beside it close it. */
export function Dialog({ title, close, children }: { title: string; close: () => void; children: ReactNode }) {
  const dialog = useRef<HTMLDialogElement>(null)
  /** Whether the press began beside it: text can be marked from the inside out. */
  const beside = useRef(false)
  useEffect(() => dialog.current!.showModal(), [])
  return (
    // The dialog itself is only hit outside its content.
    <dialog
      ref={dialog}
      aria-label={title}
      onClose={close}
      onPointerDown={(e) => { beside.current = e.target === e.currentTarget }}
      onClick={(e) => beside.current && e.target === e.currentTarget && dialog.current!.close()}
    >
      <div className="inside">
        <h2>
          {title}
          <button className="plain" aria-label="Close" onClick={() => dialog.current!.close()}>×</button>
        </h2>
        {children}
      </div>
    </dialog>
  )
}

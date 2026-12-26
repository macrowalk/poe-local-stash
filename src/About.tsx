import { openRepo } from './api.ts'

/** The logo with the app's name, version and links, the only place that has them. */
export function Mark({ running, changes }: { running: string; changes: () => void }) {
  return (
    <div className="mark">
      <img src="/logo.webp" alt="" />
      <div className="quiet">
        PoE Local Stash<br />{running && `v${running}`}
        <div className="links">
          <button onClick={changes}>Changelog</button> · <button onClick={() => void openRepo()}>GitHub</button>
        </div>
      </div>
    </div>
  )
}

/** GGG wants this in a place that can be seen. */
export function Notice() {
  return <p className="quiet notice">This product isn't affiliated with or endorsed by Grinding Gear Games in any way.</p>
}

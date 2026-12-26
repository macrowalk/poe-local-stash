/** The logo with the app's name and version, the only place that has the version. */
export function Mark({ running }: { running: string }) {
  return (
    <p className="mark">
      <img src="/logo.webp" alt="" />
      <span className="quiet">PoE Local Stash<br />{running && `v${running}`}</span>
    </p>
  )
}

/** GGG wants this in a place that can be seen. */
export function Notice() {
  return <p className="quiet notice">This product isn't affiliated with or endorsed by Grinding Gear Games in any way.</p>
}

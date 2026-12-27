import text from '../CHANGELOG.md?raw'
import { Dialog } from './Dialog.tsx'

/** Each "## version (date)" of CHANGELOG.md with its "- " items, which can run over several lines. */
const VERSIONS = text.replaceAll('\r', '').split(/^## /m).slice(1).map((part) => {
  const [heading, ...rest] = part.split('\n')
  const [version, ...date] = heading!.split(' ')
  return {
    version,
    date: date.join(' ').replace(/^\(|\)$/g, ''),
    items: rest.join('\n').split(/^- /m).slice(1).map((item) => item.trim().replace(/\s+/g, ' ')),
  }
})

export function Changelog({ close }: { close: () => void }) {
  return (
    <Dialog title="Changelog" close={close}>
      {VERSIONS.map(({ version, date, items }) => (
        <section key={version} className="version">
          <h3>{version} <span className="quiet">{date}</span></h3>
          <ul>
            {items.map((item) => (
              // Every second piece stood between stars.
              <li key={item}>{item.split('*').map((piece, i) => (i % 2 ? <em key={i}>{piece}</em> : piece))}</li>
            ))}
          </ul>
        </section>
      ))}
    </Dialog>
  )
}

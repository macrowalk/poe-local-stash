import icons from './icons.json' with { type: 'json' }

const files: Record<string, string> = icons

/** The item's picture, or an empty box of the same size. */
export function Icon({ name }: { name: string }) {
  const file = files[name]
  return file ? <img className="icon" src={`/icons/${file}`} alt="" loading="lazy" /> : <span className="icon" />
}

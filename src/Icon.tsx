import icons from './icons.json' with { type: 'json' }

const files: Record<string, string> = icons

/** The item's picture, or an empty box of the same size. `glides` is for one that moves when the view changes. */
export function Icon({ name, glides = false }: { name: string; glides?: boolean }) {
  const file = files[name]
  if (!file) return <span className="icon" />
  return <img className="icon" src={`/icons/${file}`} alt="" loading="lazy" data-item={glides ? name : undefined} />
}

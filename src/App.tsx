import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { checkUpdate, fillCount, installUpdate, leagues, onReading, savedLeagues, savedView, view, type Answer, type Gain, type League, type Row, takeKey, type Unsure, type Valuation, version, type View } from './api.ts'
import { Changelog } from './Changelog.tsx'
import { Chart } from './Chart.tsx'
import { age, amount, day, hour, signed, time, whole } from './format.ts'
import { Icon } from './Icon.tsx'
import { useGlide, useKept, useLimit, useNarrow, useNow } from './screen.ts'
import { Mark, Notice } from './About.tsx'
import { COLORS, OFF_ON, ON_OFF, Settings, STYLES } from './Settings.tsx'
import { Stash } from './Stash.tsx'
import { useZoom } from './zoom.ts'

const WHY = { covered: 'covered', shortened: 'shortened', unreadable: 'not readable' }

const VIEWS = ['both', 'list', 'stash'] as const
const VIEW_NAMES = { both: 'Side by side', list: 'List', stash: 'Stash tab' }

function Name({ name, children }: { name: string; children?: ReactNode }) {
  return <span className="name"><Icon name={name} glides /><span>{name}</span>{children}</span>
}

const NONE = 'None of these'

/** Asks which item it is, how many there are, or both. An answer that leaves nothing open is saved at once. */
function UnsureRow({ unsure, worthFirst, save }: {
  unsure: Unsure
  worthFirst: boolean
  /** Tells whether it was saved. */
  save: (name: string, count: number) => Promise<boolean>
}) {
  const { choices, count } = unsure
  const [name, setName] = useState(choices ? '' : unsure.name)
  const [text, setText] = useState('')
  const [saving, setSaving] = useState(false)
  const box = useRef<HTMLInputElement>(null)
  /** Once: the row goes when the stash is shown again, which can take a while. */
  async function send(name: string, count: number) {
    if (saving) return
    setSaving(true)
    if (!(await save(name, count))) setSaving(false)
  }
  function pick(chosen: string) {
    setName(chosen)
    if (chosen === NONE) void send(unsure.name, 0)
    else if (chosen && count !== undefined) void send(chosen, count)
    else if (chosen && text && box.current!.checkValidity()) void send(chosen, Number(text))
  }
  const why = <td key="why" className="number why">{unsure.why ? WHY[unsure.why] : 'looks alike'}</td>
  return (
    <tr className="unsure">
      <td>
        {choices ? (
          <span className="name">
            <Icon name={name || unsure.name} />
            <select aria-label={`Item in ${unsure.tab}`} disabled={saving} value={name} onChange={(e) => pick(e.target.value)}>
              <option value="">Which item?</option>
              {[...choices, NONE].map((c) => <option key={c}>{c}</option>)}
            </select>
          </span>
        ) : (
          <Name name={unsure.name} />
        )}
      </td>
      {worthFirst && why}
      <td className="number">
        {count ?? (
          <form
            onSubmit={(e) => {
              e.preventDefault()
              if (text && name) void send(name, Number(text))
            }}
          >
            <input
              ref={box}
              disabled={saving}
              type="number"
              min="0"
              max="4294967295"
              step="1"
              placeholder="?"
              aria-label={`Count of ${unsure.name}`}
              value={text}
              onChange={(e) => setText(e.target.value)}
            />
          </form>
        )}
      </td>
      {!worthFirst && why}
      <td className="each" />
      <td className="week" />
      <td className="tab">{unsure.tab}</td>
    </tr>
  )
}

/** Each stash tab's part of the value and how long ago it was read, then the tabs not read yet. Clicking one that was
 * read shows only its items. */
function Tabs({ worth, now, unread, only, pick }: {
  worth: Valuation
  now: number
  unread: string[]
  only: string | null
  pick: (tab: string) => void
}) {
  const most = Math.max(...worth.tabs.map((t) => t.value), 0)
  return (
    <nav className="tabs">
      <button aria-pressed={only === ''} onClick={() => pick('')}>All items</button>
      {worth.tabs.map((t) => (
        <button
          key={t.name}
          aria-pressed={only === t.name}
          title={`Read ${time(t.at)}`}
          onClick={() => pick(only === t.name ? '' : t.name)}
        >
          <span>{t.name}</span>
          <span className="age">{age(t.at, now)}</span>
          <span className="number">{amount(t.value)}</span>
          <span className="bar" style={{ width: `${most && (t.value / most) * 100}%` }} />
        </button>
      ))}
      {unread.map((name) => (
        <div key={name} className="unread">
          <span>{name}</span>
          <span className="age">not read</span>
        </div>
      ))}
    </nav>
  )
}

/** What the total is made of, seen from an older reading. What is left over comes from tabs not compared, such as new ones. */
function Parts({ gain, total }: { gain: Gain; total: number }) {
  if (gain.before === null) return null
  const other = total - gain.before - gain.total - (gain.prices ?? 0)
  const part = (name: string, value: string) => <div><dt>{name}</dt><dd className="number">{value}</dd></div>
  return (
    <dl className="tip parts">
      <div className="quiet"><dt>Since {time(gain.since)}</dt></div>
      {part('Before', amount(gain.before))}
      {part('Gained', signed(gain.total))}
      {gain.prices !== null && part('Prices', signed(gain.prices))}
      {Math.abs(other) >= 0.05 && part(gain.prices === null ? 'Prices and other' : 'Other', signed(other))}
      {part('Now', amount(total))}
    </dl>
  )
}

/** What was gained and since when, beside the total. A click on it shows its items; one on the day picks another reading. */
function Gained({ gain, now, readings, on, show, since }: {
  gain: Gain
  now: number
  readings: number[]
  on: boolean
  show: () => void
  since: (reading: number) => void
}) {
  const text = signed(gain.total)
  const plain = text === '0'
  return (
    <span className="gained">
      <button
        className={plain ? 'number quiet' : gain.total < 0 ? 'number down' : 'number'}
        aria-label={`Gained ${text}`}
        aria-pressed={on}
        onClick={show}
      >
        {plain ? '+0' : text}
      </button>
      {/* The list lies unseen over the day, which is short; its lines have the time too. */}
      <label>
        since <span>{day(gain.since) === day(now) ? hour(gain.since) : day(gain.since)}</span>
        <select aria-label="Gained since" value={gain.since} onChange={(e) => since(Number(e.target.value))}>
          {readings.map((r) => <option key={r} value={r}>{time(r)}</option>)}
        </select>
      </label>
    </span>
  )
}

type Listed = {
  /** Whether the value comes before the count. */
  worthFirst: boolean
  /** The id of the item pointed at, here or in the stash tab. */
  hot: string
  point: (id: string) => void
}

/** With `gained`, the count and the value are what came in or went out. */
function ItemRow({ row: { item, value, change, thin }, gained, worthFirst, hot, point }: {
  row: Row
  gained: boolean
} & Listed) {
  const worth = (
    <td key="worth" className={value === null ? 'number quiet' : value < 0 ? 'number worth down' : 'number worth'}>
      {value === null ? 'no price' : gained ? signed(value) : amount(value)}
    </td>
  )
  const down = (change ?? 0) < 0 ? ' down' : ''
  return (
    <tr
      className={hot === item.id ? 'hot' : ''}
      style={{ '--much': Math.min(5.8, Math.abs(value ?? 0) ** 0.3) }}
      onPointerEnter={() => point(item.id)}
      onPointerLeave={() => point('')}
    >
      <td>
        <Name name={item.name}>
          {thin && <span className="thin" title="More than a tenth of all the trade poe.ninja saw">thin</span>}
        </Name>
      </td>
      {worthFirst && worth}
      <td className="number count">{gained ? signed(item.stack, whole) : whole(item.stack)}</td>
      {!worthFirst && worth}
      <td className="number quiet each">{value !== null && item.stack !== 0 && amount(value / item.stack)}</td>
      <td className={`number quiet week${down}`}>{change !== null && change !== undefined && `${signed(change, whole)}%`}</td>
      <td className="tab quiet">{item.tab}</td>
    </tr>
  )
}

/** The items, highest value first; those worth little are behind one line, unless there is nothing else. */
function Items({ rows, unit, limit, gained = false, children, ...listed }: {
  rows: Row[]
  unit: string
  /** What counts as little, in the unit. */
  limit: number
  gained?: boolean
  children?: ReactNode
} & Listed) {
  const [open, setOpen] = useState(false)
  const isLittle = (r: Row) => r.value !== null && Math.abs(r.value) < limit
  const little = rows.some((r) => r.value !== null && !isLittle(r)) ? rows.filter(isLittle) : []
  const main = little.length ? rows.filter((r) => !isLittle(r)) : rows
  const show = (some: Row[]) => some.map((r) => <ItemRow key={r.item.id} row={r} gained={gained} {...listed} />)
  const worth = <th key="worth" className="number">{unit[0]?.toUpperCase() + unit.slice(1)}</th>
  return (
    <div className="list">
      <table>
        <thead>
          <tr>
            <th>Item</th>
            {listed.worthFirst && worth}
            <th className="number">Count</th>
            {!listed.worthFirst && worth}
            <th className="number each">Each</th>
            <th className="number week" title="The price's change over 7 days">7 days</th>
            <th className="tab">{!gained && 'Tab'}</th>
          </tr>
        </thead>
        <tbody>
          {children}
          {show(main)}
          {little.length > 0 && (
            <tr className="fold">
              <td colSpan={6}>
                <button aria-expanded={open} onClick={() => setOpen(!open)}>
                  {little.length} {little.length === 1 ? 'item' : 'items'} under {limit} {unit}
                </button>
              </td>
            </tr>
          )}
          {open && show(little)}
        </tbody>
      </table>
    </div>
  )
}

/** Offers a newer version; looks for one at the start and each time `look` or `early` changes. A look that failed is told quietly; one that could not be put in place is not. */
function Update({ look, early }: { look: number; early: boolean }) {
  const [version, setVersion] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [unchecked, setUnchecked] = useState('')
  const [problem, setProblem] = useState('')
  useEffect(() => {
    let late = false
    checkUpdate(early).then(
      (found) => {
        if (late) return
        setVersion(found)
        setUnchecked('')
      },
      (e) => { if (!late) setUnchecked(String(e)) },
    )
    return () => { late = true }
  }, [look, early])
  async function install() {
    setBusy(true)
    setProblem('')
    try {
      await installUpdate(early)
    } catch (e) {
      setProblem(String(e))
      setBusy(false)
    }
  }
  if (unchecked && !version) return <p className="update quiet">Could not check for updates: {unchecked}</p>
  if (!version) return null
  return (
    <p className="update">
      <button disabled={busy} title="Downloads it, then restarts the app" onClick={() => void install()}>
        {busy ? `Updating to ${version}…` : `Update to ${version}`}
      </button>
      {problem && <span role="alert" className="problem">Could not update: {problem}</span>}
    </p>
  )
}

export function App() {
  const [list, setList] = useState<League[]>([])
  const [league, setLeague] = useState('')
  const [shown, setShown] = useState<View | null>(null)
  const [problem, setProblem] = useState('')
  const [key, setKey] = useState(() => localStorage.getItem('key') ?? 'F9')
  const [keyName, setKeyName] = useState(key)
  const [keyWorks, setKeyWorks] = useState(false)
  const [keyProblem, setKeyProblem] = useState('')
  const [only, setOnly] = useState('Currency')
  const [gained, setGained] = useState(false)
  const [looked, setLooked] = useState(0)
  const [running, setRunning] = useState('')
  const [settings, setSettings] = useState(false)
  const [changes, setChanges] = useState(false)
  const [hot, setHot] = useState('')
  const [parts, setParts] = useState(false)
  const [style, setStyle] = useKept('style', STYLES, 'bold')
  const [color, setColor] = useKept('color', COLORS)
  const [chosen, setChosen] = useKept('view', VIEWS)
  const [stash, setStash] = useKept('stash', ON_OFF)
  const [counts, setCounts] = useKept('counts', OFF_ON)
  const [early, setEarly] = useKept('early', OFF_ON)
  const [limit, setLimit] = useLimit()
  const [size, resize] = useZoom()
  const narrow = useNarrow()
  const glide = useGlide()
  const wanted = useRef('')
  const asked = useRef(0)
  /** Whether the league shown is more than the start's guess from the saved list. */
  const settled = useRef(false)
  /** The time the player chose to count the gain from. */
  const since = useRef<number | null>(null)

  /** The stash shows with the saved prices first, and newer ones follow, unless `savedOnly`. */
  async function show(id: string, savedOnly = false) {
    if (wanted.current !== id) {
      setShown(null)
      since.current = null
    }
    wanted.current = id
    if (!savedOnly) settled.current = true
    const turn = ++asked.current
    setLeague(id)
    setProblem('')
    try {
      const first = await savedView(id, since.current)
      if (asked.current !== turn) return
      if (first) setShown(first)
      if (savedOnly) return
      const next = await view(id, since.current)
      // An answer that comes after a newer question is dropped.
      if (asked.current === turn) setShown(next)
    } catch (e) {
      if (asked.current === turn) setProblem(String(e))
    }
  }

  const preferred = (from: League[]) => from.find((l) => l.id === localStorage.getItem('league')) ?? from[0]

  async function start() {
    setProblem('')
    try {
      const kept = await savedLeagues()
      setList(kept)
      const before = settled.current ? undefined : preferred(kept)
      // Without new prices: the new list may say that this league is over.
      if (before) await show(before.id, true)
      const found = await leagues()
      setList(found)
      // A tab read or a league picked in the meantime has already chosen a league.
      if (settled.current) return
      const next = preferred(found)
      if (next) await show(next.id)
      else setProblem('poe.ninja has no leagues right now. Try Refresh later.')
    } catch (e) {
      setProblem(String(e))
    }
  }

  /** Takes the key the app has, at the start and after another one was not taken. */
  async function holdKey(name: string) {
    try {
      const taken = await takeKey(name)
      setKeyName(taken.name)
      setKeyWorks(!taken.problem)
      setKeyProblem(taken.problem ?? '')
    } catch (e) {
      setKeyWorks(false)
      setKeyProblem(String(e))
    }
  }

  /** Changes the key and keeps it. Returns why not, and then the old key is back. */
  async function changeKey(to: string) {
    const taken = await takeKey(to).catch((e) => ({ name: '', problem: String(e) }))
    if (taken.problem) {
      await holdKey(key)
      return taken.problem
    }
    localStorage.setItem('key', to)
    setKey(to)
    setKeyName(taken.name)
    setKeyWorks(true)
    setKeyProblem('')
    return ''
  }

  /** Only a league the player picked is kept, so everyone else starts in the first of the list. */
  function choose(id: string) {
    localStorage.setItem('league', id)
    void show(id)
  }

  function refresh() {
    setLooked(looked + 1)
    if (!list.length) void start()
    if (league) void show(league)
  }

  async function fill(takenAt: number, answer: Answer) {
    try {
      await fillCount(league, takenAt, answer)
    } catch (e) {
      setProblem(String(e))
      return false
    }
    if (wanted.current === league) await show(league)
    return true
  }

  useEffect(() => {
    void holdKey(key)
    return onReading((id) => void show(id), setProblem)
  }, [])

  useEffect(() => {
    void version().then(setRunning)
  }, [])

  // Before the first drawing, so no other look shows for a moment.
  useLayoutEffect(() => {
    Object.assign(document.documentElement.dataset, { style, color })
  }, [style, color])

  useEffect(() => {
    void start()
  }, [])

  const table = shown?.prices.table
  const worth = shown?.valuation
  const now = useNow(worth)
  // The tab picked may be gone after a league change.
  const picked = worth?.tabs.some((t) => t.name === only) ? only : ''
  const rows = worth?.rows.filter((r) => !picked || r.item.tab === picked) ?? []
  const unsure = worth?.unsure.filter((u) => !picked || u.tab === picked) ?? []
  const unread = worth ? shown!.readable.filter((r) => !worth.tabs.some((t) => t.name === r)) : []
  const exalted = table?.rates.exalted
  const unknown = worth?.tabs.reduce((sum, t) => sum + t.unknown, 0) ?? 0
  const thin = worth?.rows.reduce((sum, r) => sum + (r.thin ? r.value! : 0), 0) ?? 0
  const gain = shown?.gain
  const gains = gain?.rows.map(({ name, count, ...r }) => ({ ...r, item: { id: name, name, tab: '', stack: count } })) ?? []
  const unpriced = worth?.rows.filter((r) => r.value === null).length ?? 0
  const worthFirst = style === 'bold'
  // All items and what was gained are no stash tab, so they only have the list.
  const places = gain && gained ? undefined : shown?.layouts[picked]
  const mode = stash === 'off' || (narrow && chosen === 'both') ? 'list' : chosen
  const seen = places ? mode : 'list'
  const switched = places && stash === 'on'
  const open = worth?.tabs.find((t) => t.name === picked)

  function pick(tab: string) {
    glide()
    setHot('')
    setGained(false)
    setOnly(tab)
  }

  function turn(to: (typeof VIEWS)[number]) {
    glide()
    setHot('')
    setChosen(to)
  }

  function count(from: number) {
    since.current = from
    void show(league)
  }

  const listed = { worthFirst, hot, point: setHot }
  const heading = places && open && (
    <h2>
      {open.name} <b>{amount(open.value)}</b> <span className="quiet">read {age(open.at, now)}{age(open.at, now) !== 'now' && ' ago'}</span>
    </h2>
  )
  const mark = <Mark running={running} changes={() => setChanges(true)} />
  const options = league && !list.some((l) => l.id === league) ? [...list, { id: league, name: league }] : list
  return (
    <main>
      <header>
        {keyProblem && <button className="key problem" title={keyProblem} onClick={() => setSettings(true)}><kbd>{keyName}</kbd> cannot be used</button>}
        {keyWorks && !(narrow && switched) && <span className="key" title="Reads the stash tab that is open in the game"><kbd>{keyName}</kbd> Read tab</span>}
        {switched && (
          <span className="switch">
            {VIEWS.filter((v) => !narrow || v !== 'both').map((v) => (
              <button key={v} aria-pressed={mode === v} onClick={() => turn(v)}>{VIEW_NAMES[v]}</button>
            ))}
          </span>
        )}
        <span className="quiet news">
          {shown?.prices.refreshError && <span className="problem">could not refresh: {shown.prices.refreshError}</span>}
          {Object.entries(table?.old ?? {}).map(([list, at]) => (
            <span key={list} className="problem">
              {at === null ? `no ${list} prices` : `${list} prices from ${time(at)}`}
            </span>
          ))}
          {table && <span title="Prices from poe.ninja"> Prices {time(table.fetchedAt)}</span>}
        </span>
        <select aria-label="League" value={league} onChange={(e) => choose(e.target.value)}>
          {options.map((l) => (
            <option key={l.id} value={l.id}>{l.name}</option>
          ))}
        </select>
        <button title="Refresh prices" onClick={refresh}>Refresh</button>
        <button className="gear" aria-label="Settings" title="Settings" onClick={() => setSettings(true)}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
            <path d="M4 7h9M19 7h1M4 17h1M11 17h9" />
            <circle cx="16" cy="7" r="3" />
            <circle cx="8" cy="17" r="3" />
          </svg>
        </button>
      </header>
      <Update key={early} look={looked} early={early === 'on'} />
      {problem && <p role="alert" className="problem">{problem}</p>}
      <div className="body">
        {!shown && !problem && <p className="loading quiet">Loading prices…</p>}
        {table && !worth && (
          <div className="empty">
            {mark}
            <h1>No stash read for this league yet</h1>
            <ol>
              <li>Open your stash in Path of Exile 2</li>
              <li>Click a tab, such as Currency</li>
              <li>Press <kbd>{keyName}</kbd></li>
            </ol>
            <p className="quiet">Tabs it can read: {shown.readable.join(', ')}</p>
            <p className="quiet">The game window must be 900 to 2880 pixels high, 1080p for example.</p>
            <Notice />
          </div>
        )}
        {table && worth && (
          <>
            <aside className="side">
              <div
                className={worth.total >= 10_000 || worth.total < 1 ? 'total below' : worth.total >= 1000 ? 'total long' : 'total'}
                onPointerEnter={() => setParts(true)}
                onPointerLeave={() => setParts(false)}
              >
                <Icon name="Divine Orb" />
                {amount(worth.total)}{' '}
                {(!gain || (exalted && worth.total < 1)) && (
                  <small>
                    {!gain && table.primary}
                    {exalted && worth.total < 1 && <>{!gain && <br />}{whole(worth.total * exalted)} ex</>}
                  </small>
                )}
                {gain && (
                  <Gained
                    gain={gain}
                    now={now}
                    readings={shown.readings}
                    on={gained}
                    show={() => {
                      glide()
                      setGained(!gained)
                    }}
                    since={count}
                  />
                )}
                {parts && gain && <Parts gain={gain} total={worth.total} />}
              </div>
              {shown.history.length > 1 && <Chart points={shown.history} unit={table.primary} since={gain?.since} pick={gain ? count : undefined} />}
              <Tabs
                worth={worth}
                now={now}
                unread={unread}
                only={gain && gained ? null : picked}
                pick={pick}
              />
              {worth.unsure.length > 0 && (
                <p className="problem">
                  {worth.unsure.length} {worth.unsure.length === 1 ? 'item is' : 'items are'} unsure, not in the total
                </p>
              )}
              {thin > 0 && (
                <p className="quiet" title="Stacks worth more than a tenth of all the trade poe.ninja saw in them">
                  {amount(thin)} {table.primary} is in thin markets
                </p>
              )}
              {unpriced > 0 && (
                <p className="quiet">
                  {unpriced} {unpriced === 1 ? 'item has' : 'items have'} no known price, not in the total
                </p>
              )}
              {unknown > 0 && (
                <p className="quiet">{unknown} {unknown === 1 ? 'item' : 'items'} in free slots not recognised</p>
              )}
              {!narrow && mark}
            </aside>
            <div className={seen === 'both' ? 'pane both' : 'pane'}>
              {seen !== 'list' && places && (
                <section className="tab-view">
                  {heading}
                  <Stash places={places} rows={rows} unsure={unsure} unit={table.primary} limit={limit} counts={counts === 'on'} hot={hot} point={setHot} />
                </section>
              )}
              {seen === 'list' && heading}
              {seen !== 'stash' && (gain && gained ? (
                <Items key="gained" rows={gains} unit={table.primary} limit={limit} gained {...listed}>
                  {!gains.length && <tr><td colSpan={6} className="quiet">Nothing came in or went out</td></tr>}
                </Items>
              ) : (
                <Items key={`tab ${picked}`} rows={rows} unit={table.primary} limit={limit} {...listed}>
                  {unsure.map((u) => (
                    <UnsureRow
                      key={`${worth.takenAt} ${u.tab} ${u.slot} ${u.name}`}
                      unsure={u}
                      worthFirst={worthFirst}
                      save={(name, count) => fill(worth.takenAt, { tab: u.tab, slot: u.slot, name, count })}
                    />
                  ))}
                </Items>
              ))}
            </div>
            {narrow && mark}
          </>
        )}
      </div>
      {changes && <Changelog close={() => setChanges(false)} />}
      {settings && (
        <Settings
          keyName={keyName}
          keyProblem={keyProblem}
          letGo={() => void takeKey(null)}
          holdKey={() => void holdKey(key)}
          changeKey={changeKey}
          style={style}
          setStyle={setStyle}
          color={color}
          setColor={setColor}
          stash={stash}
          setStash={(to) => {
            setHot('')
            setStash(to)
          }}
          counts={counts}
          setCounts={setCounts}
          limit={limit}
          setLimit={setLimit}
          early={early}
          setEarly={setEarly}
          unit={shown?.prices.table.primary ?? 'divine'}
          size={size}
          resize={resize}
          close={() => setSettings(false)}
        />
      )}
    </main>
  )
}

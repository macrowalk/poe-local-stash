import { useEffect, useRef, useState, type ReactNode } from 'react'
import { checkUpdate, fillCount, installUpdate, leagues, onReading, openRepo, readKey, view, type Answer, type Gain, type League, type Row, type Unsure, type Valuation, version, type View } from './api.ts'
import { Chart } from './Chart.tsx'
import { age, amount, signed, time, whole } from './format.ts'
import { Icon } from './Icon.tsx'
import { zoomKeys } from './zoom.ts'

const WHY = { covered: 'covered', shortened: 'shortened', unreadable: 'not readable' }

/** Items worth less than this, in the table's currency, are folded into one line. */
const LITTLE = 0.1

function Name({ name, children }: { name: string; children?: ReactNode }) {
  return <span className="name"><Icon name={name} /><span>{name}</span>{children}</span>
}

const NONE = 'None of these'

/** Asks which item it is, how many there are, or both. An answer that leaves nothing open is saved at once. */
function UnsureRow({ unsure, save }: { unsure: Unsure; save: (name: string, count: number) => void }) {
  const { choices, count } = unsure
  const [name, setName] = useState(choices ? '' : unsure.name)
  const [text, setText] = useState('')
  function pick(chosen: string) {
    setName(chosen)
    if (chosen === NONE) save(unsure.name, 0)
    else if (chosen && count !== undefined) save(chosen, count)
  }
  return (
    <tr className="unsure">
      <td>
        {choices ? (
          <span className="name">
            <Icon name={name || unsure.name} />
            <select aria-label={`Item in ${unsure.tab}`} value={name} onChange={(e) => pick(e.target.value)}>
              <option value="">Which item?</option>
              {[...choices, NONE].map((c) => <option key={c}>{c}</option>)}
            </select>
          </span>
        ) : (
          <Name name={unsure.name} />
        )}
      </td>
      <td className="number">
        {count ?? (
          <form
            onSubmit={(e) => {
              e.preventDefault()
              if (text && name) save(name, Number(text))
            }}
          >
            <input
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
      <td colSpan={2} className="number">{unsure.why ? WHY[unsure.why] : 'looks alike'}</td>
      <td className="week" />
      <td className="tab">{unsure.tab}</td>
    </tr>
  )
}

/** Each stash tab's part of the value and how long ago it was read, then the tabs not read yet. Clicking one that was
 * read shows only its items. */
function Tabs({ worth, unread, only, pick }: {
  worth: Valuation
  unread: string[]
  only: string | null
  pick: (tab: string) => void
}) {
  const [now, setNow] = useState(Date.now)
  useEffect(() => {
    setNow(Date.now())
    const timer = setInterval(() => setNow(Date.now()), 30_000)
    return () => clearInterval(timer)
  }, [worth])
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

/** What was gained and since when. A click shows its items; the list of older readings changes what it is compared with. */
function Gained({ gain, readings, on, show, since }: {
  gain: Gain
  readings: number[]
  on: boolean
  show: () => void
  since: (reading: number) => void
}) {
  return (
    <div className="gained tabs">
      <button aria-pressed={on} onClick={show} title="Items that came in and went out, at the prices of now">
        <span>Gained</span> <span className="number">{signed(gain.total)}</span>
      </button>
      <label className="quiet">
        since{' '}
        <select aria-label="Gained since" value={gain.since} onChange={(e) => since(Number(e.target.value))}>
          {readings.map((r) => <option key={r} value={r}>{time(r)}</option>)}
        </select>
      </label>
    </div>
  )
}

/** With `gained`, the count and the value are what came in or went out. */
function ItemRow({ row: { item, value, change, thin }, gained }: { row: Row; gained: boolean }) {
  return (
    <tr>
      <td>
        <Name name={item.name}>
          {thin && <span className="thin" title="More than a tenth of all the trade poe.ninja saw">thin</span>}
        </Name>
      </td>
      <td className="number">{gained ? signed(item.stack, whole) : whole(item.stack)}</td>
      <td className={value === null ? 'number quiet' : 'number worth'}>
        {value === null ? 'no price' : gained ? signed(value) : amount(value)}
      </td>
      <td className="number quiet">{value !== null && item.stack !== 0 && amount(value / item.stack)}</td>
      <td className="number quiet week">{change !== null && change !== undefined && `${signed(change, whole)}%`}</td>
      <td className="tab quiet">{item.tab}</td>
    </tr>
  )
}

/** The items, highest value first; those worth little are behind one line, unless there is nothing else. */
function Items({ rows, unit, gained = false, children }: { rows: Row[]; unit: string; gained?: boolean; children?: ReactNode }) {
  const [open, setOpen] = useState(false)
  const isLittle = (r: Row) => r.value !== null && Math.abs(r.value) < LITTLE
  const little = rows.some((r) => r.value !== null && !isLittle(r)) ? rows.filter(isLittle) : []
  const main = little.length ? rows.filter((r) => !isLittle(r)) : rows
  const show = (some: Row[]) => some.map((r) => <ItemRow key={r.item.id} row={r} gained={gained} />)
  return (
    <div className="list">
      <table>
        <thead>
          <tr>
            <th>Item</th>
            <th className="number">Count</th>
            <th className="number">{unit[0]?.toUpperCase() + unit.slice(1)}</th>
            <th className="number">Each</th>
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
                  {little.length} {little.length === 1 ? 'item' : 'items'} under {LITTLE} {unit}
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

/** Offers a newer version; looks for one at the start and each time `look` changes. A look that failed is told quietly; one that could not be put in place is not. */
function Update({ look }: { look: number }) {
  const [version, setVersion] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [unchecked, setUnchecked] = useState('')
  const [problem, setProblem] = useState('')
  useEffect(() => {
    checkUpdate().then(
      (found) => {
        setVersion(found)
        setUnchecked('')
      },
      (e) => setUnchecked(String(e)),
    )
  }, [look])
  async function install() {
    setBusy(true)
    setProblem('')
    try {
      await installUpdate()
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

function Footer() {
  const [running, setRunning] = useState('')
  useEffect(() => {
    void version().then(setRunning)
  }, [])
  return (
    <footer>
      <span>This product isn't affiliated with or endorsed by Grinding Gear Games in any way.</span>
      <span className="about">
        {running && <span>v{running}</span>}
        <button onClick={() => void openRepo()}>GitHub</button>
      </span>
    </footer>
  )
}

export function App() {
  const [list, setList] = useState<League[]>([])
  const [league, setLeague] = useState('')
  const [shown, setShown] = useState<View | null>(null)
  const [problem, setProblem] = useState('')
  const [key, setKey] = useState('')
  const [keyProblem, setKeyProblem] = useState('')
  const [only, setOnly] = useState('')
  const [gained, setGained] = useState(false)
  const [look, setLook] = useState(0)
  const wanted = useRef('')
  const asked = useRef(0)
  /** The reading the player chose to count the gain from. */
  const since = useRef<number | null>(null)

  async function show(id: string) {
    if (wanted.current !== id) {
      setShown(null)
      since.current = null
    }
    wanted.current = id
    const turn = ++asked.current
    setLeague(id)
    setProblem('')
    try {
      const next = await view(id, since.current)
      // An answer that comes after a newer question is dropped.
      if (asked.current === turn) setShown(next)
    } catch (e) {
      if (asked.current === turn) setProblem(String(e))
    }
  }

  async function start() {
    setProblem('')
    try {
      const found = await leagues()
      setList(found)
      // A tab read in the meantime has already chosen a league.
      if (found[0] && !wanted.current) await show(found[0].id)
    } catch (e) {
      setProblem(String(e))
    }
  }

  function refresh() {
    setLook(look + 1)
    if (!list.length) void start()
    if (league) void show(league)
  }

  async function fill(takenAt: number, answer: Answer) {
    try {
      await fillCount(league, takenAt, answer)
      if (wanted.current === league) await show(league)
    } catch (e) {
      setProblem(String(e))
    }
  }

  useEffect(() => {
    readKey().then(setKey, (e) => setKeyProblem(String(e)))
    return onReading((id) => void show(id), setProblem)
  }, [])

  useEffect(zoomKeys, [])

  useEffect(() => {
    void start()
  }, [])

  const table = shown?.prices.table
  const worth = shown?.valuation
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
  const options = league && !list.some((l) => l.id === league) ? [...list, { id: league, name: league }] : list
  return (
    <main>
      <header>
        {key && <span title="Reads the stash tab that is open in the game"><kbd>{key}</kbd> Read tab</span>}
        <span className="quiet">
          {shown?.prices.refreshError && <span className="problem">could not refresh: {shown.prices.refreshError}</span>}
          {Object.entries(table?.old ?? {}).map(([list, at]) => (
            <span key={list} className="problem">
              {at === null ? `no ${list} prices` : `${list} prices from ${time(at)}`}
            </span>
          ))}
          {table && <span title="Prices from poe.ninja"> Prices {time(table.fetchedAt)}</span>}
        </span>
        <select aria-label="League" value={league} onChange={(e) => void show(e.target.value)}>
          {options.map((l) => (
            <option key={l.id} value={l.id}>{l.name}</option>
          ))}
        </select>
        <button title="Refresh prices" onClick={refresh}>Refresh</button>
      </header>
      <Update look={look} />
      {keyProblem && <p className="problem">{keyProblem}</p>}
      {problem && <p role="alert" className="problem">{problem}</p>}
      <div className="body">
        {table && !worth && (
          <div className="empty">
            <h1>No stash read for this league yet</h1>
            <ol>
              <li>Open your stash in Path of Exile 2</li>
              <li>Click a tab, such as Currency</li>
              <li>Press <kbd>{key || 'F9'}</kbd></li>
            </ol>
            <p className="quiet">Tabs it can read: {shown.readable.join(', ')}</p>
            <p className="quiet">Made for the game at 1440 pixels high. Other sizes, 1080p too, are new: check the counts.</p>
          </div>
        )}
        {table && worth && (
          <>
            <aside className="side">
              <p className="total">
                <Icon name="Divine Orb" />
                {amount(worth.total)}{' '}
                <small>
                  {table.primary}
                  {exalted && <><br />{Math.round(worth.total * exalted).toLocaleString('en-US')} ex</>}
                </small>
              </p>
              {shown.history.length > 1 && <Chart points={shown.history} unit={table.primary} />}
              {gain && (
                <Gained
                  gain={gain}
                  readings={shown.readings}
                  on={gained}
                  show={() => setGained(!gained)}
                  since={(reading) => {
                    since.current = reading
                    void show(league)
                  }}
                />
              )}
              <Tabs
                worth={worth}
                unread={unread}
                only={gain && gained ? null : picked}
                pick={(tab) => {
                  setGained(false)
                  setOnly(tab)
                }}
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
            </aside>
            {gain && gained ? <Items key="gained" rows={gains} unit={table.primary} gained /> : <Items key={`tab ${picked}`} rows={rows} unit={table.primary}>
              {unsure.map((u) => (
                <UnsureRow
                  key={`${worth.takenAt} ${u.tab} ${u.slot} ${u.name}`}
                  unsure={u}
                  save={(name, count) => void fill(worth.takenAt, { tab: u.tab, slot: u.slot, name, count })}
                />
              ))}
            </Items>}
          </>
        )}
      </div>
      <Footer />
    </main>
  )
}

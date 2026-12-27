import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { emit } from '@tauri-apps/api/event'
import { clearMocks, mockIPC, mockWindows } from '@tauri-apps/api/mocks'
import { afterEach, expect, test, vi } from 'vitest'
import { App } from './App.tsx'
import { amount, signed, whole } from './format.ts'

// jsdom draws nothing, so it leaves these out.
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) { this.open = true }
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) { this.dispatchEvent(new Event('close')) }

afterEach(async () => {
  cleanup()
  vi.unstubAllGlobals()
  // Listeners are stopped a moment after the screen goes away.
  await new Promise((done) => setTimeout(done))
  clearMocks()
  localStorage.clear()
})

const prices = { table: { league: 'Standard', fetchedAt: 0, primary: 'divine', rates: {}, old: {} }, refreshError: null }

type Answers = Record<string, (args: unknown) => unknown>

function core(view: unknown, more: Answers = {}) {
  const answers: Answers = {
    leagues: () => [{ id: 'Standard', name: 'Standard' }],
    saved_leagues: () => [],
    view: () => view,
    take_key: (args) => ({ name: (args as { key: string | null }).key ?? '', problem: null }),
    check_update: () => null,
    version: () => '1.0.1',
    ...more,
  }
  mockWindows('main')
  mockIPC(
    (cmd, args) => {
      const answer = answers[cmd]
      if (!answer) throw new Error(cmd)
      return answer(args)
    },
    { shouldMockEvents: true },
  )
  // The mock leaves this one out, and stopping a listener calls it.
  Object.assign(window, { __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener() {} } })
}

const box = { x: 0, y: 0, w: 75, h: 75 }
const LAYOUTS = {
  Currency: [{ ...box, name: 'Divine Orb' }, { ...box, name: 'Chaos Orb', x: 80 }, ...[160, 240, 320].map((x) => ({ ...box, name: '', x }))],
  Ritual: [{ ...box, name: 'Omen of Light' }],
}

const divines = (stack: number, unsure: unknown[] = []) => ({
  prices,
  history: [],
  readable: ['Currency', 'Ritual'],
  layouts: LAYOUTS,
  valuation: {
    takenAt: 7,
    total: stack,
    tabs: [{ name: 'Currency', value: stack, at: 7, unknown: 0 }],
    rows: [{ item: { id: 'a', name: 'Divine Orb', tab: 'Currency', stack }, value: stack }],
    unsure,
  },
})

/** Waits for the total to start with this text. */
const total = (text: string) =>
  screen.findByText((_, el) => !!el?.classList.contains('total') && el.textContent!.startsWith(text))

test('shows the total and marks an item with no price', async () => {
  core({
    prices,
    history: [],
    readable: [],
    layouts: {},
    valuation: {
      takenAt: 0,
      total: 3.5,
      tabs: [],
      rows: [
        { item: { id: 'a', name: 'Divine Orb', tab: 'Currency', stack: 3 }, value: 3.5 },
        { item: { id: 'b', name: 'Example Ring', tab: 'Gear', stack: 1 }, value: null },
      ],
      unsure: [],
    },
  })
  render(<App />)
  expect(await total('3.5 divine')).toBeTruthy()
  expect(screen.getByText('no price')).toBeTruthy()
  expect(screen.getByText(/1 item has no known price/)).toBeTruthy()
})

test('says so when prices are old because a refresh failed', async () => {
  core({ prices: { ...prices, refreshError: 'no network' }, valuation: null, history: [], readable: [], layouts: {} })
  render(<App />)
  expect(await screen.findByText(/could not refresh: no network/)).toBeTruthy()
  expect(screen.getByText('No stash read for this league yet')).toBeTruthy()
})

test('a reading made with the key shows by itself, and a failed one keeps the stash and says why', async () => {
  let held = divines(3)
  core(null, { view: () => held })
  render(<App />)
  expect(await total('3 divine')).toBeTruthy()
  held = divines(336)
  await act(() => emit('stash-read', 'Standard'))
  expect(await total('336 divine')).toBeTruthy()
  await act(() => emit('read-failed', 'this does not look like the Currency tab'))
  expect((await screen.findByRole('alert')).textContent).toMatch(/Currency tab/)
  expect(await total('336 divine')).toBeTruthy()
})

test('a reading shows at once with the saved prices, and new prices follow', async () => {
  let come = (_: unknown) => {}
  let started = false
  core(null, {
    view: (args) => {
      if ((args as { saved: boolean }).saved) return divines(5)
      if (!started) {
        started = true
        return divines(3)
      }
      return new Promise((done) => { come = done })
    },
  })
  render(<App />)
  expect(await total('3 divine')).toBeTruthy()
  await act(() => emit('stash-read', 'Standard'))
  expect(await total('5 divine')).toBeTruthy()
  await act(async () => come(divines(6)))
  expect(await total('6 divine')).toBeTruthy()
})

/** A start with saved leagues and prices, whose new ones come when told. */
function savedStart(savedLeagues: string[]) {
  const named = (ids: string[]) => ids.map((id) => ({ id, name: id }))
  const asked: string[] = []
  let come = (_: unknown) => {}
  core(null, {
    saved_leagues: () => named(savedLeagues),
    leagues: () => new Promise((done) => { come = done }),
    view: (args) => {
      const { league, saved } = args as { league: string; saved: boolean }
      if (!saved) asked.push(league)
      return divines({ Old: 3, New: 5, Other: 7 }[league]! + (saved ? 0 : 10))
    },
  })
  render(<App />)
  return { asked, leagues: (...ids: string[]) => act(async () => come(named(ids))) }
}

test('the app opens with the saved stash and prices, and new ones follow', async () => {
  const { asked, leagues } = savedStart(['Old', 'Other'])
  expect(await total('3 divine')).toBeTruthy()
  expect(asked).toEqual([])
  await leagues('Old', 'Other')
  expect(await total('13 divine')).toBeTruthy()
})

test('a new league that comes after the saved ones is shown, and the old one is not asked for prices', async () => {
  const { asked, leagues } = savedStart(['Old'])
  expect(await total('3 divine')).toBeTruthy()
  await leagues('New')
  expect(await total('15 divine')).toBeTruthy()
  expect(asked).toEqual(['New'])
})

test('a league picked while the new list is on its way stays', async () => {
  const { leagues } = savedStart(['Old', 'Other'])
  expect(await total('3 divine')).toBeTruthy()
  fireEvent.change(screen.getByLabelText('League'), { target: { value: 'Other' } })
  expect(await total('17 divine')).toBeTruthy()
  await leagues('New', 'Other')
  expect(await total('17 divine')).toBeTruthy()
})

test('another league shows at once with its saved prices', async () => {
  core(null, {
    leagues: () => ['Old', 'Other'].map((id) => ({ id, name: id })),
    view: (args) => {
      const { league, saved } = args as { league: string; saved: boolean }
      if (league === 'Old') return divines(3)
      return saved ? divines(7) : new Promise(() => {})
    },
  })
  render(<App />)
  expect(await total('3 divine')).toBeTruthy()
  fireEvent.change(screen.getByLabelText('League'), { target: { value: 'Other' } })
  expect(await total('7 divine')).toBeTruthy()
})

test('a reading in a league with no saved prices waits for them', async () => {
  core(null, { view: (args) => ((args as { saved: boolean }).saved ? null : divines(4)), leagues: () => [] })
  render(<App />)
  await screen.findByText(/no leagues right now/)
  await act(() => emit('stash-read', 'Standard'))
  expect(await total('4 divine')).toBeTruthy()
})

test('an unsure count is asked for and saved', async () => {
  let held = divines(3, [{ name: 'Chaos Orb', tab: 'Currency', why: 'shortened' }])
  let saved: unknown
  core(null, {
    view: () => held,
    fill_count: (args) => {
      saved = args
      held = divines(4)
    },
  })
  render(<App />)
  const box = await screen.findByLabelText('Count of Chaos Orb')
  expect(screen.getByText(/1 item is unsure/)).toBeTruthy()
  fireEvent.change(box, { target: { value: '34090' } })
  fireEvent.submit(box)
  expect(await total('4 divine')).toBeTruthy()
  expect(saved).toEqual({ league: 'Standard', takenAt: 7, answer: { tab: 'Currency', name: 'Chaos Orb', count: 34090 } })
  expect(screen.queryByLabelText('Count of Chaos Orb')).toBeNull()
})

test('an unsure count is saved once, however often Enter is pressed, and can be tried again when that failed', async () => {
  let answer: (value?: unknown) => void = () => {}
  let refuse: (why: string) => void = () => {}
  let asked = 0
  core(divines(3, [{ name: 'Chaos Orb', tab: 'Currency', why: 'shortened' }]), {
    fill_count: () => {
      asked++
      return new Promise((done, fail) => [answer, refuse] = [done, fail])
    },
  })
  render(<App />)
  const box = await screen.findByLabelText<HTMLInputElement>('Count of Chaos Orb')
  fireEvent.change(box, { target: { value: '5' } })
  fireEvent.submit(box)
  fireEvent.submit(box)
  expect(asked).toBe(1)
  await act(async () => refuse('no room on the disk'))
  expect((await screen.findByRole('alert')).textContent).toMatch(/no room/)
  fireEvent.submit(box)
  expect(asked).toBe(2)
  await act(async () => answer())
})

test('a count typed before the item is picked is saved with the pick, unless it is no whole number', async () => {
  const saved: unknown[] = []
  const unsure = { name: 'Exalted Orb', tab: 'Currency', slot: 4, choices: ['Exalted Orb', 'Greater Exalted Orb'], why: 'unreadable' }
  core(divines(3, [unsure]), { fill_count: (args) => void saved.push((args as { answer: unknown }).answer) })
  render(<App />)
  const box = await screen.findByLabelText('Count of Exalted Orb')
  const pick = (name: string) => act(async () => fireEvent.change(screen.getByLabelText('Item in Currency'), { target: { value: name } }))
  fireEvent.change(box, { target: { value: '1.5' } })
  await pick('Exalted Orb')
  expect(saved).toEqual([])
  fireEvent.change(box, { target: { value: '5' } })
  await pick('Greater Exalted Orb')
  expect(saved).toEqual([{ tab: 'Currency', slot: 4, name: 'Greater Exalted Orb', count: 5 }])
})

test('what is told of a slot goes when its item does', async () => {
  let held = divines(3)
  core(null, { view: () => held })
  render(<App />)
  fireEvent.pointerEnter(await screen.findByRole('group', { name: 'Divine Orb' }))
  expect(document.querySelector('.tip')!.textContent).toMatch(/3 × 1/)
  held = divines(5)
  await act(() => emit('stash-read', 'Standard'))
  expect(document.querySelector('.tip')!.textContent).toMatch(/5 × 1/)
  held = { ...divines(0), valuation: { ...divines(0).valuation, rows: [] } }
  await act(() => emit('stash-read', 'Standard'))
  expect(document.querySelector('.tip')).toBeNull()
})

test('a press that began inside a window does not close it, one beside it does', async () => {
  core(divines(3))
  render(<App />)
  await total('3 divine')
  fireEvent.click(screen.getByRole('button', { name: 'Settings' }))
  const dialog = screen.getByRole('dialog')
  fireEvent.pointerDown(within(dialog).getByRole('heading', { name: /Settings/ }))
  fireEvent.click(dialog)
  expect(screen.queryByRole('dialog')).toBeTruthy()
  fireEvent.pointerDown(dialog)
  fireEvent.click(dialog)
  expect(screen.queryByRole('dialog')).toBeNull()
})

test('says that prices are loading, and when there is no league to load', async () => {
  let give: (found: unknown) => void = () => {}
  core(null, { leagues: () => new Promise((done) => give = done) })
  render(<App />)
  expect(await screen.findByText('Loading prices…')).toBeTruthy()
  await act(async () => give([]))
  expect((await screen.findByRole('alert')).textContent).toMatch(/no leagues/)
  expect(screen.queryByText('Loading prices…')).toBeNull()
})

test('a change that rounds to nothing has no sign', () => {
  expect([signed(0.3, whole), signed(-0.3, whole), signed(-0.6, whole)]).toEqual(['0', '0', '−1'])
  expect(signed(-0.02)).toBe('−0.02')
})

test('says so when nothing was gained or used', async () => {
  core({ ...divines(3), readings: [1], gain: { since: 1, total: 0, rows: [] } })
  render(<App />)
  fireEvent.click(await screen.findByRole('button', { name: /^Gained/ }))
  expect(screen.getByText('Nothing came in or went out')).toBeTruthy()
})

test('a click on a tab shows only its items, and a second click shows all again', async () => {
  const view = divines(3)
  view.valuation.tabs.push({ name: 'Ritual', value: 1, at: 8, unknown: 0 })
  view.valuation.rows.push({ item: { id: 'b', name: 'Omen of Light', tab: 'Ritual', stack: 1 }, value: 1 })
  core(view)
  render(<App />)
  const ritual = await screen.findByRole('button', { name: /^Ritual/ })
  fireEvent.click(ritual)
  expect(screen.queryByText('Divine Orb')).toBeNull()
  expect(screen.getByText('Omen of Light')).toBeTruthy()
  fireEvent.click(ritual)
  expect(screen.getByText('Divine Orb')).toBeTruthy()
  fireEvent.click(ritual)
  fireEvent.click(screen.getByRole('button', { name: 'All items' }))
  expect(screen.getByText('Divine Orb')).toBeTruthy()
})

test('names the tabs not read yet', async () => {
  core(divines(3))
  render(<App />)
  const unread = (await screen.findAllByText('not read')).map((e) => e.parentElement!.textContent)
  expect(unread).toEqual(['Ritualnot read'])
})

test('the chart comes with the second point', async () => {
  const points = [{ at: 0, total: 2 }, { at: 86_400_000, total: 3 }]
  let history = points.slice(0, 1)
  core(null, { view: () => ({ ...divines(3), history }) })
  render(<App />)
  await total('3 divine')
  expect(screen.queryByRole('img', { name: /^Value over time/ })).toBeNull()
  history = points
  await act(() => emit('stash-read', 'Standard'))
  expect(await screen.findByRole('img', { name: 'Value over time, now 3 divine' })).toBeTruthy()
})

test('items worth little are folded into one line until it is clicked', async () => {
  const view = divines(3)
  view.valuation.tabs.push({ name: 'Ritual', value: 0.09, at: 8, unknown: 0 })
  view.valuation.rows.push(
    { item: { id: 'b', name: 'Omen of Light', tab: 'Ritual', stack: 1 }, value: 0.05 },
    { item: { id: 'c', name: 'Omen of Chance', tab: 'Ritual', stack: 1 }, value: 0.04 },
  )
  core(view)
  render(<App />)
  fireEvent.click(await screen.findByRole('button', { name: 'All items' }))
  const fold = await screen.findByRole('button', { name: '2 items under 0.1 divine' })
  expect(screen.queryByText('Omen of Light')).toBeNull()
  fireEvent.click(fold)
  expect(screen.getByText('Omen of Light')).toBeTruthy()
  fireEvent.click(fold)
  expect(screen.queryByText('Omen of Light')).toBeNull()
  // A tab with nothing worth more shows its items at once.
  fireEvent.click(screen.getByRole('button', { name: /^Ritual/ }))
  expect(screen.getByText('Omen of Chance')).toBeTruthy()
  expect(screen.queryByRole('button', { name: /items under/ })).toBeNull()
})

test('an item that looks like others is picked from a list and saved with its count', async () => {
  const saved: unknown[] = []
  const unsure = { name: 'Exalted Orb', tab: 'Currency', slot: 4, choices: ['Exalted Orb', 'Greater Exalted Orb'], count: 6 }
  core(divines(3, [unsure, { ...unsure, slot: 5 }]), { fill_count: (args) => void saved.push((args as { answer: unknown }).answer) })
  render(<App />)
  const [first, second] = await screen.findAllByLabelText('Item in Currency')
  await act(async () => fireEvent.change(first!, { target: { value: 'Greater Exalted Orb' } }))
  await act(async () => fireEvent.change(second!, { target: { value: 'None of these' } }))
  expect(saved).toEqual([
    { tab: 'Currency', slot: 4, name: 'Greater Exalted Orb', count: 6 },
    { tab: 'Currency', slot: 5, name: 'Exalted Orb', count: 0 },
  ])
})

test('shows the week\'s change and marks what is rarely traded', async () => {
  const view = divines(3)
  Object.assign(view.valuation.rows[0]!, { change: -12.4, thin: true })
  core(view)
  render(<App />)
  expect(await screen.findByText('−12%')).toBeTruthy()
  expect(screen.getByText('thin')).toBeTruthy()
  expect(screen.getByText(/^3 divine is in thin markets/)).toBeTruthy()
})

test('names a price list that is old or missing', async () => {
  const table = { ...prices.table, old: { Forgemarks: 0, Verisium: null } }
  core({ ...divines(3), prices: { ...prices, table } })
  render(<App />)
  expect(await screen.findByText(/^Forgemarks prices from /)).toBeTruthy()
  expect(screen.getByText('no Verisium prices')).toBeTruthy()
})

test('shows what was gained, its items on a click, and since another reading when picked', async () => {
  const asked: unknown[] = []
  const gain = (since: number, count: number) => ({
    since,
    total: count - 2,
    rows: [
      { name: 'Omen of Light', count, value: count, change: null, thin: false },
      { name: 'Chaos Orb', count: -50, value: -2, change: null, thin: false },
    ],
  })
  core(null, {
    view: (args) => {
      if ((args as { saved: boolean }).saved) return null
      const { since } = args as { since: number | null }
      asked.push(since)
      return { ...divines(3), readings: [2000, 1000], gain: since === 1000 ? gain(1000, 9) : gain(2000, 5) }
    },
  })
  render(<App />)
  const button = await screen.findByRole('button', { name: 'Gained +3' })
  expect(screen.queryByText('Omen of Light')).toBeNull()
  fireEvent.click(button)
  expect(screen.getByText('Omen of Light')).toBeTruthy()
  expect(screen.getByText('−50')).toBeTruthy()
  expect(screen.queryByText('Divine Orb')).toBeNull()
  fireEvent.change(screen.getByLabelText('Gained since'), { target: { value: '1000' } })
  expect(await screen.findByRole('button', { name: 'Gained +7' })).toBeTruthy()
  // A new reading keeps the choice.
  await act(() => emit('stash-read', 'Standard'))
  expect(asked).toEqual([null, 1000, 1000])
  fireEvent.click(screen.getByRole('button', { name: 'All items' }))
  expect(screen.getByText('Divine Orb')).toBeTruthy()
})

/** Two points on the chart, and a gain since the first reading. */
const grown = (gain: object) => ({
  ...divines(20),
  history: [{ at: 1000, total: 10 }, { at: 2000, total: 12 }, { at: 3000, total: 20 }],
  readings: [2000, 1000],
  gain: { since: 1000, total: 7, before: 10, prices: -2, rows: [], ...gain },
})
const breakdown = () => [...(document.querySelector('.parts')?.children ?? [])].map((row) => row.textContent)

test('pointing at the total tells what it is made of', async () => {
  core(grown({}))
  render(<App />)
  const all = await total('20')
  expect(breakdown()).toEqual([])
  fireEvent.pointerEnter(all)
  expect(breakdown().slice(1)).toEqual(['Before10', 'Gained+7', 'Prices−2', 'Other+5', 'Now20'])
  fireEvent.pointerLeave(all)
  expect(breakdown()).toEqual([])
  fireEvent.click(screen.getByRole('button', { name: 'Gained +7' }))
  expect(screen.getByText('Nothing came in or went out')).toBeTruthy()
})

test('what is left over is named only when there is some, and with the prices when those of then are not known', async () => {
  core(grown({ total: 12 }))
  const first = render(<App />)
  fireEvent.pointerEnter(await total('20'))
  expect(breakdown().slice(1)).toEqual(['Before10', 'Gained+12', 'Prices−2', 'Now20'])
  first.unmount()
  core(grown({ prices: null }))
  render(<App />)
  fireEvent.pointerEnter(await total('20'))
  expect(breakdown().slice(1)).toEqual(['Before10', 'Gained+7', 'Prices and other+3', 'Now20'])
})

test('what was gained stands by the total with its day, or its time when that is today; a loss looks like one', async () => {
  const start = new Date()
  start.setHours(0, 0, 0, 0)
  const from = (since: number, total: number) => ({ ...grown({ since, total }), readings: [since] })
  const shown = () => screen.getByRole('button', { name: /^Gained/ })
  const since = () => screen.getByLabelText('Gained since').parentElement!.querySelector('span')!.textContent
  core(from(new Date(2020, 0, 5, 19, 57).getTime(), 7))
  const first = render(<App />)
  await total('20 +7')
  expect(since()).toBe('Jan 5')
  expect(shown().className).not.toMatch(/down/)
  first.unmount()
  core(from(start.getTime(), -7))
  render(<App />)
  await total('20 −7')
  expect(since()).toBe('12:00 AM')
  expect(shown().className).toMatch(/down/)
})

test('a stash worth less than one divine is told in exalted too, a richer one is not', async () => {
  const rich = (value: number) => ({ ...divines(value), prices: { ...prices, table: { ...prices.table, rates: { exalted: 300 } } } })
  core(rich(0.4))
  const first = render(<App />)
  await total('0.4 divine')
  expect(screen.getByText(/120 ex/)).toBeTruthy()
  first.unmount()
  core(rich(3))
  render(<App />)
  await total('3 divine')
  expect(screen.queryByText(/ ex$/)).toBeNull()
})

test('a click on the chart counts the changes since that point', async () => {
  const asked: unknown[] = []
  core(null, {
    view: (args) => {
      const { saved, since } = args as { saved: boolean; since: number | null }
      if (saved) return null
      asked.push(since)
      return grown(since === 2000 ? { since: 2000, total: 3 } : {})
    },
  })
  render(<App />)
  const chart = await screen.findByRole('img', { name: /^Value over time/ })
  chart.getBoundingClientRect = () => ({ left: 0, width: 220 }) as DOMRect
  fireEvent.click(chart, { clientX: 100 })
  expect(await screen.findByRole('button', { name: 'Gained +3' })).toBeTruthy()
  expect(asked).toEqual([null, 2000])
  expect(screen.getByLabelText<HTMLSelectElement>('Gained since').value).toBe('2000')
})

test('a key that cannot be used stays in its corner and says so, with the reason in its tip', async () => {
  const why = 'F9 cannot be used, another program may have it: Hot key is already registered. (0x80070581)'
  core(divines(1), {
    take_key: () => ({ name: 'F9', problem: why }),
  })
  render(<App />)
  const key = await screen.findByTitle(why)
  expect(within(screen.getByRole('banner')).getByTitle(why)).toBe(key)
  expect(key.textContent).toBe('F9 cannot be used')
  // The tip has the reason, so no line of its own repeats it.
  expect(screen.queryByText(why)).toBeNull()
  expect(screen.queryByText(/Read tab/)).toBeNull()
})

/** Windows as the app sees it: one key held at a time, and `taken` ones that another program has. */
function keys(taken: string[] = []) {
  const held: (string | null)[] = []
  const take_key = (args: unknown) => {
    const { key } = args as { key: string | null }
    held.push(null)
    // The app's core names a symbol after the player's keyboard, here a German one.
    const name = (key ?? '').replace('Key192', 'Ö')
    if (key && taken.includes(key)) return { name, problem: `${name} is used by another program` }
    if (key === 'Key192') throw `${name} needs Ctrl or Alt`
    held.push(key)
    return { name, problem: null }
  }
  return { take_key, now: () => held.at(-1) }
}

const press = (keyCode: number, more: object = {}) => act(async () => void fireEvent.keyDown(document.activeElement!, { keyCode, ...more }))
const keyButton = () => within(screen.getByRole('dialog')).getByRole('button', { name: /^Read tab key/ })

test('a key pressed in Settings reads the tab from then on, is named everywhere and is kept', async () => {
  const windows = keys()
  core(divines(1), { take_key: windows.take_key })
  const first = render(<App />)
  await screen.findByText(/Read tab/)
  expect(windows.now()).toBe('F9')
  click('Settings')
  await act(async () => void fireEvent.click(keyButton()))
  // Let go of, so that pressing it now does not read a tab.
  expect(windows.now()).toBe(null)
  await press(17, { key: 'Control', ctrlKey: true })
  expect(windows.now()).toBe(null)
  await press(71, { key: 'g', ctrlKey: true })
  expect(windows.now()).toBe('Ctrl+G')
  expect(keyButton().textContent).toBe('Ctrl+G')
  expect(within(screen.getByRole('banner')).getByTitle(/^Reads the stash tab/).textContent).toBe('Ctrl+G Read tab')
  first.unmount()
  render(<App />)
  expect((await screen.findByTitle(/^Reads the stash tab/)).textContent).toBe('Ctrl+G Read tab')
  expect(windows.now()).toBe('Ctrl+G')
})

test('a new key that is taken says so and leaves the old one at work', async () => {
  const windows = keys(['F8'])
  core(divines(1), { take_key: windows.take_key })
  render(<App />)
  await screen.findByText(/Read tab/)
  click('Settings')
  await act(async () => void fireEvent.click(keyButton()))
  await press(119, { key: 'F8' })
  expect(await screen.findByText('F8 is used by another program')).toBeTruthy()
  expect(keyButton().textContent).toBe('F9')
  expect(windows.now()).toBe('F9')
  expect(localStorage.getItem('key')).toBeNull()
})

test('a symbol is shown as on the keyboard of the player, now and at the next start', async () => {
  const windows = keys()
  core(divines(1), { take_key: windows.take_key })
  const first = render(<App />)
  await screen.findByText(/Read tab/)
  click('Settings')
  await act(async () => void fireEvent.click(keyButton()))
  await press(192, { key: 'ö' })
  expect(screen.getByText('Ö needs Ctrl or Alt')).toBeTruthy()
  expect(windows.now()).toBe('F9')
  await act(async () => void fireEvent.click(keyButton()))
  await press(192, { key: 'ö', ctrlKey: true })
  expect(windows.now()).toBe('Ctrl+Key192')
  expect(keyButton().textContent).toBe('Ctrl+Ö')
  first.unmount()
  render(<App />)
  expect((await screen.findByTitle(/^Reads the stash tab/)).textContent).toBe('Ctrl+Ö Read tab')
})

test('Escape, leaving the window or closing Settings keeps the old key', async () => {
  const windows = keys()
  core(divines(1), { take_key: windows.take_key })
  render(<App />)
  await screen.findByText(/Read tab/)
  click('Settings')
  const ways = [
    () => press(27, { key: 'Escape' }),
    () => act(async () => void fireEvent.blur(window)),
    () => act(async () => click('Close')),
  ]
  for (const way of ways) {
    await act(async () => void fireEvent.click(keyButton()))
    expect(windows.now()).toBe(null)
    await way()
    expect(windows.now()).toBe('F9')
  }
})

test('a click on a key that cannot be used opens Settings, where another one mends it', async () => {
  const windows = keys(['F9'])
  core(divines(1), { take_key: windows.take_key })
  render(<App />)
  fireEvent.click(await screen.findByTitle('F9 is used by another program'))
  await act(async () => void fireEvent.click(keyButton()))
  await press(118, { key: 'F7' })
  expect(windows.now()).toBe('F7')
  expect(screen.queryByText(/cannot be used/)).toBeNull()
  expect(screen.queryByText(/another program/)).toBeNull()
})

test('a narrow window names the key only where the choice of view leaves the corner empty', async () => {
  vi.stubGlobal('matchMedia', () => ({ matches: true, addEventListener() {}, removeEventListener() {} }))
  core(divines(1))
  const first = render(<App />)
  await screen.findByRole('button', { name: 'Stash tab' })
  expect(screen.queryByText(/Read tab/)).toBeNull()
  first.unmount()
  localStorage.setItem('stash', 'off')
  render(<App />)
  expect(await screen.findByText(/Read tab/)).toBeTruthy()
})

test('the count and what the stack is worth stand right after the item', async () => {
  localStorage.setItem('style', 'simple')
  core(divines(3))
  render(<App />)
  await total('3 divine')
  const heads = screen.getAllByRole('columnheader').map((h) => h.textContent)
  expect(heads).toEqual(['Item', 'Count', 'Divine', 'Each', '7 days', 'Tab'])
  const cells = [...screen.getByText('Divine Orb').closest('tr')!.cells].map((c) => c.textContent)
  expect(cells).toEqual(['Divine Orb', '3', '3', '1', '', 'Currency'])
})

test('Ctrl with + and - scales the screen, 0 sets it back, and the size is kept', async () => {
  const sizes: unknown[] = []
  const more = { 'plugin:webview|set_webview_zoom': (args: unknown) => void sizes.push((args as { value: number }).value) }
  core(divines(3), more)
  const press = (key: string, ctrlKey = true) => fireEvent.keyDown(window, { key, ctrlKey })
  const first = render(<App />)
  await total('3 divine')
  press('=')
  press('+')
  press('+', false)
  press('-')
  expect(sizes).toEqual([1, 1.1, 1.2, 1.1])
  first.unmount()
  render(<App />)
  await total('3 divine')
  expect(sizes.at(-1)).toBe(1.1)
  press('0')
  expect(sizes.at(-1)).toBe(1)
  for (let i = 0; i < 30; i++) press('-')
  expect(sizes.at(-1)).toBe(0.5)
  for (let i = 0; i < 30; i++) press('+')
  expect(sizes.at(-1)).toBe(2)
})

const TWO = [{ id: 'Standard', name: 'Standard' }, { id: 'Hardcore', name: 'Hardcore' }]

/** An answer that comes when it is told to. */
function later<T>() {
  let give!: (value: T) => void
  const answer = new Promise<T>((done) => (give = done))
  return { answer, give }
}

test('Refresh asks for the leagues again when there are none yet', async () => {
  let online = false
  core(divines(3), {
    leagues: () => {
      if (!online) throw 'no network'
      return TWO
    },
  })
  render(<App />)
  expect((await screen.findByRole('alert')).textContent).toBe('no network')
  online = true
  fireEvent.click(screen.getByRole('button', { name: 'Refresh' }))
  expect(await total('3 divine')).toBeTruthy()
  expect(screen.queryByRole('alert')).toBeNull()
})

test('a slow league list does not take the screen from a league already shown', async () => {
  const list = later<unknown>()
  core(null, { leagues: () => list.answer, view: (args) => divines((args as { league: string }).league === 'Hardcore' ? 5 : 3) })
  render(<App />)
  await act(() => emit('stash-read', 'Hardcore'))
  expect(await total('5 divine')).toBeTruthy()
  await act(async () => list.give(TWO))
  await screen.findByRole('option', { name: 'Standard' })
  expect(await total('5 divine')).toBeTruthy()
})

test('the league picked is there again at the next start, unless it is over', async () => {
  let list = ['Standard', 'Hardcore']
  const asked: string[] = []
  core(null, {
    leagues: () => list.map((id) => ({ id, name: id })),
    view: (args) => {
      const { league, saved } = args as { league: string; saved: boolean }
      if (!saved) asked.push(league)
      return divines(3)
    },
  })
  const start = async () => {
    cleanup()
    asked.length = 0
    render(<App />)
    await total('3 divine')
  }
  await start()
  expect(asked).toEqual(['Standard'])
  await act(async () => fireEvent.change(screen.getByLabelText('League'), { target: { value: 'Hardcore' } }))
  await start()
  expect(asked).toEqual(['Hardcore'])
  expect(screen.getByLabelText<HTMLSelectElement>('League').value).toBe('Hardcore')
  list = ['New League', 'Standard']
  await start()
  expect(asked).toEqual(['New League'])
})

test('an older answer for the same league does not replace a newer one', async () => {
  const slow = later<unknown>()
  const answers: unknown[] = [divines(1), slow.answer, divines(3)]
  core(null, { view: (args) => ((args as { saved: boolean }).saved ? null : answers.shift()) })
  render(<App />)
  await total('1 divine')
  await act(() => emit('stash-read', 'Standard'))
  await act(() => emit('stash-read', 'Standard'))
  expect(await total('3 divine')).toBeTruthy()
  await act(async () => slow.give(divines(2)))
  expect(await total('3 divine')).toBeTruthy()
})

test('saving a count does not bring back a league the player has left', async () => {
  const saving = later<void>()
  const unsure = [{ name: 'Chaos Orb', tab: 'Currency', why: 'shortened' }]
  core(null, {
    leagues: () => TWO,
    view: (args) => ((args as { league: string }).league === 'Hardcore' ? divines(5) : divines(3, unsure)),
    fill_count: () => saving.answer,
  })
  render(<App />)
  const box = await screen.findByLabelText('Count of Chaos Orb')
  fireEvent.change(box, { target: { value: '7' } })
  fireEvent.submit(box)
  fireEvent.change(screen.getByLabelText('League'), { target: { value: 'Hardcore' } })
  expect(await total('5 divine')).toBeTruthy()
  await act(async () => saving.give())
  expect(await total('5 divine')).toBeTruthy()
})

test('a newer version is offered, and one that cannot be put in place says why', async () => {
  let asked = 0
  core(divines(3), {
    check_update: () => '0.2.0',
    install_update: () => {
      asked++
      throw 'the folder cannot be written to'
    },
  })
  render(<App />)
  fireEvent.click(await screen.findByRole('button', { name: 'Update to 0.2.0' }))
  expect(await screen.findByText(/the folder cannot be written to/)).toBeTruthy()
  expect(asked).toBe(1)
  expect(screen.getByRole('button', { name: 'Update to 0.2.0' })).toHaveProperty('disabled', false)
})

test('early versions are offered and put in place only with the switch in Settings on, which is kept', async () => {
  const installed: unknown[] = []
  core(divines(3), {
    check_update: (args) => ((args as { early: boolean }).early ? '1.4.0-dev.2' : null),
    install_update: (args) => { installed.push(args) },
  })
  render(<App />)
  expect(await total('3 divine')).toBeTruthy()
  expect(screen.queryByRole('button', { name: /^Update/ })).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Settings' }))
  const pick = (name: string) => fireEvent.click(within(screen.getByRole('group', { name: 'Early versions' })).getByRole('button', { name }))
  pick('On')
  const update = await screen.findByText('Update to 1.4.0-dev.2')
  pick('Off')
  await vi.waitFor(() => expect(screen.queryByText(/^Update to/)).toBeNull())
  pick('On')
  expect(await screen.findByText('Update to 1.4.0-dev.2')).not.toBe(update)
  cleanup()
  render(<App />)
  fireEvent.click(await screen.findByRole('button', { name: 'Update to 1.4.0-dev.2' }))
  await vi.waitFor(() => expect(installed).toEqual([{ early: true }]))
})

test('an answer about early versions that comes after they were turned off is dropped', async () => {
  let give = (_: string) => {}
  core(divines(3), {
    check_update: (args) => ((args as { early: boolean }).early ? new Promise<string>((r) => { give = r }) : null),
  })
  localStorage.setItem('early', 'on')
  render(<App />)
  expect(await total('3 divine')).toBeTruthy()
  fireEvent.click(screen.getByRole('button', { name: 'Settings' }))
  fireEvent.click(within(screen.getByRole('group', { name: 'Early versions' })).getByRole('button', { name: 'Off' }))
  await act(async () => give('1.4.0-dev.2'))
  expect(screen.queryByText(/^Update to/)).toBeNull()
})

test('with no newer version nothing is offered', async () => {
  core(divines(3))
  render(<App />)
  expect(await total('3 divine')).toBeTruthy()
  expect(screen.queryByRole('button', { name: /Update/ })).toBeNull()
})

test('a failed look for updates is told quietly and does not stop the app', async () => {
  core(divines(3), { check_update: () => { throw 'no network' } })
  render(<App />)
  expect(await total('3 divine')).toBeTruthy()
  expect(await screen.findByText(/Could not check for updates: no network/)).toBeTruthy()
  expect(screen.queryByRole('alert')).toBeNull()
})

const NOTICE = "This product isn't affiliated with or endorsed by Grinding Gear Games in any way."

test('the version stands by the logo only, with a link to the repo; Settings has the notice', async () => {
  let opened = 0
  core(divines(3), { open_repo: () => void opened++ })
  render(<App />)
  expect((await screen.findAllByText(/1\.0\.1/)).length).toBe(1)
  expect(screen.queryByText(NOTICE)).toBeNull()
  click('GitHub')
  expect(opened).toBe(1)
  click('Settings')
  expect(screen.getAllByText(/1\.0\.1/).length).toBe(1)
  expect(screen.getByText(NOTICE)).toBeTruthy()
  expect(within(screen.getByRole('dialog')).queryByRole('button', { name: /GitHub|Changelog/ })).toBeNull()
})

test('the first screen has the notice, the version and the links', async () => {
  core({ ...divines(3), valuation: null })
  render(<App />)
  expect(await screen.findByText(NOTICE)).toBeTruthy()
  expect(await screen.findByText(/1\.0\.1/)).toBeTruthy()
  expect(screen.getByRole('button', { name: 'GitHub' })).toBeTruthy()
  click('Changelog')
  expect(screen.getByRole('dialog', { name: 'Changelog' })).toBeTruthy()
})

test('a narrow window has the version and the links too, once', async () => {
  vi.stubGlobal('matchMedia', () => ({ matches: true, addEventListener() {}, removeEventListener() {} }))
  core(divines(3))
  render(<App />)
  expect((await screen.findAllByText(/1\.0\.1/)).length).toBe(1)
  expect(screen.getAllByRole('button', { name: /GitHub|Changelog/ }).length).toBe(2)
})

test('Changelog under the version opens the list of what changed, the newest version first', async () => {
  core(divines(3))
  render(<App />)
  await total('3 divine')
  click('Changelog')
  const dialog = screen.getByRole('dialog', { name: 'Changelog' })
  const versions = [...dialog.querySelectorAll('h3')].map((h) => h.textContent!.split(' ')[0]!)
  expect(versions.length).toBeGreaterThan(5)
  expect(versions).toEqual(versions.toSorted((a, b) => b.localeCompare(a, 'en', { numeric: true })))
  // An item runs over several lines in the file and has words in *stars*.
  const items = [...dialog.querySelectorAll('li')].map((l) => l.textContent)
  expect(items).toContain('Easier on poe.ninja: prices that have not changed are no longer downloaded again, and the app tells poe.ninja where to reach its maker.')
  expect(items).toContain('Refresh also looks for a new version of the app.')
  fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }))
  expect(screen.queryByRole('dialog', { name: 'Changelog' })).toBeNull()
})

test('Refresh also looks for a newer version, and a failed look is forgotten once one succeeds', async () => {
  let answer = () => { throw 'no network' }
  core(divines(3), { check_update: () => answer() })
  render(<App />)
  expect(await screen.findByText(/Could not check for updates/)).toBeTruthy()
  answer = () => '1.1.0' as never
  fireEvent.click(screen.getByRole('button', { name: 'Refresh' }))
  expect(await screen.findByRole('button', { name: 'Update to 1.1.0' })).toBeTruthy()
  expect(screen.queryByText(/Could not check for updates/)).toBeNull()
})

test('with nothing read yet the screen says what to do, with the key that works', async () => {
  localStorage.setItem('key', 'F8')
  core({ ...divines(0), valuation: null }, { })
  render(<App />)
  expect(await screen.findByText('No stash read for this league yet')).toBeTruthy()
  const steps = screen.getAllByRole('listitem').map((e) => e.textContent)
  expect(steps).toEqual(['Open your stash in Path of Exile 2', 'Click a tab, such as Currency', 'Press F8'])
  expect(screen.getByText('Tabs it can read: Currency, Ritual')).toBeTruthy()
})

test('each tab shows how long ago it was read, and that goes on by itself', async () => {
  const start = Date.now()
  const view = divines(3)
  view.valuation.tabs[0]!.at = start - 5 * 60_000
  core(view)
  const every = vi.spyOn(globalThis, 'setInterval')
  const clock = vi.spyOn(Date, 'now').mockReturnValue(start)
  try {
    render(<App />)
    expect(await screen.findByText('5m')).toBeTruthy()
    clock.mockReturnValue(start + 2 * 3_600_000)
    const tick = every.mock.calls.find(([, ms]) => ms === 30_000)![0] as () => void
    act(() => tick())
    expect(screen.getByText('2h')).toBeTruthy()
  } finally {
    clock.mockRestore()
    every.mockRestore()
  }
})

test('nothing counted is shown as 0, not -0', () => {
  expect(amount(-0)).toBe('0')
  expect(whole(-0)).toBe('0')
})

/** What each slot of the stash tab on the screen holds, in the order of the layout. */
const slots = () => [...document.querySelectorAll('.slot')].map((e) => e.textContent)
const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }))

/** Item, count, value and free slot, as the Rust side sends them. */
const row = (name: string, stack: number, value: number | null, slot?: number) =>
  ({ item: { id: `Currency: ${name} ${slot}`, name, tab: 'Currency', stack, slot }, value, change: null, thin: false })

test('the stash tab shows each item in its own slot, with what it is worth', async () => {
  const view = divines(336, [{ name: 'Chaos Orb', tab: 'Currency', why: 'covered' }])
  view.valuation.rows = [row('Divine Orb', 336, 336), row('Auric Gold', 1, 2.3, 2), row('Divine Orb', 2, 2, 0)] as never
  core(view)
  render(<App />)
  await total('336 divine')
  expect(slots()).toEqual(['336', '?', '2', '', '2.3'])
})

test('items saved before the slot was noted go into the free slots in order', async () => {
  const view = divines(336)
  view.valuation.rows = [row('Divine Orb', 336, 336), row('Auric Gold', 1, 2.3), row('Sanguine Iron', 2, null)] as never
  core(view)
  render(<App />)
  await total('336 divine')
  expect(slots()).toEqual(['336', '', '2.3', '–', ''])
})

test('the view is side by side, the list or the stash tab, and the choice is kept', async () => {
  core(divines(3))
  const first = render(<App />)
  await total('3 divine')
  const seen = () => [!!document.querySelector('.stash'), !!screen.queryByRole('table')]
  expect(seen()).toEqual([true, true])
  click('List')
  expect(seen()).toEqual([false, true])
  click('Stash tab')
  expect(seen()).toEqual([true, false])
  first.unmount()
  render(<App />)
  await total('3 divine')
  expect(seen()).toEqual([true, false])
})

test('the view buttons are gone on All items and Gained, and the chosen view is back on a tab', async () => {
  core({ ...divines(3), readings: [2000], gain: { since: 2000, total: 0, rows: [] } })
  render(<App />)
  await total('3 +0')
  click('Stash tab')
  const buttons = () => ['Side by side', 'List', 'Stash tab'].filter((name) => screen.queryByRole('button', { name }))
  const all = ['Side by side', 'List', 'Stash tab']
  const seen = () => [!!document.querySelector('.stash'), !!screen.queryByRole('table')]
  expect(buttons()).toEqual(all)
  for (const name of ['All items', /^Gained/]) {
    fireEvent.click(screen.getByRole('button', { name }))
    expect(buttons()).toEqual([])
    expect(seen()).toEqual([false, true])
    fireEvent.click(screen.getByRole('button', { name: /^Currency/ }))
    expect(buttons()).toEqual(all)
    expect(seen()).toEqual([true, false])
  }
})

test('a narrow window shows the list or the stash tab, never both', async () => {
  vi.stubGlobal('matchMedia', () => ({ matches: true, addEventListener() {}, removeEventListener() {} }))
  core(divines(3))
  render(<App />)
  await total('3 divine')
  expect(screen.queryByRole('button', { name: 'Side by side' })).toBeNull()
  expect(document.querySelector('.stash')).toBeNull()
  click('Stash tab')
  expect(slots()[0]).toBe('3')
  expect(screen.queryByRole('table')).toBeNull()
})

test('pointing at a slot marks its item in the list, and the other way round', async () => {
  core(divines(3))
  render(<App />)
  await total('3 divine')
  const line = screen.getByRole('table').querySelector('tbody tr')!
  const slot = document.querySelector('.slot')!
  fireEvent.pointerEnter(slot)
  expect(line.className).toBe('hot')
  expect(document.querySelector('.tip')!.textContent).toMatch(/^Divine Orb/)
  fireEvent.pointerLeave(slot)
  expect(line.className).toBe('')
  fireEvent.pointerEnter(line)
  expect(slot.className).toMatch(/hot/)
})

test('the style and the color are picked apart from each other in Settings and kept', async () => {
  core(divines(3))
  const first = render(<App />)
  await total('3 divine')
  const { dataset } = document.documentElement
  const on = (name: string) => screen.getByRole('button', { name }).getAttribute('aria-pressed') === 'true'
  expect([dataset.style, dataset.color]).toEqual(['bold', 'dark'])
  click('Settings')
  click('Green')
  expect([dataset.style, dataset.color]).toEqual(['bold', 'green'])
  click('Raised')
  expect([dataset.style, dataset.color]).toEqual(['raised', 'green'])
  click('Dark')
  expect([dataset.style, dataset.color]).toEqual(['raised', 'dark'])
  expect(['Simple', 'Raised', 'Bold', 'Dark', 'Green'].filter(on)).toEqual(['Raised', 'Dark'])
  click('Close')
  expect(screen.queryByRole('dialog')).toBeNull()
  first.unmount()
  render(<App />)
  await total('3 divine')
  expect([dataset.style, dataset.color]).toEqual(['raised', 'dark'])
})

test('the bold style has what a stack is worth before its count, in either color, and a kept simple style stays', async () => {
  localStorage.setItem('style', 'simple')
  core(divines(3))
  render(<App />)
  await total('3 divine')
  const columns = () => screen.getAllByRole('columnheader').slice(0, 3).map((h) => h.textContent)
  expect(columns()).toEqual(['Item', 'Count', 'Divine'])
  click('Settings')
  click('Green')
  expect(columns()).toEqual(['Item', 'Count', 'Divine'])
  click('Bold')
  expect(columns()).toEqual(['Item', 'Divine', 'Count'])
  click('Dark')
  expect(columns()).toEqual(['Item', 'Divine', 'Count'])
})

test('Settings changes the size, the same one the keys change', async () => {
  const sizes: unknown[] = []
  core(divines(3), { 'plugin:webview|set_webview_zoom': (args) => void sizes.push((args as { value: number }).value) })
  render(<App />)
  await total('3 divine')
  fireEvent.keyDown(window, { key: '+', ctrlKey: true })
  click('Settings')
  expect(screen.getByText('110%')).toBeTruthy()
  click('Larger')
  expect(screen.getByText('120%')).toBeTruthy()
  click('Smaller')
  expect(sizes).toEqual([1, 1.1, 1.2, 1.1])
})

test('with the stash tab off in Settings only the list is left, and turning it on brings the chosen view back', async () => {
  core(divines(3))
  const first = render(<App />)
  await total('3 divine')
  const seen = () => [!!document.querySelector('.stash'), !!screen.queryByRole('table'), !!screen.queryByRole('button', { name: 'Side by side' })]
  expect(seen()).toEqual([true, true, true])
  click('Settings')
  fireEvent.click(within(screen.getByRole('group', { name: 'Show the stash tab' })).getByRole('button', { name: 'Off' }))
  expect(seen()).toEqual([false, true, false])
  first.unmount()
  render(<App />)
  await total('3 divine')
  expect(seen()).toEqual([false, true, false])
  expect(screen.queryByRole('button', { name: 'List' })).toBeNull()
  click('Settings')
  fireEvent.click(within(screen.getByRole('group', { name: 'Show the stash tab' })).getByRole('button', { name: 'On' }))
  expect(seen()).toEqual([true, true, true])
})

test('a slot has at most one decimal and no value under the limit; pointing at it tells all', async () => {
  const view = divines(336)
  view.valuation.rows = [row('Divine Orb', 336, 336), row('Chaos Orb', 45, 0.0084), row('Auric Gold', 3, 0.71, 0), row('Sanguine Iron', 2, 0.1, 1)] as never
  core(view)
  render(<App />)
  await total('336 divine')
  expect(slots()).toEqual(['336', '', '0.7', '0.1', ''])
  fireEvent.pointerEnter(document.querySelectorAll('.slot')[1]!)
  expect(document.querySelector('.tip')!.textContent).toMatch(/^Chaos Orb0\.0084 divine, 45 × /)
})

test('counts in the slots are off until turned on in Settings, and that is kept', async () => {
  core(divines(3))
  const first = render(<App />)
  await total('3 divine')
  expect(slots()[0]).toBe('3')
  click('Settings')
  fireEvent.click(within(screen.getByRole('group', { name: 'Counts in the stash tab' })).getByRole('button', { name: 'On' }))
  expect(slots()[0]).toBe('33')
  first.unmount()
  render(<App />)
  await total('3 divine')
  expect(slots()[0]).toBe('33')
})

test('the limit under which values are hidden is set in Settings, for the list and the stash tab, and kept', async () => {
  const view = divines(3)
  view.valuation.rows = [row('Divine Orb', 3, 3), row('Chaos Orb', 45, 0.5), row('Auric Gold', 1, 0.042, 0)] as never
  core(view)
  const first = render(<App />)
  await total('3 divine')
  const fold = () => screen.queryByRole('button', { name: /under/ })?.textContent
  const seen = () => [slots().slice(0, 3), fold()]
  const usual = [['3', '0.5', ''], '1 item under 0.1 divine']
  expect(seen()).toEqual(usual)
  click('Settings')
  const box = screen.getByRole<HTMLInputElement>('spinbutton', { name: 'Hide values under' })
  const type = (value: string) => fireEvent.change(box, { target: { value } })
  type('0')
  expect(seen()).toEqual([['3', '0.5', '0.04'], undefined])
  type('1')
  expect(seen()).toEqual([['3', '', ''], '2 items under 1 divine'])
  // What is no limit changes nothing, and the box goes back to the one in use.
  for (const wrong of ['-2', '']) {
    type(wrong)
    expect(seen()).toEqual([['3', '', ''], '2 items under 1 divine'])
    fireEvent.blur(box)
    expect(box.value).toBe('1')
  }
  first.unmount()
  const second = render(<App />)
  await total('3 divine')
  expect(seen()).toEqual([['3', '', ''], '2 items under 1 divine'])
  second.unmount()
  localStorage.setItem('limit', 'x')
  render(<App />)
  await total('3 divine')
  expect(seen()).toEqual(usual)
})

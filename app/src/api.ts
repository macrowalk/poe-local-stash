import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

// The shapes src-tauri/src/ sends.
export type League = { id: string; name: string }
export type Item = { id: string; name: string; tab: string; stack: number; slot?: number }
/** A slot of a stash tab, in the game's own pixels. One that holds anything has no name. */
export type Place = { name: string; x: number; y: number; w: number; h: number }
export type Unsure = {
  name: string
  tab: string
  /** What is wrong with the count; left out when only the item is in doubt. */
  why?: 'covered' | 'shortened' | 'unreadable'
  /** Which of the tab's free slots it is in. */
  slot?: number
  /** What the item may be, likeliest first. */
  choices?: string[]
  count?: number
}
export type Answer = { tab: string; slot?: number; name: string; count: number }
export type View = {
  prices: {
    table: {
      league: string
      fetchedAt: number
      primary: string
      rates: Record<string, number>
      /** The price lists that did not come last time, and when their prices are from; null when there are none. */
      old: Record<string, number | null>
    }
    refreshError: string | null
  }
  valuation: Valuation | null
  history: Point[]
  /** The older readings a gain can be counted from, newest first. */
  readings: number[]
  gain: Gain | null
  /** The stash tabs the key can read. */
  readable: string[]
  /** The slots of each of them: the ones for one item, then the free ones, which `slot` counts. */
  layouts: Record<string, Place[]>
}
export type Valuation = {
  takenAt: number
  total: number
  tabs: { name: string; value: number; at: number; unknown: number }[]
  rows: Row[]
  unsure: Unsure[]
}
/** `change` is the price's, over 7 days, in percent. A thin market may not take the stack at its price. */
type Market = { change: number | null; thin: boolean }
export type Row = Market & { item: Item; value: number | null }
/** What came in and went out since an older reading, at the prices of now. */
export type Gain = {
  since: number
  total: number
  /** What the whole stash was worth then; null when that is not known. */
  before: number | null
  /** What the prices did to the items held then; null when the prices of then are not known. */
  prices: number | null
  rows: (Market & { name: string; count: number; value: number })[]
}
export type Point = { at: number; total: number }

export const leagues = () => invoke<League[]>('leagues')
/** The leagues known from before, so it never waits for the internet; empty at the first start. */
export const savedLeagues = () => invoke<League[]>('saved_leagues')
const today = () => new Date().setHours(0, 0, 0, 0)
/** The gain is counted from the last reading up to the time `since`, or else from the last one before today. */
export const view = (league: string, since: number | null) =>
  invoke<View>('view', { league, since, today: today(), saved: false })
/** The same with the saved prices, so it never waits for the internet; null when none are saved. */
export const savedView = (league: string, since: number | null) =>
  invoke<View | null>('view', { league, since, today: today(), saved: true })
export const fillCount = (league: string, takenAt: number, answer: Answer) =>
  invoke<void>('fill_count', { league, takenAt, answer })
/** Makes this the key that reads the stash, in place of the one before; null for none. With a problem there is none. Fails when it is no key to use.
    The name is what the player's keyboard has on it. */
export const takeKey = (key: string | null) => invoke<{ name: string; problem: string | null }>('take_key', { key })
export const version = () => invoke<string>('version')
/** Opens the app's GitHub page in the browser. */
export const openRepo = () => invoke<void>('open_repo')
/** The version of a newer release, or null. With `early` unfinished builds count too. */
export const checkUpdate = (early: boolean) => invoke<string | null>('check_update', { early })
/** Puts the newer release in this app's place and restarts. */
export const installUpdate = (early: boolean) => invoke<void>('install_update', { early })
/** Hears of each press of the key. Returns what stops it. */
export function onReading(read: (league: string) => void, failed: (why: string) => void) {
  const heard = [
    listen<string>('stash-read', (e) => read(e.payload)),
    listen<string>('read-failed', (e) => failed(e.payload)),
  ]
  return () => heard.forEach((h) => void h.then((stop) => stop()))
}

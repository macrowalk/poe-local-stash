# PoE Local Stash

A Windows desktop app that values your *Path of Exile 2* stash on your own PC, with prices from poe.ninja. Path of
Exile 1 comes later. Tauri v2: Rust in `src-tauri/`, React screens in `src/`.

This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

## State

On Windows, with the game in front and a stash tab open, F9 reads the tab's fixed slots. Each tab read is added to
the stash, and reading it again replaces it. The app shows the total, its course over time, each tab's part and every
item with its picture. Each press takes one picture; the app sends nothing to the game. A count it is not sure of is
marked and left for you to type in. A count the game shortens is taken as shown: "34K" is 34,000.

Tabs: Currency, Fragments, Abyss, Essence, Runes, Kalguuran Runes, Soul Cores, Idols, Ancient Augments, Ritual,
Delirium, Expedition, Breach (catalysts). In free slots (general and large centre ones) the item is told by its picture;
when several look alike, the app asks. Not read: items poe.ninja does not price, the starlit ores with tall pictures,
Head of the King, Tablets, Trials, Gems, Wombgifts, and game windows that are not 1440 pixels high.
It works this way because GGG allows an app to read the screen once per key press, and because GGG has no official way to
get a Path of Exile 2 stash (https://www.pathofexile.com/developer/docs, read 2026-12-24).

**Gained** is what came in and went out since an older reading, all at the prices of now, so a price move is no gain. Only
tabs in both readings count. It starts from the last reading before today; the list under it picks another. The list
also shows each price's change over 7 days, and marks a stack as `thin` when it is worth more than a tenth of all the
trade poe.ninja saw in that item.

Ctrl with + or - makes everything larger or smaller, Ctrl+0 sets it back; the size is kept.

Prices are asked for only when you do something, are kept on disk, and are fetched at most once per 10 minutes, also
after a failed try. When up to three of poe.ninja's 15 lists fail, those keep their old prices and are named at the top.
The league list is kept for an hour.

**Updates.** The app is one `.exe` with no installer. When it starts it asks this repo's GitHub Releases for a newer
version, and a click downloads it, puts it in the old one's place and restarts. It takes only releases signed with the
maker's key. Keep the `.exe` in a folder you can write to, not in Program Files.

The reader alone, on a saved screenshot, from `src-tauri/`:
`cargo run --example read_page -- <full-window screenshot, 1440 high>.png`.

## Commands

```bash
npm install
npm run tauri dev      # the app
npm test               # the screens
npm run test:rust      # the Rust side
npm run typecheck
npm run lint
```

The Windows `.exe`, built on Linux (needs clang, lld, llvm and cargo-xwin). The first makes the files in `dist-release/`; the
second also makes a draft release from them, which nobody sees until it is published on GitHub. Raise the version in
`src-tauri/Cargo.toml` first. Both need the signing key.

```bash
scripts/release.sh --build-only
scripts/release.sh
```

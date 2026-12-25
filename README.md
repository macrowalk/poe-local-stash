# PoE Local Stash

Shows what your *Path of Exile 2* stash is worth. Open a stash tab, press F9, and the app reads the counts off your
screen and prices them with poe.ninja.

<img src="img/all.png" alt="The app with a stash worth 442.6 divine" width="830"/>

[**Download for Windows**](https://github.com/macrowalk/poe-local-stash/releases/latest/download/poe-local-stash.exe)
(one `.exe`, nothing to install)

This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

## How it works

Say this is your Currency tab. Press F9 with it open:

<img src="fixtures/screens/currency.png" alt="A Currency stash tab in the game" width="600"/>

and it turns into this:

<img src="img/currency.png" alt="The same tab in the app, priced and sorted by value" width="830"/>

Do the same for your other tabs and they add up to one total. Press F9 on a tab again whenever it has changed. The small
grey time beside each tab is how long ago you read it.

You don't log in anywhere, and the app never touches your account. It looks at the screen once per key press and sends
nothing to the game.

### What did I make today?

Read your tabs before you play and again after. *Gained* shows what came in and what you used up:

<img src="img/gained.png" alt="The list of items gained since yesterday" width="830"/><br>
<sub>The stash in these pictures is real. The chart and the older reading it is compared with are made up.</sub>

Both readings are valued at today's prices, so you only see loot, not the market moving. You can pick an older reading to
compare with.

### When it isn't sure

It asks instead of guessing. An orange row at the top means it couldn't tell two items apart or couldn't read a number.
Pick the item or type the count, and it goes into the total.

Large stacks are the exception. The game only shows "35.2K", so the app counts 35,200.

*Thin* next to an item means your stack is worth more than a tenth of all the trade poe.ninja saw in it. You may
not get that price for all of it.

## Before you download

- **Your game has to run at 1440 pixels high** (2560x1440 or 3440x1440, for example). 1080p and 4K don't work yet.
- Windows will probably say "Windows protected your PC", because the app isn't signed with a paid certificate. Click *More
  info*, then *Run anyway*.
- Put the `.exe` in a normal folder, like Documents. It can't update itself inside Program Files.

When there is a new version, the app shows an *Update* button. It only accepts updates signed with this project's key.

## What it can read

Currency, Fragments, Abyss, Essence, Runes, Kalguuran Runes, Soul Cores, Idols, Ancient Augments, Ritual, Delirium,
Expedition and Breach.

It can't read gear, normal or quad tabs, Tablets, Trials, Gems or Wombgifts. A few items in the tabs above are missing too:
anything poe.ninja has no price for, Head of the King, and the starlit ores.

## Good to know

| | |
|---|---|
| F9 | Read the open stash tab (the game must be in front) |
| Ctrl and + or - | Make everything larger or smaller |
| Ctrl+0 | Back to normal size |

Your readings stay on your PC, in `%LOCALAPPDATA%\com.macrowalk.poe-local-stash`. The app goes online for two things: prices
from poe.ninja, at most once every 10 minutes, and new versions from this page.

Why read the screen? GGG has no official way to get a Path of Exile 2 stash, and
[its rules](https://www.pathofexile.com/developer/docs) allow an app to read the screen once per key press.

## Building it yourself

It is a Tauri app: Rust in `src-tauri/`, React in `src/`.

```bash
npm install
npm run tauri dev      # the app
npm test               # the screens
npm run test:rust      # the Rust side
npm run typecheck
npm run lint
```

To try the reader on a saved screenshot of the whole game window, from `src-tauri/`:
`cargo run --example read_page -- screenshot.png`

The Windows `.exe`, built on Linux (needs clang, lld, llvm and cargo-xwin). The first makes the files in `dist-release/`; the
second also makes a draft release from them, which nobody sees until it is published on GitHub. Raise the version in
`src-tauri/Cargo.toml` first. Both need the signing key.

```bash
scripts/release.sh --build-only
scripts/release.sh
```

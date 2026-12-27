<img src="img/icon.png" alt="" width="112"/>

# PoE Local Stash

See what your *Path of Exile 2* stash is worth. Open a stash tab, press F9, done.

<img src="img/bold.png" alt="The app showing a stash worth 435.6 divine, with the Currency tab beside its list" width="830"/>

### [⬇ Download for Windows](https://github.com/macrowalk/poe-local-stash/releases/latest/download/poe-local-stash.exe)

Free, no login, nothing to install. Works with the game at 1080p, 1440p and other sizes, ultrawide too, with HDR on or off.

## Getting started

1. Download the app with the link above and put it in a normal folder, like Documents.
2. Open it. Windows will probably say "Windows protected your PC", because the app isn't signed with a paid certificate.
   Click *More info*, then *Run anyway*.
3. Pick your league at the top right.
4. In the game, open your stash, click a tab such as Currency, and press F9. You can pick another key in *Settings*.

## What you get

### Every item priced, the valuable ones first

Press F9 with this open:

<img src="app/fixtures/screens/currency-2.png" alt="A Currency stash tab in the game" width="600"/>

and you get this:

<img src="img/currency.png" alt="The same tab in the app, with what each stack is worth, beside a list sorted by value" width="830"/>

Your tab looks like it does in the game, with what each stack is worth. Point at an item for its count and exact value.
Beside it is the list, the most valuable first. Show only the list and you also see what one of each costs and how the price moved over the last 7 days. Prices come from
poe.ninja.

### One total for all your tabs

Read your other tabs the same way and they add up. You can see which tabs hold your wealth, how it changes over time, and
how long ago you read each tab. Click a tab to open it. Point at the total to see how much of it is new loot and how much is
prices going up or down.

<img src="img/tabs.png" alt="The total, a chart of it over time, and the value of each tab" width="234" align="top"/>
<img src="img/total.png" alt="Pointing at the total: 396.1 before, 37.6 gained, 1.9 from prices, 435.6 now" width="234" align="top"/>

### What came in and what you spent

Read your tabs before you play and again after. What you gained stands right beside the total. Click it to see every item
you picked up or used. Both readings are counted at today's prices, so you see your own loot and spending, not the market
moving. Want to count from another day? Click the day, or that spot on the chart.

<img src="img/gained.png" alt="A good farming day: 37.6 divine gained since the evening before, item by item" width="830"/>

### Make it yours

Pick a style and a color in *Settings*, the last button at the top. There are three styles, each in dark or green. You can
also change the F9 key there, and hide items that aren't worth much. This is *Simple* in green:

<img src="img/simple.png" alt="The simple style in green" width="830"/>

### It asks when it isn't sure

Some items look almost the same. When the app can't tell which one you have, or can't read a number, it puts the item at the
top in orange and leaves it out of the total until you answer.

### It keeps itself up to date

When there is a new version, an *Update* button appears. One click and the app restarts as the new one, with everything you
had. See [what changed](app/CHANGELOG.md) in each version.

Want new things sooner? Turn on *Early versions* in *Settings*. You then get unfinished builds too, which can have mistakes.

## Questions

**Which tabs can it read?** Currency, Fragments, Abyss, Essence, Runes, Kalguuran Runes, Soul Cores, Idols, Ancient Augments,
Ritual, Delirium, Expedition and Breach.

**What can't it read?** Gear, normal and quad tabs, Tablets, Trials, Gems and Wombgifts. A few items in the tabs above are
missing too, mostly ones poe.ninja has no price for.

**What does it do to my game?** Nothing. It takes one look at your screen when you press the key. It doesn't click, type or
change anything in the game, and it never asks for your account. GGG's
[rules](https://www.pathofexile.com/developer/docs) allow reading the screen once per key press.

**Where does my data go?** It stays on your PC. The app only goes online to get prices and to look for a new version.

**What does *thin* mean?** Your stack is worth more than a tenth of all the trade poe.ninja saw in that item, so you may
not get that price for all of it.

**The text is too small.** Change the size in *Settings*, or hold Ctrl and press + or -. Ctrl+0 sets it back.

**Something is wrong or missing?** [Tell me here](https://github.com/macrowalk/poe-local-stash/issues). You need a free
GitHub account for that.

## License

[MIT](LICENSE): do what you like with the code, as long as my name and the license text stay with it. The item pictures and
game screenshots belong to Grinding Gear Games and aren't covered, and the font has [its own license](src/fonts/OFL.txt).

---

This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

<sub>Want to change the app yourself? See [how to build it](app/BUILDING.md).</sub>

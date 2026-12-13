> 📡 **free trading signals — daily picks** · [open →](https://194-242-56-10.sslip.io/m/gh)

<div align="center">

# Valtrix

**A fast, modular desktop companion for Path of Exile 2**

Price checks in one keystroke · live economy · build library and comparison ·
crafting simulator · Expedition reward prices · play statistics

**[Website](https://dvxzr.github.io/poe2-valtrix/)** · **[Download](https://github.com/dvxzr/poe2-valtrix/releases/latest)** · **[Changelog](CHANGELOG.md)**

[![CI](https://github.com/dvxzr/poe2-valtrix/actions/workflows/ci.yml/badge.svg)](https://github.com/dvxzr/poe2-valtrix/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/dvxzr/poe2-valtrix?sort=semver)](https://github.com/dvxzr/poe2-valtrix/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![VirusTotal](https://img.shields.io/badge/VirusTotal-0%2F70-brightgreen?logo=virustotal&logoColor=white)](https://www.virustotal.com/gui/file/bd8d37495dfe6da9f440803225e651e59f2af7169e4360ec73629b41e5bb34a1)
![Platform: Windows](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078d4)
![Rust](https://img.shields.io/badge/rust-1.95%2B-orange)

<img src="docs/screenshots/dashboard.png" alt="Valtrix dashboard" width="860">

</div>

> **Status: early access.** Everything below works, but valuation constants are
> still hand-tuned and some log formats are only verified for the English client.
> Screenshots show the built-in demo data.

## Contents

- [Features](#features)
- [Account safety](#account-safety)
- [Installation](#installation)
- [Usage](#usage)
- [Languages and themes](#languages-and-themes)
- [Data and privacy](#data-and-privacy)
- [Building from source](#building-from-source)
- [Known limitations](#known-limitations)
- [Credits and third-party data](#credits-and-third-party-data)
- [Disclaimer](#disclaimer) · [License](#license)

## Features

### Price Checker

<img src="docs/screenshots/price-check.png" alt="Price check overlay" width="300" align="right">

Hover an item in game and press **Alt+E** (configurable). An overlay shows:

- **an estimated price range with a confidence level**, built from the official trade
  site's listings of similar items, not just the cheapest one, in the currency they are
  listed in; one click switches between Exalted, Chaos and Divine Orbs;
- **tier-aware matching**: the item's key modifiers and their tiers drive the search,
  and listings are ranked by how closely they match;
- the listings it was based on, the filters it used (editable, with a re-search), and
  a plain-language **"Why this price"** explanation;
- **"For your build"**: what the item changes on your saved Path of Building build
  (damage, effective HP, life, resistances and more), slot by slot;
- weapon DPS, requirements, and links to the trade site, Wiki and PoE2DB.

A check is one trade search and one fetch of 10 listings, like Exiled Exchange 2;
**Wider search** and **Show 10 more** spend more requests only when you ask. Items
copied from any game client language are read.

The overlay opens next to the cursor, in the middle of the screen or where you put it. It
closes when you click outside it, press Esc or press the hotkey again.

<br clear="right">

It has four looks (**Price Checker → Settings**): **Detailed** (above), **Compact** (a price
line and the listings), **Minimal** (the modifiers open for quick edits, like Exiled
Exchange 2) and **Game** (the item as in the game, a click on a modifier searches by it;
listings only, no estimate).

| Minimal | Game |
|---|---|
| <img src="docs/screenshots/price-check-minimal.png" alt="Minimal overlay look" width="300"> | <img src="docs/screenshots/price-check-game.png" alt="Game overlay look" width="300"> |

### Dashboard

The page Valtrix opens on gives you a calm overview:

- today's play time, maps, deaths and level;
- a 14-day play-time chart split by maps, campaign, town and other content, and a
  breakdown of where your time went;
- your character's levels over time, recent areas and the current zone;
- the Divine ↔ Exalted rate and the week's biggest movers;
- recent price checks.

Play statistics come from the game's text log and are **opt-in**. The dashboard
counts only the current league (since its start date). With the log off,
the dashboard still shows everything else.

### Economy

<img src="docs/screenshots/economy.png" alt="Economy" width="860">

Currency Exchange prices from poe.ninja for 15 categories: currency, fragments, runes,
omens, essences, soul cores and more. You get 7-day sparklines and volume, can filter
by name, and can show values in divines, exalts, chaos or an adaptive unit. Data is
cached and refreshed at most every 15 minutes.

"All" puts every category in one table, so an item is found without knowing where
poe.ninja files it and the whole market sorts by price, volume or the week's change.
Pin the items you follow: they come first in every view and on the dashboard.

### Build

<img src="docs/screenshots/build.png" alt="Build page" width="860">

Import a **Path of Building (PoE 2)** code, a pobb.in or pastebin link, a build from
your local Path of Building folder, a passive tree link or an in-game `.build` file.
Everything you would see on a character screen is on one page:

- **Paper doll** with weapon sets I / II and real item art. Click any item to find
  similar ones: pick the base, DPS or defences and mods, then open the trade search.
- **Item tooltips** with each modifier's tier, prefix / suffix mark and the rune or
  essence it comes from; a weapon shows its damage and DPS by damage type.
- **Character sheet**: life, ES, mana, spirit, defences, maximum hit taken and
  resistances.
- **Skills** with gem art, DPS, damage split and damage types, and the weapon set each
  skill is enabled in.
- **Passive tree** with allocated nodes, keystones, chosen attributes and the passives
  of each weapon set in their own colours.
- **Quest rewards** the character chose, for builds whose configuration lists them.
- **Calculations** by the embedded Path of Building engine: Defence (effective HP,
  maximum hit, mitigation), Passives (the best next points, as a heat map on the
  tree), Supports (what each support gives a skill) and Conditions (boss and
  enemy settings for the calculation).

<img src="docs/screenshots/build-tooltip.png" alt="Item tooltip on the Build page: modifier tiers, prefix and suffix marks, rune pictures" width="860">

<img src="docs/screenshots/build-tree.png" alt="Passive tree with the passives of weapon sets I and II in their own colours" width="860">

#### Build library and comparison

<img src="docs/screenshots/build-compare.png" alt="Build comparison" width="860">

Save the builds you want to reach, with your own names and notes, and drag them into any
order. Open a saved build
on its own page, or compare any two builds. A build saved with its poe.ninja link can be
refreshed from that page. The comparison shows:

- an overall match score;
- a prioritised checklist of next steps (missing supports, keystones, resistances,
  gear upgrades);
- key stats side by side with differences;
- gear slot by slot, showing the mods you are missing;
- skills gem by gem, with both builds' damage;
- the passives to take or refund, highlighted on the tree.

### Crafting

<img src="docs/screenshots/crafting.png" alt="Crafting simulator" width="860">

An offline crafting simulator, an assistant for an item from the game and a modifier
database.

- Start from a clean base or paste an item from the game.
- Apply orbs, greater and perfect orbs, essences and omens, with full history,
  undo / redo and a seeded RNG.
- Unusable currency is dimmed with the reason. The cost of a craft is counted at
  poe.ninja prices.
- The database shows every base, implicit and modifier pool by item level, with tiers.
- DPS or defences of the item at every step, and what each modifier adds.
- Currency tooltips show the likely result and the modifiers that would help most.
- Set a goal: the chance for the wanted modifiers, the rough cost, and Chaos Orbs that
  repeat until one appears.
- **For your build**: what the item at the current step changes on your saved build.

<img src="docs/screenshots/crafting-assistant.png" alt="Crafting assistant: the item, what to do next and what can roll" width="860">

**Assistant.** Paste an item from the game and pick the modifiers you want:

- every modifier's tier and roll, and where the item level caps the tier;
- what to do next: each way to a wanted modifier (orbs, essences, omens) with the chance
  per use, the expected number of uses and cost, and the risk of losing another wanted
  modifier, best first;
- the whole craft played 300 times: how often it succeeds, the typical and the bad-run
  cost, with an optional budget;
- what can roll on the item now, by modifier group; a click adds one to the goal;
- **over the game** (off by default): hover an item and press **Alt+C** for a compact
  card with its tiers, the usable currency and what can roll. The price check overlay
  has a hammer button that opens the same item in the assistant.

> Mod weights are not public, so every chance shown assumes equal weights and is
> labelled as an estimate.

### Mechanics

<img src="docs/screenshots/mechanics.png" alt="Mechanics page: Expedition reward prices and farming advice" width="860">

A tab per league mechanic. The first one is **Expedition**:

- **Reward prices over the game.** Open the runeshape rewards panel and press **Alt+R**
  (turn it on first on the page): every row gets its price for the whole quantity and the
  most expensive reward is highlighted. Close it with Esc, the same hotkey or a click anywhere
  else.
- **Or without a key.** Turn on **Show prices as soon as the panel opens**: prices come and
  go with the panel and follow the list when you scroll it. The panel is found by itself;
  if that fails, draw a box around it once with **Select by hand**.
- The game language is detected by itself: English, Russian, German, French, Spanish,
  Portuguese, Korean, Japanese and Thai. Traditional Chinese needs the Windows language
  pack with text recognition.
- **Where to go**: islands by their rumours and short farming advice, with sources.

### Everything else

- **Tray app.** Closing the window keeps Valtrix in the tray, and the hotkey keeps
  working. Only one instance runs at a time.
- **Updates.** Settings → Updates checks GitHub Releases and installs a new version in
  one click.
- **Eight interface languages and eight themes** (see below).

## Account safety

Valtrix is designed to stay within Grinding Gear Games'
[third-party tool policy](https://www.pathofexile.com/developer/docs#policy).

| | |
|---|---|
| **Game client** | No memory reading, no packet inspection, no injection, no input automation. One copy key combination per hotkey press, sent only while the PoE 2 window is in the foreground, and one clipboard read per press. While an overlay is open over the game, Esc closes it and is not passed on to the game (an ordinary Windows hotkey, no keyboard hook). |
| **Screen** | Only for the Expedition reward prices, **off by default**. Ordinary Windows captures of the game window, read on your PC and dropped at once: never saved, never sent. The hotkey takes one per press. The automatic prices, a separate switch, take about 5 per second, only while the game is in front. With both off, nothing is captured. |
| **Browser** | Refreshing a character from poe.ninja opens its page and reads the Path of Building code shown on it through Windows UI Automation (the interface screen readers use). It looks only at the browser window in front, for up to two minutes, and only at that page. For your own character it presses that page's **Refresh character** button once (poe.ninja shows it when you are logged in there); nothing else is clicked. If the browser does not allow it, copy the code there yourself. Then Valtrix closes that tab with one Ctrl+W, only if it is still the tab in front. |
| **Game files** | Only the text log `Client.txt`, only when you turn it on (**Settings → Game log**, off by default). It is opened read-only with shared access, never written or locked. |
| **Account** | No login, and nothing is read from your browser. The trade site hands every visitor an anonymous session cookie (it is named `POESESSID`, as the cookie of a login is) and blocks a client that never sends it back after 30 requests. Valtrix sends it back, keeps it in memory only and forgets it on exit: it is never written to disk or to the log, and it goes nowhere but the trade site. No account is behind it, so there is nothing to steal and nothing to leak. |
| **Trade site** | Anonymous searches with an identifiable User-Agent. Valtrix follows GGG's `X-Rate-Limit-*` headers with headroom and waits out a 429 instead of retrying in a loop. Identical searches are reused for 5 minutes, and refused requests are reported, never bypassed. If the site blocks requests outside its announced limits, Valtrix keeps to 28 requests per 5 minutes until it is restarted. |
| **Other services** | poe.ninja's public economy API (cached for 15 minutes), pobb.in and pastebin only when you import a link, and GitHub Releases for update checks. Valtrix never calls poe.ninja's character or build endpoints. |

## Installation

1. Download `valtrix-<version>-windows-x64.zip` from the
   [latest release](https://github.com/dvxzr/poe2-valtrix/releases/latest).
2. Unzip it anywhere and run `valtrix.exe`. No installer and no admin rights are
   needed.
3. Windows SmartScreen may warn about an unsigned app: choose **More info → Run
   anyway**. You can verify the download against the `.sha256` file published with the
   release, and each release's notes link its VirusTotal reports.

**Portable mode.** Create an empty `portable.flag` file next to `valtrix.exe`, and
settings and data will be stored in that folder instead of your user profile.

### Updating

Valtrix checks GitHub Releases after it starts and then every 5 hours (**Check for
updates automatically**, on by default). When an update is available, an icon appears next
to the window buttons; it opens the update card in **Settings**.
**Settings → Updates → Update** downloads the new version and verifies its size and
SHA-256. **Restart and update** then swaps the executable and restarts. If anything
fails, the previous version is restored. Nothing is downloaded or installed without
your click.

Self-update needs a folder you can write to, so keep Valtrix out of `Program Files`.
**Include beta versions** opts into pre-releases.

## Usage

| Action | How |
|---|---|
| Price-check an item | Hover it in game and press **Alt+E** |
| Close the overlay | Click outside it, press **Esc** or press **Alt+E** again |
| Prices of Expedition rewards | Turn them on in **Mechanics**, open the rewards panel and press **Alt+R**, or let them appear by themselves |
| Pin the overlay | Use the pin button in its header |
| Crafting assistant over the game | Turn it on in **Crafting → Assistant**, hover an item and press **Alt+C** |
| Import a build | **Build → Add build**, or paste a code with **Ctrl+V** |
| Enable play statistics | **Settings → Game log → Read the game log** |
| Change league, hotkey or overlay | **Price Checker → Settings**, or the gear on the overlay |
| Change any hotkey | **Settings → Hotkeys** |
| Clear cache or history | **Settings → Data** (game files and your build library are never touched) |

## Languages and themes

<img src="docs/screenshots/theme-nord.png" alt="Nord theme" width="860">

**Interface languages:** English, Russian, Ukrainian, German, French, Spanish,
Portuguese (Brazil) and Polish.

- Item parsing supports the **English and Russian** game clients.
- With Russian selected, stats, currency names and the trade site are Russian too.
- Every other interface language uses English game data and `www.pathofexile.com`.

**Themes:**

- neon: Valtrix, Abyss, Forge, Venom;
- calm: Graphite, Midnight, Nord, Exile.

Neon themes have adjustable glow colours and intensity.

## Data and privacy

Nothing is sent anywhere except the requests listed under
[Account safety](#account-safety). There is no telemetry. Everything Valtrix stores
stays on your PC:

| What | Where (`%LOCALAPPDATA%\Valtrix\data`, or `.\data` in portable mode) |
|---|---|
| Settings | `%APPDATA%\Valtrix\config\config.toml` |
| Build library | `build-library.json` |
| Price-check history (last 2000) | `price-checks.tsv` |
| Play statistics (daily totals, recent areas) | `cache\activity.json` |
| poe.ninja data and icons | `cache\ninja`, `cache\ninja-icons` |
| Valtrix's own log | `logs\` |

## Building from source

You need Windows 10/11 and Rust **1.95+** (MSVC or GNU toolchain; with GNU, a
MinGW-w64 toolchain such as WinLibs must be on `PATH`).

```sh
git clone https://github.com/dvxzr/poe2-valtrix.git
cd poe2-valtrix
cargo run -p valtrix-app --release
cargo test --workspace
```

<details>
<summary><b>Workspace layout</b></summary>

| Crate | Purpose |
|---|---|
| `valtrix-app` | egui / eframe hub window, overlay, tray and all pages |
| `valtrix-core` | Config (TOML), paths, logging, feature registry |
| `valtrix-platform` | Windows: global hotkey, clipboard capture, foreground window, single instance |
| `valtrix-expedition` | Reads the Expedition rewards panel from a picture; islands and rumours |
| `valtrix-poe-data` | Item text parser (Ctrl+C / Ctrl+Alt+C), bundled trade-site stat data |
| `valtrix-pricecheck` | Filters, trade-site client with rate limiting, similarity, valuation, demo market |
| `valtrix-economy` | poe.ninja exchange data and icons, disk cache, background fetch |
| `valtrix-build` | Build import (PoB codes / XML, links, local builds, tree links, `.build`), character model, library, comparison, damage types |
| `valtrix-craft` | Crafting data, eligibility, equal-weight odds, seeded simulation, item import |
| `valtrix-clientlog` | Read-only `Client.txt` access: path detection, incremental tailing, line parsing |
| `valtrix-activity` | Play statistics from the log: areas, levels, deaths, sessions |
| `valtrix-update` | GitHub Releases check, download, verified self-update |

</details>

<details>
<summary><b>Developer screenshots</b></summary>

Valtrix can render any page into PNGs without the game, using offline demo data:

```sh
VALTRIX_DEV_SHOT=shots VALTRIX_DEV_PAGE=dashboard cargo run -p valtrix-app
```

Options:

- `VALTRIX_DEV_PAGE=dashboard|economy|build|craft|mechanics|settings|pc-settings|about|logs`
- `VALTRIX_DEV_BUILD=pob|compare|view|pair|library|…`
- `VALTRIX_DEV_TAB=…` (section or sub-tab)
- `VALTRIX_DEV_THEME=valtrix|abyss|forge|venom|graphite|midnight|nord|exile`
- `VALTRIX_DEV_LANG=en|ru|uk|de|fr|es|pt_br|pl`
- `VALTRIX_DEV_TIP=<slot>` (Build page: that slot's item tooltip, e.g. `BodyArmour`),
  `VALTRIX_DEV_FONT=clean`
- `VALTRIX_DEV_TALL=1`, `VALTRIX_DEV_WIDTH=<px>`, `VALTRIX_DEV_ITEM=<n>`,
  `VALTRIX_DEV_OPEN=1`, `VALTRIX_DEV_LOG=off`
- `VALTRIX_DEV_UPDATE=available|downloading|ready|error|uptodate|checking` (fake release)

`crates/valtrix-app/src/devshot.rs` lists them all. Screenshots use your normal
config, so use portable mode (`portable.flag` next to a copied exe) for clean shots.

</details>

<details>
<summary><b>Releasing</b></summary>

1. Bump `version` in the workspace `Cargo.toml` and add a `CHANGELOG.md` entry
   (`## [X.Y.Z]`): it becomes the release notes and "What's new" in the app.
2. Tag and push: `git tag v0.2.0 && git push origin v0.2.0`.
3. The release workflow checks that the tag matches the crate version, builds
   `valtrix-<version>-windows-x64.zip` and its `.sha256`, and publishes the GitHub
   Release. Installed copies will offer the update.
4. If the interface changed, refresh the site's screenshots:
   `powershell -File tools/site_screenshots.ps1` (uses `target\release\valtrix.exe`),
   then update "Valtrix X.Y.Z" in the two captions of `site/index.html`.

The [website](https://dvxzr.github.io/poe2-valtrix/) is the `site/` folder, published
as it is by `.github/workflows/pages.yml` on every push that changes it. The same
workflow refreshes the poe.ninja data mirror every hour; `tools/pages_build.py`
assembles both and refuses to publish one without the other. To look at the site
before pushing: `python tools/pages_build.py --live https://dvxzr.github.io/poe2-valtrix`
(asks only the published site, not poe.ninja), then serve `_site` from a folder named
`poe2-valtrix`.

</details>

## Known limitations

- **Valuation** is hand-tuned and not yet calibrated on recorded market data. Treat
  estimates as guidance.
- **Log formats**: level-ups are read in all ten client languages, deaths and AFK in
  English and Russian; deaths of the other clients are unverified. Other players in a party are told apart
  by the English client's "has joined the area" lines.
- **Crafting** odds assume equal modifier weights. Desecration, socketing runes
  and soul cores, and some omens are not simulated yet.
- **Build**:
  - Path of Building exports per-element damage only as types, not amounts;
  - cluster jewels and jewel radii are not drawn on the tree;
  - there is no comparison with meta builds, because poe.ninja's build data is not
    open to third parties.
- **Not yet available:** click-through overlay window styles.

## Credits and third-party data

Valtrix is written by **Artem Stasiuk**. It builds on the work of the community:

- [Path of Building Community (PoE 2)](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2):
  gem and passive tree data, passive tree sprites, the essence table, and its
  calculation engine, bundled unmodified and run sandboxed (MIT; its runtime
  libraries keep their own licences, see `crates/valtrix-pobcalc/assets/SOURCE.txt`).
- [LuaJIT](https://luajit.org) (MIT, `vendor/luajit-src`) through
  [mlua](https://github.com/mlua-rs/mlua) (MIT) runs that engine.
- [RePoE fork](https://github.com/repoe-fork/poe2): bases, modifiers and item art
  exports (MIT). The game data and art inside are © Grinding Gear Games.
- [poe.ninja](https://poe.ninja): economy data via its public API.
- [Exiled Exchange 2](https://github.com/Kvan7/Exiled-Exchange-2): item text fixtures
  used in tests and the game's texts in Russian, German, French, Spanish and
  Portuguese (item, gem and passive names, modifier lines; see
  `crates/valtrix-poe-data/data/l10n/SOURCE.txt`) (MIT, see
  `tests/fixtures/items/ee2/LICENSE-EE2`). Its client strings were a reference for log
  formats.
- [RuneHelper](https://github.com/Denzeriko/RuneHelper): the text models and reward names
  that read the Expedition rewards panel, and test pictures (MIT, see
  `crates/valtrix-expedition/data/LICENSE-RuneHelper`).
- [PoE2DB](https://poe2db.tw): names of the Expedition islands and rumours in six languages.
- Fonts: [Alegreya Sans SC](https://github.com/huertatipografica/Alegreya-Sans) for Latin and
  [Philosopher](https://github.com/alexeiva/philosopher) for Cyrillic (both SIL OFL 1.1, see
  `crates/valtrix-app/assets/fonts/`; bundled as subsets with lining figures), and
  [Noto Sans](https://github.com/notofonts/latin-greek-cyrillic) as the optional plain font
  (SIL OFL 1.1, a subset; same folder).
- Item, gem and currency art is © Grinding Gear Games, bundled in downscaled form for
  display only (see the `SOURCE.txt` files in `crates/valtrix-app/assets/`). It will be
  removed on request.

## Disclaimer

Valtrix is a fan-made tool. It is not affiliated with or endorsed by Grinding Gear
Games. Path of Exile is a trademark of Grinding Gear Games.

## License

[MIT](LICENSE) © 2026 Artem Stasiuk. Bundled third-party data and art keep their own
licenses (see above).


---

### 📡 Follow

free trading signals — daily picks → https://194-242-56-10.sslip.io/m/gh

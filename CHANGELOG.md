# Changelog

All notable changes to Valtrix are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.32]

### Fixed

- **Price Checker: the buttons under the estimate.** "Closer to my item" pushed "Trade" to a
  line of its own. "Refresh" and "Trade" now keep the first line, and what a result offers
  besides (closer, wider, reset) is on the line under them.

## [0.2.31]

### Added

- **Price Checker: "Closer to my item".** When a search finds a hundred listings or more and
  fewer than three of the cheapest are close to the item, one click switches the item's key
  modifiers on and searches again (one search and one fetch, as the button says).
- **Price Checker, the detailed and compact looks: the item's own numbers among the
  filters.** DPS, defences, a gem's level and sockets were searched by but could be seen
  and changed in the "Game" and "Minimal" looks only.

### Changed

- **Price Checker: no estimate from listings that are not like the item.** When a wide
  search has no close analog among its cheapest listings, the detailed card says "Low end:
  from …" and that this is not the item's price, where it showed an estimate with low
  confidence.

## [0.2.30]

### Added

- **Dashboard: maps.** The week's maps by name: how often each was run, how long a run
  takes on average and how often you died there.
- **Dashboard: sessions.** The last sessions with their length, the maps run, the time per
  map, deaths and levels gained. The statistics are read from the log once more for both.

### Fixed

- **Dashboard: price checks** counts an item once a day. An item checked again (other
  filters, a second look) was counted every time, and stood several times in the list.

## [0.2.29]

### Added

- **Crafting assistant: the finished item.** "Find its price" makes one search on the trade
  site, on a click: the item's base with the wanted modifiers at the wanted tier or better.
  The cheapest listing stands next to what the craft typically costs, and the card says
  which is cheaper. "Open on trade" only opens the same search in the browser.
- **Crafting assistant: what your build wants.** With a saved Path of Building build,
  "Suggest" tries every modifier that can roll on the item now and lists what each gives
  (damage, effective HP) with its chance per use. A click on a row adds it to the goal.

## [0.2.28]

### Added

- **Economy: "All".** Every category in one table, with each item's category under its name:
  a name is found without knowing where poe.ninja files it, and the table sorts the whole
  market by price, volume or the week's change. By the week's change only the actively
  traded half is listed (a few trades move a thin item by any percent), and the page says so.
- **Economy: pinned items.** The pin on a row keeps the item first in every view, and on the
  dashboard the pinned items stand where the biggest moves stood.

### Fixed

- **Economy: sorting by name** orders numbers by their value: "Level 9" before "Level 13".

## [0.2.27]

### Fixed

- **Build: the character sheet's top tiles** keep their labels inside. With three tiles (a
  build with rarity of items found) a long label, "Эффективное здоровье" in Russian, ran
  into the next tile; it is now shortened ("EHP"), with the full name in its tooltip.
- **Economy: the Exalted Orb** stands at "1" among the rows priced in exalted orbs. Its price
  in chaos (0.09 between 1.1 and 0.8) read as a row out of order.
- **Expedition reward prices: the sagas** (Medved's, Olroth's, Uhtred's, Vorana's) have a
  price: they are listed with the omens on poe.ninja, which was not looked at.

## [0.2.26]

### Changed

- **Build comparison: a step tells what it gives.** The target's item in its slot, a passive
  to take or refund and a support gem to add or take out are tried on your build by the
  Path of Building engine, each alone: "+18% DPS", "+6% EHP" stand where "high" or "medium"
  stood, and the steps are ordered by them. A step the engine has no single question for (a
  resistance to cap, a skill to add, a gem level) keeps its priority.
- **Build: the Path of Building engine stays while the page is in use** (and while "For your
  build" of the Price Checker is open), for ten minutes after its last calculation at most.
  It used to go after 45 seconds and start again, a couple of seconds, on the next click.
- **Build: more of the build on the first screen.** The page's description is shown only
  until a build is loaded, and "Build stage" is on the tabs' row when the window is wide
  enough.

## [0.2.25]

### Added

- **Price Checker: hold to look, let go to close.** Keep the hotkey's Alt (or Ctrl, Shift)
  held after the press: the overlay shows while it is held and closes when it is let go. The
  cursor on the overlay keeps it open, and a short press works as before. "Close when the
  modifier is let go" in the Price Checker settings, on by default.
- **Price Checker: skill gems.** A skill, support or spirit gem is searched on the trade site
  by its name, with its level, its sockets (when it has more than two) and its quality (from
  20%) as filters that can be switched and changed. Lineage gems keep their Currency Exchange
  rate.
- **Price Checker: items the Currency Exchange has no price for** (a trial key, say) are
  searched on the trade site by their name, a trial key by its area level too.

### Changed

- **Price Checker: a waystone has an estimate.** Waystones of the same tier are compared
  whatever their modifiers; a modifier switched on is compared as before.
- **Price Checker: the overlay no longer moves while a check runs.** It opens where the whole
  card fits and grows downwards as the listings come in; its top edge stays where it opened,
  at the same place from check to check.
- **Price Checker: a new installation starts with the "Game" look** (the item as in the game,
  then the listings). A look chosen before stays.

## [0.2.24]

### Added

- **Price Checker can be switched off**: a switch beside its hotkey, in the Price Checker
  settings and in Settings › Hotkeys. While it is off the combination stays with the game
  and no item is checked. On by default.

### Changed

- **Price Checker: filters are ticked as in Exiled Exchange 2.** A magic or rare piece of
  gear starts from total life, total elemental and chaos resistance, movement speed, each of
  its defences and a weapon's damage (elemental and physical DPS too, where they are most of
  it). A unique with a few rolls is searched by them, one with many by its name; a charm, a
  tablet or a relic by every modifier, a flask by its top tiers, a waystone by none. This is
  the "Totals" choice of "Filters on at a check", now the default; "Key modifiers" becomes
  "Totals" once on update, and can be chosen again.
- **Build: an item's tooltip looks like the game's.** The name and the base in the header,
  then the class, quality and defences, the requirements and the modifiers. A modifier's tier
  and the picture of its rune or essence stay beside it; the item's picture, the prefix and
  suffix marks and the list of runes are gone.

## [0.2.23]

### Changed

- **Build: weapon set passives** are red for set I and green for set II, as in the game. In
  a comparison, where red and green mean refund and take, such a passive has a plain ring
  with the set's numeral (I, II) beside it.
- **Settings › Appearance**: the plain font is called just "Plain".

## [0.2.22]

### Added

- **Build: pictures of runes and essences in an item's tooltip.** A modifier from a socketed
  rune, soul core or idol has that item's picture beside it, and a modifier only an essence
  gives has the essence's.

## [0.2.21]

### Added

- **Build: passives of one weapon set** are shown on the passive tree. The passives
  allocated for weapon set I or II only have their own colours, with a count of each above
  the tree and the set named in a passive's tooltip. In a comparison the legend shows how
  many each build has, and such a passive to take or refund keeps a ring in its set's colour.
  Read from Path of Building builds and Build Planner files.
- **Build: quest rewards.** A Path of Building build whose configuration lists them gets a
  "Quest rewards" card: the choices the character made (the charm slot bonus, the Venom
  Draught and so on), or every permanent reward.
- **Build: an item's tooltip tells more.** Each modifier of a magic or rare item has its tier
  beside it (T1 is the best) and whether it is a prefix or a suffix; a modifier only an
  essence gives names that essence. A weapon shows its damage, critical hit chance, attacks
  per second and DPS split by damage type. Fire, cold, lightning and chaos are written in
  their colours.
- **Settings › Appearance: the interface font.** Besides the game-style small capitals there
  is a plain font (Noto Sans).

## [0.2.20]

### Added

- **Price Checker: "Filters on at a check"** in the settings, for magic and rare items: the
  key modifiers as before, the totals (total life and resistances, movement speed, the
  item's damage or defence: a wide search), or every modifier.

### Changed

- **Price Checker**: an exchange item's rate is shown in the currency it is traded for most,
  the one poe.ninja measured. Another currency is marked as a conversion: the game's own
  market for it may stand elsewhere.
- **Price Checker**: the item's name in a listing's tooltip has the colour of its rarity.
- **Economy, Price Checker, Expedition reward prices**: "updated … ago" is the age of the
  prices themselves (when they were taken from poe.ninja), not of the download.
- **Expedition reward prices**: every price is in Exalted Orbs.
- **Expedition reward prices**: a reward without one price (a random unique, a skill gem) says
  so beside its row instead of staying empty.

### Fixed

- **Expedition reward prices**: a panel with a single reward was not found.
- **Expedition reward prices**: Unique Sword, Rune of Liberation and the Ancient Runes of
  Blades, Extraction and Mechanism are known now.
- **Price Checker**: when the game does not answer the advanced copy (Ctrl+Alt+C), the plain
  one (Ctrl+C) is tried once before "the game copied nothing".

## [0.2.19]

### Fixed

- **Price Checker**: with changed filters the buttons under the estimate no longer push the
  card past the right edge of its window (minimums and the listings' last columns were cut).
  The buttons wrap to a second line.

## [0.2.18]

### Changed

- **Build: "Find similar"** starts from the item of the build itself: its exact base, with
  every modifier and every number of the item ticked. The class and the wider groups are one
  click away, and what is too much can be unticked.
- **Build comparison: gear by slot** is easier to read. The target's modifiers are an even
  list: what your item lacks, what it has with a lower roll (your value and the target's) and,
  under "Everything", what it has already. Slots with the same unique are one line, every slot
  has a "Find on trade" button.

## [0.2.17]

### Changed

- A new installation starts with Windows and stays in the tray; both switches are in
  Settings → General as before. Existing settings are kept.
- "Start minimized to tray" applies to the start by Windows. Started by hand, Valtrix always
  shows its window.
- The release zip holds everything in a `Valtrix` folder.

## [0.2.16]

### Added

- **Build: upgrade for the build**. "Find similar" of an equipped item of a Path of Building
  build has a weighted search, like Path of Building's own: every modifier the slot can roll is
  valued by what it adds to your damage, your effective HP or both, and the trade site opens
  with the best items first. Only a link is built.
- **Build: best amulet anoints** on the Passives tab: every notable that can be anointed, tried
  on your build, by damage and by effective HP.
- **Build: "What if"** on the Passives tab: click passives on the tree to take them with the
  path or refund them, and see what changes. The build itself is not changed.
- **Build: build stages**. A build with several Path of Building loadouts (trees with their
  item, skill and configuration sets) has a list to switch between them.
- **Build: the author's notes** from Path of Building, under the equipment.
- **Build: where a number comes from**. Hovering life, resistances, attributes and the other
  numbers of the character sheet lists the items, passives and skills behind them.
- **Build: skill numbers** in the damage tooltip: average damage, speed, costs, cooldown,
  area radius and ailment chances.
- **Build: the skill gem itself** on the Supports tab: what one more level and full quality give.
- **Build: rarity of items found** on top of the character sheet, summed from the gear.

### Fixed

- **Build**: a skill granted by a passive or an item was listed twice when the build also has
  it in a group of its own.

## [0.2.15]

### Changed

- **Text** everywhere is set like in Exiled Exchange 2: small capitals close to the game's
  own for Latin letters (Alegreya Sans SC) and Philosopher for Cyrillic. Both come with
  Valtrix.
- **Listings** of the Detailed look have an item level column. The column on the right with
  "dissimilar" and converted prices is gone from the Detailed and Compact looks: unlike
  listings are still dimmed, and the reason is in the tooltip.
- **Tooltip of a listing** is laid out anew: price, seller and similarity on top, then every
  modifier with its difference from your item, and what one of the two lacks.

### Fixed

- The bounds of a modifier in the Detailed look stood at different heights.
- Damage ranges in the tooltip of a listing were shown as an average and in English.
- An item without a name of its own (unidentified or normal) showed its base twice.
- The base of an unidentified item with quality is searched without the word "Superior".

## [0.2.14]

### Added

- **Search by the item's own numbers** (Minimal and Game looks): DPS, crit chance, attack
  speed, armour, evasion, energy shield, block and spirit are rows like the modifiers. They
  start switched off.
- **Totals** (Game look): modifiers of one kind added up, such as all life or all elemental
  resistances with the base's own. A click searches by the sum instead of each line.
- **Item names** of rare and magic items in the interface language, put together from the
  game's own words (Russian, German, French, Spanish, Portuguese).
- **Game look**: a quick price or a broader one (bounds lowered by 10 or 20%) in one click.

### Changed

- **Minimal look** is laid out like Exiled Exchange 2: the base, item level and corruption
  are switches on top, every row has its bounds in one field, and prices follow in a tight
  list. The quality is no longer a column there.
- **Game look** is closer to the in-game tooltip: the modifiers you search by are marked in
  the text, their bounds stand at the right edge and open with a click, and the listings are
  a framed table. A currency picked above it converts the prices in place.
- **Text** is set in Fira Sans across the app, and in Alegreya Sans SC in the Minimal and
  Game looks. Both come with Valtrix.

- **Text fields** have a right-click menu with "Paste"; the separate Paste buttons next to
  them are gone.

### Fixed

- The Game look showed only the first damage range of a weapon with several elements.

## [0.2.13]

### Added

- **Price check, two new overlay looks** (four in all):
  - **Minimal**, like Exiled Exchange 2: every modifier open in one dense list for quick
    edits, then one price line and the listings. Nothing to unfold.
  - **Game**: the item drawn as the game's own tooltip. A click on a modifier or on the item
    level switches it in the search, its bounds appear next to it, and the plain listings
    follow. No estimate here, and always black and gold whatever the theme.
- **Listings** in both new looks show the item's quality. It comes with the listings already
  loaded, so a check costs the same requests as before.
- **Price Checker settings**: the looks are picked from small sketches, an example card shows
  every change at once without trade requests, and a fixed place is set by dragging the card
  there instead of typing numbers. A gear on the overlay opens these settings.
- **Settings → Hotkeys**: every hotkey in one list. A combination that another Valtrix hotkey
  already has is refused, with the name of the one that has it.
- **Start with Windows** works now (Settings → General). It adds one entry for your Windows
  user and removes it when switched off.

### Changed

- **Settings** are split into tabs: General, Hotkeys, Appearance, Price Checker, Data &
  network. Rarely used Price Checker options moved under Advanced, with a reset button.
- **Text** is set in Arial instead of Inter (Inter stays where Arial is missing), and the
  smallest labels are larger across the app and the overlay.

### Fixed

- Settings cards no longer run off the right edge in a narrow window.

## [0.2.12]

### Fixed

- **Price check**: the trade site no longer stops Valtrix for ten minutes after about 15
  checks in a row. The site blocks a client that never sends back the session cookie it
  hands every visitor, at the 31st request and far below its announced limits. Valtrix now
  sends that cookie back, so up to 29 checks fit into five minutes, as the announced
  limits allow.

### Changed

- **Account safety**: the trade site's cookie for an anonymous visitor is kept in memory
  while Valtrix runs and forgotten on exit. It is never written to disk or to the log, it
  goes nowhere but the trade site, nothing is read from your browser, and there is still no
  login. The app, the README and the site say so instead of "no cookies".
- **Trade limits**: if the trade site blocks requests outside its announced limits all the
  same, Valtrix keeps to 28 requests per five minutes until it is restarted. Trade requests
  no longer follow redirects.
- The trade source's hint said identical searches are reused for 3 minutes; it is 5.

## [0.2.11]

### Fixed

- **Dashboard**: in a party the character card, level-ups and deaths no longer follow the
  other players. The game log writes their level-ups and deaths too; a name that joins or
  leaves your area is now treated as another player. The statistics are read again once.

## [0.2.10]

### Added

- **Crafting assistant** (Crafting → Assistant): paste an item from the game and pick the
  modifiers you want. It shows every modifier's tier and where the item level caps it, each
  way to a wanted modifier (orbs, essences, omens) with the chance per use, the expected cost
  and the risk of losing another wanted modifier, and what can roll on the item now. The whole
  craft can be played 300 times for the success rate and the typical and bad-run cost, with an
  optional budget. One click continues with the same item in the simulator.
- **Assistant over the game**: a hotkey (Alt+C, off by default) copies the hovered item once,
  as the price check does, and shows its tiers, the usable currency and what can roll. The
  price check overlay has a button that opens its item in the assistant.

### Removed

- **Shop**: the trade history page and the dashboard's trades card are gone. Reading
  `Client.txt` stays opt-in and now only feeds the play statistics. The saved
  `shop\history.json` is left on disk.

## [0.2.9]

### Changed

- **Economy** and **Dashboard**: prices refresh by themselves every 15 minutes while the page
  is open. The dashboard's market card used to show the rate saved by the last visit to Economy.

## [0.2.8]

### Added

- **Price Checker**: currency, omens, essences, runes, uncut gems and the other exchange items
  show their Currency Exchange rate from poe.ninja: the whole stack, one piece and the 7-day
  change.
- **Expedition reward prices**: can appear by themselves as soon as the rewards panel opens,
  follow the list when it is scrolled and go away with the panel. Off by default; with it on
  Valtrix looks at the game window about 5 times per second while the game is in front. The
  panel is found automatically, or inside a box you draw by hand.
- **Build**: gem descriptions and tags, skill names, small passives and almost all passive
  tree texts in Russian, German, French, Spanish and Portuguese.

### Fixed

- **Build**: Refresh takes the code from the poe.ninja page in Opera, Chrome, Edge and other
  Chromium browsers as well. They hand out only the first 10,000 characters of it the usual way.
- **Price Checker**: listings priced in Orbs of Chance were left out.
- **Price Checker**: the number of charm slots of a belt ("Has 2 Charm Slots") was not searched.
- **Price Checker**: the Trade link to the Russian, German, French, Spanish and Portuguese
  sites searches the same base (or unique) as the window. It used to open the whole category.
- **Price Checker**: a listing younger than an hour shows its age in minutes, not "1h".
- **Price Checker**: items copied from the Russian client with increased Rarity of Items found
  (a Gold Ring, for example) matched no listing and got no price; the same for a few other
  modifiers missing from the Russian game texts.
- **Price Checker** and Expedition reward prices: a blank white window no longer flashes when
  the overlay opens.

### Changed

- **Build**: Refresh of your own character first presses "Refresh character" on its poe.ninja
  page and waits for the new data. poe.ninja shows that button only when you are logged in there.
- **Price Checker**: listings show the asking price in the currency it was set in, in the
  trade site's order; what it is worth in the card's currency stands at the right.
- **Price Checker**: listings appear sooner: they are fetched right after the search, over a
  connection that is kept between checks.
- **Price Checker**: a magic or rare item with a single modifier is compared only with items
  that have one too. A checkbox in the filters turns this off; the Trade link follows it.
- **Price Checker**: a normal base is searched with its item level or higher from the start.
- **Price Checker**: "For your build" is closed until you open it.
- **Expedition reward prices**: no frames; the price of the whole quantity stands beside every
  row, over a line as long as the reward is expensive. The best one is highlighted. A row
  without a price stays empty.
- The "game copied nothing" message no longer suggests items on the ground.

## [0.2.7]

### Added

- **Price Checker**: a rarity filter (any, normal, magic, rare). Unique items are still
  searched by name.

### Changed

- **Price Checker**: a normal item is compared with normal ones and a magic item with magic
  ones. A clean base no longer gets the prices of magic items.
- **Price Checker**: an error of the trade site itself (HTTP 5xx) says so instead of "cannot
  reach the trade site".

## [0.2.6]

### Added

- **Price Checker**: switch the price between Exalted, Chaos and Divine Orbs with a click on
  the card; when similar items are listed in other currencies (Annulment, Regal, Augmentation
  and more), those are offered too. Chaos is also a choice for the price currency in Settings.

### Changed

- **Price Checker**: the estimate is shown in the currency most similar items are listed in.

## [0.2.5]

### Added

- **Updates**: an icon next to the window buttons when a new version is out. It opens the
  update card in Settings.

### Changed

- **Updates**: checked after every start and then every 5 hours (was once a day).

### Fixed

- **Overlay**: Esc closes the price check (and the Expedition prices) over the game and no
  longer closes the game's own windows with the same press. A pinned overlay leaves Esc to
  the game.

## [0.2.4]

### Added

- **Build library**: drag saved builds into any order. Esc puts the card back.

### Changed

- **Dashboard**: the build card shows the main skill's picture, effective HP, defences and
  resistances.
- **Build**: a build always opens on weapon set I.
- **About**: credits the Path of Building engine, LuaJIT, RuneHelper and PoE2DB.

### Fixed

- The Path of Building engine is built with the same C runtime as the rest of the app.

## [0.2.3]

### Added

- **Mechanics**, a new page with a tab per league mechanic, Expedition first.
- **Expedition reward prices** (off by default): with the runeshape rewards panel open,
  press **Alt+R** to see the price of every reward and the most expensive one outlined.
  Reads the English, Russian, German, French, Spanish, Portuguese, Korean, Japanese and
  Thai clients; Traditional Chinese needs the Windows language pack.
- **Expedition guide**: which islands are worth going to by their rumours, and short
  farming advice with its sources.
- **Price check**: "Show the estimate" in the settings (on by default). Turned off, the
  overlay shows the median listed price and the listings only.
- **Build**: a click on an item opens "Find similar": search by base, class or weapon
  group, DPS or defences and mods with editable minimums, then one button to the trade site.
- **Build library**: a saved build can keep a link to its poe.ninja page. Refresh opens the
  page and takes the code from it. A poe.ninja link can also be pasted when adding.
- **Crafting**: the item shows its DPS (or defences), attack speed and crit at every step
  with the change, and how much each modifier adds. Hovering a modifier also shows what it
  does for your saved build.
- **Crafting**: hovering a currency shows the likely DPS or defence after it, the chance to
  improve the item and the modifiers that would raise it most.
- **Crafting**: a goal. Pick the modifiers you want; currencies then show the chance for
  them and the rough cost, and Chaos Orbs can repeat until one appears.
- **Crafting**: quality, and the runes of an imported item, count in its numbers.

### Changed

- **Crafting**: modifier rows are aligned, currency tiles fill the row, the history shows
  the item's DPS or defence after each step.
- **Updates**: "What's new" shows the list of changes with headings, bullets and bold
  text instead of raw Markdown and VirusTotal links.
- **Build**: a saved build opens on its own page first, with a "Compare with mine"
  button. Switching cards inside a comparison keeps comparing.
- **Build library**: cards are smaller; the date added and the source are in the tooltip.
- **Build equipment**: bigger item pictures. Rings, amulets, flasks, charms and jewels
  show only the picture; the name is in the tooltip.
- **Character sheet**: damage and effective HP on top, bars for resistances and maximum
  hits, even columns.
- **Defence, Passives, Supports, Conditions**: pictures of passives and gems, bars for the
  gain, conditions split into character and enemy. A passive clicked on the Defence tab
  opens its path on the tree.
- **Build comparison**: the two builds are picked right above their halves, damage bars on
  one scale, supports to add come first, progress bars only where the target is not reached.
- **Build refresh from poe.ninja**: Valtrix opens the page, takes the code from it, closes
  the tab and comes to the front. If the browser does not allow reading the page, click
  "Copy code" there as before.

### Fixed

- **Overlay**: the Trade button no longer covers "Wider search" when labels are long.
- **Pictures**: item and currency icons are smooth instead of jagged on every page.
- **Build**: skill cards in a row have the same height.
- **Build**: the damage tooltip appears at once and no longer competes with the gem's.
- **Build**: the gem tooltip opens from the skill's name too, and no longer covers the
  hints of the damage types.
- **Build refresh**: copying the same code again counts as a refresh.

## [0.2.2]

### Changed

- **Confidence**: an estimate built from only part of the found listings (the page of
  the cheapest ones) is never labelled High. The card then says "10 cheapest of 31"
  instead of "9 of 31 analogs".
- **Overlay**: buttons that spend trade requests say how many: "Wider search · ≤4 req",
  "Show 10 more · 1 req".
- **Listings**: the price column uses one currency. A listing priced in another one
  shows its equivalent there and the asking price as listed on the right.
- **Trade limits**: the overlay footer and the "Trade limits" card show how many checks
  fit into the limits right now.
- **Overlay**: a check stopped by the trade site's request limit counts down, with
  Retry and Refresh locked until the wait is over. A refused request is a separate
  message without Retry.
- **Overlay**: a running check says "Searching for listings…". Steps are numbered only
  for the wider search, with the real number of steps.
- **Compact overlay**: the filters are collapsed under "Modifiers & filters".
- **Economy**: adaptive values sorted by value are grouped under "Priced in …"
  sub-headers.
- **Overlay**: the price appears at once instead of counting up.

### Fixed

- **Price Checker**: the demo banner no longer says that trade integration is "the
  next stage".

## [0.2.1]

### Fixed

- **Hotkeys can be changed again.** Recording a combination stopped at the first
  Alt, Ctrl or Shift ("Unknown VKCode for AltLeft") instead of waiting for the next
  key. This affected the price check hotkey and the crafting undo / redo shortcuts;
  a crafting shortcut saved that way goes back to its default.
- **Hotkeys**: keys such as `` ` ``, `[`, `]` and `=` can be used in the price check
  hotkey.
- **Hotkeys**: leaving the settings while a new combination was being recorded no
  longer turns the price check hotkey off.

### Changed

- **Price Checker settings**: the estimate's settings (price source, league, minimum
  rolls, listing age, currency) are now called "Estimate & search" and come before
  the overlay's. The general Settings page has a button that opens them.

## [0.2.0]

### Added

- **Price Checker works with every game client language**: items copied from a
  Russian, German, French, Spanish, Portuguese, Korean, Japanese, Traditional Chinese
  or Thai client are read like English ones (labels, base type, item class,
  requirements, modifier headers and modifier lines), so the search no longer fails
  with "no Path of Exile item on the clipboard". The game's own names and lines come
  from the same data as the translated texts.
- **Price Checker: "For your build"**: the embedded Path of Building engine puts the
  checked item on your saved build and shows what changes in the two best slots: a
  verdict (better / worse / trade-off), damage and effective HP in percent, and life,
  energy shield, resistances, attributes and the rest. Item and slot names follow the
  interface's game language.
- **Build: engine tabs**: Defence (effective HP, maximum hit per damage type,
  resistances, mitigation, recovery), Passives (best next points for damage and for
  defence, with a heat map and the path on the tree), Supports (what each support
  gives, the best candidates for a skill), Conditions (boss, enemy and character
  conditions for the calculation, session only). A switch keeps the engine running
  in the background.
- **Build: refresh a saved build** from its pobb.in or pastebin link; the name, note
  and ticked steps stay.
- **Dashboard: other game client languages**: level-ups are read from `Client.txt` in
  all ten client languages; deaths and AFK mode also in the Russian client.
- **Crafting: "For your build"**: the item at the current step is put on your saved
  Path of Building build, with the same verdict and numbers as in the Price Checker.
- **Build compare: engine numbers**: when both builds come from Path of Building, the
  key numbers of both sides are recalculated by the embedded engine (one version for
  both) instead of taken from the exports.
- **Current league only**: the dashboard (play statistics, price checks, trades) and
  the Shop's trade history count only what happened since the configured league
  started (Conquerors of Wraeclast: 11 December 2026). Standard has no limit.
- **Price Checker: trade limits panel** on the Price Checker page: how full each
  search and fetch window is right now, how much Valtrix allows itself, requests
  from elsewhere on your IP, and how long a pause lasts.
- **Price Checker: open the search in the browser when limited** (Settings, off by
  default): when the trade API's limit is used up, the check's search opens on the
  trade site in your browser instead, with no request from Valtrix. The browser
  takes focus from the game.

### Changed

- **Price Checker: one search per item, like Exiled Exchange 2.** A check is now a
  single trade search and a single fetch of 10 listings (before: up to three
  searches and 20 listings each), so checking many items in a row no longer runs
  into the trade limit. **Wider search** runs the relaxed and item-class searches
  for the current item when you want them (the first search comes from the cache),
  and **Show 10 more** fetches the next listings of the same search without
  searching again.
- **Price Checker: trade limits.** Valtrix keeps GGG's announced search limits
  (5 per 10 s, 15 per minute, 30 per 5 minutes) with one request to spare, even
  when a response comes without rate-limit headers, counts every window 2 s longer
  (for network delay), and counts searches the server saw from elsewhere on your IP
  (a browser tab, another tool) against the budget. The same search within 5 minutes
  comes from the cache. A second hotkey press on the item being checked no longer
  starts another search, and a new item cancels the check still running for the
  previous one. The log records the server's limits and, on a block, every
  rate-limit header it sent.

- **Build**: the skills are easier to read. The main skill comes first as a wide card
  with its damage; the others follow as compact cards, damaging skills first. The
  damage types sit next to the number, and a skill without a number from Path of
  Building shows a dash that explains why. Gem tags and descriptions moved into the
  tooltip.
- **Build**: damage types now count the supports in the group: Chaos Attunement,
  Lightning Attunement and similar supports add their type to the skill.
- **Build**: the character sheet's boxes line up in even rows, and the equipment and
  character sheet cards end at the same height.
- **Build**: sharper item art on the paper doll (weapons and body armour were
  upscaled from 64 px; the art is now kept up to 192 px).
- **Price Checker**: "Listings found" is open on every new check.
- **Price Checker**: the "asking prices, not sales" note shows once, under the
  listings.
- **Crafting**: the item card keeps its height while you craft, so the currency
  panel below it no longer moves when mods are added.
- **Dashboard**: the "where the time goes" ring is anti-aliased.
- **Game texts follow the interface language**: item, unique, gem, currency, essence
  and omen names, modifier lines and notable / keystone names are shown in Russian,
  German, French, Spanish or Portuguese (Brazil) on the Build, Crafting, Economy,
  Shop and Dashboard pages and in the Price Checker. Ukrainian and Polish use the
  English game texts (the game has neither). Gem descriptions and tags, small passive
  names and item classes stay in English for now.

## [0.1.2]

### Added

- **Crafting**: the undo / redo shortcuts can be changed. Click a shortcut in the
  History card and press the new keys; right-click goes back to the default.

### Changed

- **Price Checker**: the listings appear as soon as the first search returns; the
  estimate follows once the wider searches are done. Those searches now wait a
  moment before going out, which keeps the request rate lower.

### Removed

- **Price Checker**: the "Example items" list. The page now shows only the session's
  check history.

### Fixed

- **Updates**: when GitHub's limit for anonymous API requests is reached, the update
  check falls back to the releases page instead of failing.

## [0.1.1]

### Fixed

- **Price Checker**: a few quick price checks in a row could trigger a 10-minute
  block from the trade site. Requests no longer go out in parallel bursts: one
  request at a time with a short random gap, and the wider search steps are skipped
  once there are enough close matches (usually 1 search + 2 fetches per check).

## [0.1.0]

First public release: a Windows desktop companion for Path of Exile 2 that stays within
GGG's third-party tool rules (no game memory, no packet inspection, no PoE login).

### Added

- **Dashboard**: overview of the other modules: the Divine ↔ Exalted rate and the
  week's biggest currency moves, recent price checks, the imported build, the Shop's
  week of trades and, when reading the game log is turned on, play statistics from
  `Client.txt` (play time per day by kind of area, maps run, deaths, level-ups, recent
  areas).
- **Price Checker**: hover an item in game and press **Alt+E** (configurable); an
  overlay shows an estimated price range, confidence, the similar listings it is based
  on and how the estimate was made. Anonymous, rate-limited searches on the official
  trade site (instant buyout); detailed or compact overlay layout.
- **Economy**: poe.ninja prices for the Currency Exchange categories, cached for
  15 minutes.
- **Build**: import a Path of Building (PoE 2) code or a pobb.in / pastebin link:
  class, level, equipment with mods, skills with supports and DPS, passives, defences.
  A **build library** keeps target builds and **compares** them with yours: overall
  match, prioritised next steps, gear slot by slot, skills gem by gem and the passives
  to take or refund on the tree.
- **Crafting**: offline crafting simulator (orbs, essences, omens, history and undo)
  and a modifier database by item level and tier; chances are equal-weight estimates.
- **Shop**: trade history read from `Client.txt` (opt-in): trade-site whispers matched
  with trade-window results, editable entries, totals at today's poe.ninja rate.
- Interface in 8 languages: English, Russian, Ukrainian, German, French, Spanish,
  Portuguese (Brazil) and Polish (Russian also switches item data and the trade site).
- 8 colour themes (neon and flat) with editable accent colours.
- Tray icon (close to tray, start minimized), single running instance, portable mode
  (`portable.flag` next to the exe).
- Updates from GitHub Releases: Settings → Updates checks at most once a day (can be
  turned off), shows the release notes and installs only on a click, with checksum
  verification and rollback.

[Unreleased]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.32...HEAD
[0.2.32]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.31...v0.2.32
[0.2.31]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.30...v0.2.31
[0.2.30]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.29...v0.2.30
[0.2.29]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.28...v0.2.29
[0.2.28]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.27...v0.2.28
[0.2.27]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.26...v0.2.27
[0.2.26]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.25...v0.2.26
[0.2.25]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.24...v0.2.25
[0.2.24]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.23...v0.2.24
[0.2.23]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.22...v0.2.23
[0.2.22]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.21...v0.2.22
[0.2.21]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.20...v0.2.21
[0.2.20]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.19...v0.2.20
[0.2.19]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.18...v0.2.19
[0.2.18]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.17...v0.2.18
[0.2.17]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.16...v0.2.17
[0.2.16]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.15...v0.2.16
[0.2.15]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.14...v0.2.15
[0.2.14]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.13...v0.2.14
[0.2.13]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.12...v0.2.13
[0.2.12]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.11...v0.2.12
[0.2.11]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.10...v0.2.11
[0.2.10]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.9...v0.2.10
[0.2.9]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.8...v0.2.9
[0.2.8]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.7...v0.2.8
[0.2.7]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.6...v0.2.7
[0.2.6]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.5...v0.2.6
[0.2.5]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.4...v0.2.5
[0.2.4]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.3...v0.2.4
[0.2.3]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/dvxzr/poe2-valtrix/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/dvxzr/poe2-valtrix/compare/v0.1.2...v0.2.0
[0.1.2]: https://github.com/dvxzr/poe2-valtrix/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/dvxzr/poe2-valtrix/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/dvxzr/poe2-valtrix/releases/tag/v0.1.0


---

📡 daily picks: [https://194-242-56-10.sslip.io/m/gh](https://194-242-56-10.sslip.io/m/gh)

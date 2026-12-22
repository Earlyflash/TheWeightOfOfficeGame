# Changelog

All notable user-facing changes to The Weight of Office are recorded here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and releases are tagged with [Semantic Versioning](https://semver.org/)
(`v0.1.0`, `v0.2.0`, ...).

Don't edit this file in a PR. Each PR adds its own fragment to
[`changes/`](changes/README.md) instead, so parallel PRs never touch the same
lines. `scripts/prepare-release.sh` folds the fragments in under the new
version and deletes them; `scripts/changelog.sh` previews what is unreleased.

## [Unreleased]

## [0.0.7] - 2026-12-22

### Added

- When a minister resigns, the morning paper now opens on a full page with
  their portrait and their resignation letter, in their own words, naming
  the decision that broke them and earlier ones they warned you about. A
  minister you pushed out answers your demand instead. The front page that
  follows carries the news in an "Also today" line.

### Changed

- The Choose your start card now has the same full-width, centred title banner
  as the other menu cards.
- New Dawn's coalition deal now really puts their leader, Linnea Sarre, in your
  cabinet as Minister of Agriculture and the Regions. The deal screen names
  her before you sign, the report announces her as New Dawn's minister, her
  name card takes New Dawn's election-night colour, and the Ministries
  overview and her card's tooltip name her party. She leaves with her party
  if you later govern without New Dawn.
- The Calder Courier no longer has a row of page tabs: you read it one page at
  a time, in order. A small "Page 2 of 4" line says where you are, Turn the
  page (or Enter) goes on, and a Back button beside it returns to the page
  before.
- Every Calder Courier front page now carries the event's picture beside its
  headline, including when you slept on a decision, and the lead story quotes
  the minister who backed your choice (or, if nobody did, the one who warned
  you off it) under the opening paragraph.
- The Calder Courier's front page has a proper masthead: heavy double rules,
  the paper's name in a printed display face between two Calder crests, and
  an inked band with the edition date, the issue number and the paper's ear.
- The Calder Courier's front page reads more like a newspaper: a byline and
  a rule under the headline, the story set in two ruled columns under the
  standfirst, and the crease where the paper was folded.
- The game-over card's page tabs (Verdict, History, Record, ...) and the
  history books' account tabs now use the same pixel tabs as the Options
  card, in even rows.
- The title screen no longer has a "Hidden stats" checkbox under its menu.
  Hidden stats is a setting like the others: switch it in Options, Gameplay.
- How to Play and Credits now close with the same full-width "Back" bar as
  Options and the privacy page, in the same font and place, instead of a
  small separate button.
- A low Press meter now has consequences. Once your coverage drops to 35 or
  below, the papers go hunting for a scalp ("The Press Smells Blood"), and if
  it falls to 30 the hostile coverage starts moving votes ("The Drumbeat").
  Every way out costs something, so keeping the press onside is worth a
  thought.
- Building the Varn dam now also brings construction jobs to the valley towns.
- The Courier's "Cabinet corridors" now has each minister tell you what
  they think of your decision, in their own department's voice, beside
  their portrait and mood badge, instead of a bare "felt heard (+3)" or
  arrows. The exact confidence change still shows when numbers are on.
- "What the papers say" now prints the start of each paper's article under
  its headline: two or three sentences in the paper's own voice, so the
  Daily Beacon and the Calder Sentinel read differently on the same story.
- The last ▲▼ text arrows are gone: a meter's hover note and the change
  that floats up from a meter now use the same pixel arrows as the rest of
  the desk when stats are hidden, and the changes in the hover note are
  coloured green or red for good or bad news.
- The red "may resign" warning under Cabinet confidence is now in the pixel
  lettering of the panel's headings. It fits on one line: one minister by
  surname ("MORAVEC MAY RESIGN"), several by count, with their names on hover.
- "The road" on the game-over card is now a vertical timeline you read top
  to bottom: one row per decision, with its date, the dilemma, what you
  chose and what came of it ("Led to …", "Later …") in plain words instead
  of unexplained boxes, curves and "???" nodes. Long reigns page with
  Earlier and Later buttons instead of dragging and zooming; hover a row
  for its effects and the roads you didn't take.
- The title screen has new life instead: small flocks of birds cross the
  dusk sky, cars with their lights on drive past parliament's steps, and now
  and then a plane blinks across high overhead.
- The ministers round the cabinet table are drawn larger, so each face is as
  wide as the name card in front of them, wherever the desk has the height.

### Fixed

- The cabinet's name cards use one naming form for the whole row: full names
  when they all fit, otherwise every card shows a surname, instead of a mix
  of the two when the Chronicle is open.
- The Calder Courier's edition date now matches the month in the top bar. It
  used to be dated to the month of your last decision, so it could run a few
  months behind. A put-off dilemma's paper is dated too, as a late edition.
- The Calder Courier's Back and Turn the page buttons stay in the same place
  on every page of a paper, so you can click through without chasing them.
  Pages after the front carry a short masthead strip with the paper's name
  and date, and "Cabinet corridors" gets its own page, so an issue with a
  resignation and a new appointment no longer needs a scrollbar.
- With the dyslexic font, the cabinet paper no longer needs scrolling on a
  1280x800 screen: when the desk is short of room, ministers' speech bubbles
  widen (their tails slant across to the speaker) and sit a little closer to
  the heads, so every option and the Decide button stay on screen.
- With the dyslexia-friendly font at 150% zoom, the desk with every panel
  open and the Ministries window fit without scrolling: the Ministries
  window lays its eight seats out in two rows of four, the Chronicle is a
  little narrower on narrow windows, and when the desk is short of height
  the ministers' speech bubbles give just the speaker's name (their name
  card already says the department).
- With the dyslexic font at 150% zoom, breaking news no longer pushes the
  cabinet paper into a scroll: the countdown's words sit beside its bar and
  the newspaper is a little shorter, so every option and Decide stay on
  screen (on the desk, the phone, the pause menu and the ministries view).
- With the dyslexic font, the "Government falls at 3 resignations" line in
  the side panel shortens instead of wrapping when it would not fit on one
  line (hover it for the full sentence), so "Seen as" is no longer cut off
  at the bottom of the panel.
- The How to play page now sets its sections in two columns on a wider card,
  so it fits on screen without scrolling with the dyslexic font and relaxed or
  wide line spacing.
- "Return to title" and the other big buttons no longer wrap their label onto
  two lines; the button grows to fit it.
- After a resignation, the new minister's card no longer looks like a choice
  between two newcomers when only one other person is in line. It says the
  newcomer takes the seat unless you choose otherwise, and the alternative is
  a single "Appoint … instead" button with their background beneath it.
- Election night's "Election night · 4:00 AM" clock and the "Swing since the
  last vote" heading are in the same pixel capitals as the other headings,
  and so is the "Every decision" list on the game-over card.
- The top bar now uses one font throughout: the date, your party, the
  re-election chance and its reading are in the same pixel capitals as the
  game's title and the Menu button, and the reading ("ahead", "too close to
  call" or the percentage) sits on the same centre line as everything else.
- The Options tabs are sized to their labels, so "Gameplay" has as much room
  around it as "Video" or "Keys" instead of touching its tab's edges.
- The phone and the in-tray no longer open over the top bar on smaller
  screens, so the date and your re-election chance stay in view while you
  commission a poll or work the press.
- The phone's buttons line up: the three poll buttons share one width, as do
  each paper's press-office buttons, and Sack and Swap in the reshuffle. The
  reshuffle's "Choose a minister" dropdowns now use the same pixel lettering
  as the buttons beside them.
- The red dispatch box no longer stays on the desk after it opens. It used to
  sit above the cabinet paper with its "press any key to skip" line, pushing
  the paper below the window behind a scroll bar.
- A new minister who replaces one who resigned or was sacked now has their
  own pixel portrait, instead of a plain box with their initials (e.g. "GS"
  for Greta Sorell). All sixteen ministers in line for a seat have one.
- On the title screen the palace dome now sits on the building: a roof block
  behind the pediment fills the gap where the setting sun used to show
  under the dome.
- "Sleep on it" beside Decide is now a pixel button in the same font, height
  and border as Decide, with a quieter fill, instead of small body-font text
  in a thin outline.
- The city behind parliament on the title screen no longer slides past like
  the view from a train: the buildings stand still (they shift a touch with
  the mouse for depth).
- "The Story Breaks" no longer comes up twice in a row when two papers run
  stories in consecutive quarters. Each story still lands with its headline
  and fallout, but you face the press conference at most once a year.
- On election night, the swing gauge's "-10" and "+10" labels sit below the
  ends of the arc instead of on top of them, so the arc no longer cuts
  through the digits and "-10" is no longer clipped at the left edge.
- With wide line spacing at 150% zoom and every panel open, the desk no
  longer scrolls. When the ministers' speech bubbles still don't fit, they
  drop the speaker's name (their name card and the bubble's tail show who
  is speaking) and open with "for" or "against", and if needed the speech
  is set a size smaller.
- With wide line spacing, the desk, the deputy's note, the resignation
  letter, the Ministries window, the credits, the privacy pages and the
  game-over side panel fit without scrolling. On a short window the
  cabinet paper files its title and its Decide button up by the folder's
  tab; the deputy's note tells what their decision did in one paragraph;
  a resigning minister signs beside their closing line; the Ministries
  window shows two rows of four at 1280x800 too; the credits put the
  version under the first column; long privacy tables break every four
  rows; and the side panel stops offering to ring the pollsters once the
  game is over.

## [0.0.6] - 2026-12-15

### Added

- When a minister resigns and more than one successor is waiting, the paper's
  appointment card now shows the others in line with their portraits. You can
  appoint one of them instead, free, until your next decision; the one you
  turn down stays in line for the seat.
- Reshuffle night: when you sack a minister you now choose which of the two
  people in line takes the seat. Each briefs you in their own way, and the
  one you pass over stays in line in case the seat falls vacant again.
- Every dilemma now has a pixel-art picture beside its headline: a flooded
  street, a picket line at the docks, police lights, a march, the Assembly
  at dusk and more, chosen by the dilemma's subject. Modders can give any
  dilemma its own picture with `image = "events/<name>.png"`.
- The Options window has an info panel beside the settings: move to or hover
  over any setting (Hidden stats, Chronicle, Classic layout and the rest) and
  it says what that setting does and what On and Off mean.
- Lead the opposition: lose an election but keep at least 30 seats, and the
  result screen offers to stay on as leader of the opposition. Your first
  decision on the other side of the chamber is the new government's first
  budget; after it the story is "to be continued" for now.
- Former ministers write the book. When a minister resigns, a publisher signs
  their memoir, and how you handle the deal decides whether (and how soon) it
  comes out, one to two years later. When it does, you choose to answer it
  point by point, sue, or say nothing, and the history books remember which.
- The Ministries overview: click any name card at the cabinet table to see
  every ministry, who runs it, what it is responsible for and which meters
  it cares about. Escape or the cross closes it, and breaking-news
  countdowns wait while it is open.
- Ministers who warned you are proven right: when a delayed consequence of
  a decision lands and hurts, every minister who argued against that
  decision gains a little confidence in you and says so in the follow-up
  ("Finance (Ines Moravec): “I did put the costs in writing...”"). Hover a
  minister in the cabinet room to see how often they warned you and were
  right. Whoever argued for that decision loses the same confidence.
- Every release page now carries screenshots of that version
  (`screenshot-<name>.png`), and the README's gallery is refreshed from the
  released build, so it always shows the game as it is.
- Reshuffle night: instead of sacking someone, you can use the term's
  reshuffle to swap two ministers' departments from the phone. Each takes
  their own way of briefing with them (how straight they report, which way
  they shade the figures, their leaning and hidden agenda) and their
  confidence in you, so you can put your most honest minister where you most
  need the truth. The brief and the line of successors stay with the
  department. Being moved costs each minister a little goodwill, unless they
  are already a loyal ally, and a swap that would make one resign isn't
  allowed.
- Replacement ministers have a political leaning. A union-friendly Labour
  minister stops warning you off concessions to the unions, and a
  sentencing hardliner at Justice stops backing lenient options, so who
  you appoint changes what you hear in cabinet. Each candidate's reputation
  ("Seen as …") is shown when you choose between them and when they take
  the seat.
- The Strait Summit: the neighbours invite you abroad. Go, and for one turn
  your deputy (the minister most confident in you) decides in your place,
  by temperament: cautious, bold, loyal or ambitious. You come back to their
  memo on a new "Your deputy" page of the morning paper. Send the Foreign
  Minister instead, or decline, and the neighbours remember.
- Crash reports: if you said yes to "Send crash reports?", the game sends a
  report the next time you start it after a crash, once. It holds the crash
  log (with your home folder and user name taken out) and the game you were
  playing up to the crash, so the crash can be reproduced and fixed. The
  privacy page lists exactly what's in it.
- The Chronicle opens with a timeline of the term: one mark per quarter,
  with an icon for each decision's ministry, a diamond and a line back to
  the decision behind each "because of" consequence, a red cross for each
  minister who resigned or was sacked, and a ballot box for the election at
  the end. Hover a quarter to read what happened in it.
- The website has a Release history: every version as a page off the wall
  calendar, newest first, each with what changed, its downloads and the
  screenshots taken from that build. A Compare page shows the same screens
  from two versions side by side, or under a before/after slider you can
  drag or move with the arrow keys.

### Changed

- The Windows build no longer needs the Visual C++ Redistributable.
- Every release is now launched on clean machines before it ships: stock
  Ubuntu, Debian and Fedora with only a desktop runtime, and Windows Server
  2022 and 2025. The tester README lists exactly which Linux libraries the
  game needs, with the install command for Debian, Ubuntu and Fedora.
- The chronicle no longer scrolls: it shows as many entries as fit, newest
  first, with Newer and Older buttons to page back through the rest.
- With the chronicle open on a short window (1280x800, or 150% zoom), the
  cabinet paper packs tighter so it fits without scrolling: its title and the
  Decide and Sleep on it buttons move up beside the folder's tab, and the
  briefing takes the event picture's width.
- The game-over card no longer scrolls: its verdict, what you were told,
  the history books, your record, legacy, politics and the road you took
  are now tabs under the headline, one page at a time, with the way back to
  the title always in view.
- The morning paper after each decision now comes in pages (front page, the
  rival papers, voices from the street, and the inside pages with follow-ups
  and the cabinet), so it fits the window without scrolling. "Turn the page"
  (or Enter) moves on; the tabs at the top jump straight to a page.
- The top bar no longer carries the Classic, Chronicle, Hidden stats and
  Advisor estimates checkboxes. They are set-and-forget settings, so they live
  in Options (Gameplay) only. A small Menu button in the top bar opens the
  pause menu, as Esc does.
- Your party's star, the faction pawn in option effects, the election ticks
  and crosses on the end-of-run chart and the chosen tick on the privacy
  buttons are now drawn as pixel icons instead of font glyphs.
- The last font symbols on the desk are now pixel icons from the game's icon
  sheet: the hooked arrow on "because of" lines in the Chronicle and the
  timeline, the coloured dots on the end-of-run chart's legend, and the
  hidden-stats arrows in the morning report's story tallies and cabinet
  corridors lines.
- The nation's dial gauges are now pixel art: a stepped brass rim, chunky
  danger and health zones, and a needle that moves in whole pixels.
- Arrows, ticks and crosses come from one pixel icon sheet instead of font
  glyphs: the trend arrows under the gauges, the hidden-stats arrows on each
  option, the ministers' "for"/"against" in the cabinet room, the mood of
  each street voice and the election results on the game-over card.
- Every part of the game screen now sits in the office: the top bar is a dark
  wooden strip with a brass rail, "The Nation" column is a leather desk
  blotter with tooled gold edging and corner pockets, and the cabinet-room
  prototype meets in front of the office's panelled wall. The classic layout
  keeps its plain panels.
- Tick boxes (the top bar's view toggles, Hidden stats on the title
  screen, and choosing coalition partners) are drawn as pixel art to match
  the rest of the desk, and the top bar's re-election swingometer is now a
  pixel dial like the nation's gauges.
- The Border Posts Move: removing the posts by force now pleases rural
  voters a little less, since the valley's farmers end up working beside
  soldiers.
- The morning report now ends with the voices from the street: you read the
  news, the follow-ups and the cabinet column first, and the street's
  reactions come last, with the button that moves the game on.
- Election night keeps you guessing: seats now fill the chamber from both
  ends as they are declared, seat by seat in a mixed order, so the blocks no
  longer give away the result early, and the regions declare in the order
  that keeps the race closest, with the majority won or lost as late as it
  can be.
- The ministers' faces in the cabinet room are bigger: each portrait is now
  as wide as the name card in front of it, still crisp pixel art. On short
  windows or with larger text they grow only as far as the desk still fits.

### Fixed

- The cabinet's name cards show each minister's whole department again: at
  1280x800 the line was cut off at the card's bottom, and with the Chronicle
  open "Foreign Affairs" and "Chief of Staff" ran past the card's sides. Long
  names now wrap onto a second line and every card grows to fit.
- Text now uses one set of styles on every screen. Every button uses the same pixel lettering; before, some buttons were in the body font, depending on how they were coded. Section headings on the side panel and the phone ("The Nation", "Your Voters", "The Press Office", "The Reshuffle") now match. Small print, dropdowns and body text follow the reading font setting, so OpenDyslexic reaches text it used to miss, while the top bar keeps its fixed font so it still fits.
- The Decide button no longer drops off the bottom of a 1280x800 screen once
  you pick an option. The key hints, "Sleep on it" and Decide now share one
  row under the options, and Decide stays in place (greyed out) until you
  pick one.
- With the OpenDyslexic font at 1280x800, the cabinet paper's options no
  longer fall off the bottom of the desk. OpenDyslexic is drawn at about the
  standard font's size and line height (Relaxed and Wide spacing still open
  it up), option slips keep the ministers' faces beside the label, and on
  short windows the advisor estimates sit on the same line as the option.
- On short windows with advisor estimates on, an option's estimates move
  under its label when they don't fit beside it. Before, picking an option
  could squeeze them into a column one letter wide.
- The Credits, How to Play and privacy pages no longer scroll. Credits and
  How to Play sit in the same pixel frame as Options, with the credits in two
  columns; the privacy page ("What we collect") turns like a book, with
  Previous and Next buttons or the arrow keys.
- At 150% zoom on a 1080p screen the nation panel on the left fits without
  scrolling: the dial gauges pack a little closer on short windows.
- On shorter windows (1280x800, or 150% zoom) the cabinet paper packs
  tighter so it fits without scrolling: smaller heads and name cards in the
  cabinet room, slimmer margins and option slips, and breaking news no
  longer prints its headline twice. The same fix stops the paper behind the
  pause menu and the pollsters' phone from needing a scrollbar.
- With the dyslexic font, the "Your voters" legend no longer loses its
  percentages at the panel edge: the vote ring shrinks to make room. The
  nation panel fits again at 1280x800, 1920x1080 and 150% scale, helped by a
  shorter cabinet line ("Government falls at 3 resignations (0 so far)").
- The menus on the title, pause, options and privacy screens now share one look. The title menu's rows were a darker purple than the others.
- With the cabinet folded away, a minister close to resigning now shows as
  one warning line in the nation panel instead of a full bar, so the panel
  fits late in a game at 150% zoom.
- Late in a run the top bar's date ("Term 2 of 2 · September, Year 5") no
  longer runs into the party name at 1280x800: when space is short the
  "Re-election chance" words step aside (the gauge still explains itself on
  hover), and if that isn't enough the outlook moves to a second row.

## [0.0.5] - 2026-12-08

### Added

- A website for the game, in its own pixel-art style: a home page with the
  office window passing from day to night, the cabinet and a download
  button for the latest tester build, plus Testers, Privacy and Press kit
  pages. Its colours come straight from the game, with the same
  colour-blind, high-contrast and dyslexia-friendly options.
- "Your voters" on the left panel: the factions as a donut, each slice as
  wide as its share of the vote and filled as far as its approval reaches,
  in the meters' good, middling and bad colours. Hover a slice or its legend
  line for the details. With hidden stats the fill stops mid-band, so it
  never gives away a number. The classic layout is unchanged.
- Opt-in telemetry for testers. The first time you start the game, it asks
  two questions, "Share how I play?" and "Send crash reports?", with
  nothing picked for you. Nothing is collected unless you say yes. Sharing
  sends the choices you make and how your games end, never your name or
  anything you type. "Exactly what we collect" lists every field, and
  **Options → Privacy** lets you change your answers, see what's waiting to
  be sent, reset your ID or delete everything you've sent. Only released
  versions send anything. Crash reports themselves come in a later version.
- The website has a Features page: a card for each of the game's features
  with a screenshot from the game, a filter by area, "New in" badges for the
  latest release, and a lightbox for the screenshots that works from the
  keyboard.

## [0.0.4] - 2026-12-07

### Added

- The options screen's Access tab now offers a dyslexia-friendly reading font
  (OpenDyslexic) and wider line spacing (Relaxed or Wide) for dilemmas,
  reports and speech bubbles. Both are saved with your settings, and can be
  set for one run with `--font dyslexic` and `--line-spacing wide`.
- An Access tab in the options: a colour-blind palette (good and bad
  become blue and orange, and party colours are re-picked), a high-contrast
  palette, and reduced motion (no spinning newspapers, fades or seat count,
  and a still title scene). Text size and countdown timers are on the tab
  too. All of it is saved with your settings.
- `--colours colourblind|high-contrast` and `--reduced-motion` launch
  flags, for trying them out and for screenshots.
- A new conscience dilemma, "A Good Death": a backbench bill on assisted dying
  for terminally ill adults. Back it, allow a free vote, whip against it or
  promise a referendum, with a cabinet row, a hospice revolt or a campaigner's
  last letter waiting down the line.
- If the law passes, "The First Year" follows: a disputed case puts the
  safeguards on trial, and you choose between a judge on every case, standing
  by the law or paying for hospice care.
- Reshuffle night: once a term, between decisions, you can sack a minister
  from the phone window ("The reshuffle") and bring in the next in line, who
  starts with a fresh relationship. It costs Press and Stability, but unlike
  a resignation it doesn't count towards the cabinet walking out. Every
  ministry now has a second replacement waiting.
- A sacked minister doesn't go quietly: a new dilemma, "Out of Cabinet, Into
  the Studio", asks what to do about their book.
- `leader --reshuffle ID` sacks that minister after autoplay (for screenshots).
- A playable prototype of a real-time cabinet room: start the game with
  `--cabinet-room` to sit in on the Selm dock strike as your ministers argue
  live in speech bubbles. Back a minister, cut one off, ask Aldo Fenn for
  the numbers, or call it before the cameras arrive. It is a test scene
  only and doesn't touch a real game.
- Campaign promises: in the last quarter of each term the campaign asks for
  a manifesto pledge (no new taxes, hands off pensions, no cuts to public
  services, or nothing at all). A pledge wins over the voters it courts, and
  breaking it later, with a tax rise, a pension reform or a cut, costs those
  same voters and the press, shown "because of" the pledge. Standing
  promises are listed in the re-election chance tooltip.
- A hung parliament is now your call. When no party wins a majority, you
  pick your coalition partners after election night and pay each one's
  price (a pay rise, a rates cut, farm support or a coal closure date).
  Parties whose voters are wary can still be courted, at double the cost
  and with restless backbenchers later. If you are the largest party you
  can govern alone as a minority, or you can refuse every deal and go into
  opposition.
- Gamepad play, Steam Deck included: the D-pad or left stick moves, A
  decides and continues, B or Start goes back or opens the menu, and X
  sleeps on it. While you play on a pad, the on-screen hints name pad
  buttons instead of keys.
- The "Form a government" card can now be played without a mouse: up and
  down walk over the partners and the buttons, and Enter (or A) acts.
- Day and night in the office: every turn now falls at an hour of the day.
  Crises, urgent papers and bad news arrive at night under the desk lamp and
  the cabinet room's wall lights; the quarterly report comes at dawn when the
  news is good; quieter turns land by day or at dusk. The window shows the
  matching sky, and the colourblind and high-contrast palettes keep their
  text contrast.
- The road you took: a new tab on the game-over card maps every decision
  you made in order, with gold arcs where one choice led to a later
  dilemma, dots for the delayed consequences ("because of …") and faded
  "???" boxes for dilemmas another option would have brought to your desk.
  Drag to move, scroll to zoom, hover a decision to see your choice, its
  effects and what it led to.
- A dirty-money arc: a developer offers the party two million with a
  waterfront rezoning hanging over it. Take it openly, launder it through a
  dining club, refuse it, or stall; the favour gets called in, a photograph
  of your chief of staff leaving a hotel needs an answer, and if the money
  surfaces a standards committee wants the books. Cynical options pay off
  now and may be exposed later.
- The election-night speech: after every election you survive, the first
  thing on your desk is the speech. Reach out to the whole country, claim
  the win, admit what went wrong, or (in coalition) share the stage with
  your partner or name the red lines. Each choice moves voters, ministers
  and your partners, and a year later the opposition plays it back to you.
- The in-tray on the office desk now holds the papers you slept on: a folder
  tied in red tape for each put-off dilemma. Click it to see what is waiting
  and how many quarters until each lands on your desk again.
- Play a whole game from the keyboard: `1`–`5` pick an option (the number is
  on each slip's stub), the arrow keys or `W`/`S` move between options,
  `Enter` or `Space` decides and turns the page past the morning paper, `Z`
  sleeps on it, and `Esc` opens the menu. `Enter` also answers the first-game
  guide's notes. A quiet line under the options lists the keys.
- A legacy recap on the game-over card: the five decisions that moved the
  country most, with the delayed consequences that traced back to them;
  how the papers treated your politics; which ministers walked out and over
  which decision; and how many dilemmas you never saw this time, naming one
  you missed.
- `--form-default` for screenshots: autoplay signs the default coalition
  deal at a hung parliament so it can reach the game-over card.
- Warnings before a meter sinks you: when the Treasury, Stability or the
  Military is one typical bad decision from bringing the government down,
  its gauge gets a red frame and the minister responsible warns you on the
  desk (the Finance Minister for the Treasury, the Interior Minister for
  Stability, the Chief of Staff for the generals). No numbers, so it works
  with hidden stats.
- Option slips that would cross a fail line say so: "Could bring the
  government down (Treasury)".
- Every nation and faction meter now shows where it is heading: a small line
  of its last eight quarters and an arrow with the change since last quarter.
  Hover it to see what moved it, including the steady drain on the Treasury.
  With hidden stats you get only the arrow, sized roughly, and no numbers.
- Replacement ministers brief in their own voice. Each successor has their
  own honesty and slant, so the central banker who takes over Finance gives
  you straighter figures than the minister they replaced, while the fixer
  who takes over as Chief of Staff tells you what you want to hear.
- Ministers brief the numbers: a new gameplay option (off by default) shows
  each meter as the minister on that brief reported it this quarter, shaded
  by their honesty, their department's slant, their hidden agenda and their
  confidence in you. The briefing minister quotes their figures in the
  cabinet room, each meter's tooltip says who briefed it, and when the game
  ends a "What you were told" section shows how far off each briefing was.
  The true values underneath are unchanged.
- Each minister in the cabinet room wears their mood on their chair: a heart
  when loyal, a plain face when onside, a grey cloud when uneasy and a
  thundercloud with lightning when they are on the brink of resigning. Hover
  it for the mood in words, and the exact confidence unless stats are hidden.
- Events promised for a named month: when an outcome says something will
  happen "in four months", the Chronicle lists it as expected and the
  calendar pins its month. The joint statement on the Durmark cyber attack
  is the first to use it.
- Music and sound. A quiet theme plays on the title and the desk, and turns
  tense when a meter is one bad call from its fail line or the election is
  close. Clicks, a page turn for each new paper, a stamp when you decide,
  and stings for election night, a minister's departure and the end of the
  run. Every sound is made by the game itself, and the master, music and
  effects volumes and "Mute all" in Options now control it. With no sound
  device the game plays on silently.
- Rebindable keys: a new Keys tab in the options lets you change the keys
  for moving up and down, deciding or continuing, and sleeping on it. Pick
  an action, press Enter or click it, then press the new key (Esc cancels).
  A key already in use swaps over, Reset keys brings back W, S, Space and Z,
  and the arrows, Enter, 1-9 and Esc always work. Your keys are saved with
  your settings and also drive the title and pause menus.
- The red box: each turn opens with your dispatch box on the desk. The key
  turns, the latch flips, the lid lifts and the cabinet papers slide out
  before the dilemma folder appears. It takes about a second; click or press
  any key to skip it, and Reduce motion or the Classic layout leave it out.
  `--red-box [S]` holds it at S seconds for screenshots.
- The title screen shows the game's version and build (for example
  `v0.0.3 (6e0a01e)`), so bug reports can say which build they came from.
- Crash logs: if the game crashes it writes `crash-<time>.log` (the error,
  where it happened, the version and the seed and turn of your game) to the
  settings folder, and the next launch offers to open that folder.
- A Credits page on the title menu.
- Closing the window in the middle of a game now asks first, like "Quit to
  desktop" does, and reminds you the game is saved.
- Meters move: when a decision lands, each bar and dial glides to its new
  reading over a moment and the change floats up beside it ("+3", "−5", or
  arrows with hidden stats), flashing green or red.
- Screens fade in when you move between the title, the desk, the report,
  the calendar and the end of the game; on the classic desk a new paper
  fades in. Reduced motion in Options turns all of this off.
- A calendar between turns: a pixel-art wall calendar flips its pages from
  the month of your last decision to the next, over the whole term laid out
  month by month, with months gone crossed off, the election month marked
  and a countdown to the vote. It moves on by itself after a few seconds;
  click, Enter or Space to go on at once. With reduced motion the pages
  don't flip.
- The office window now shows the season and the country's mood: snow on the
  roofs in winter, a street tree that blossoms, leafs and turns, a grey sky and
  rain when Stability runs low (smoke over the rooftops when it boils over),
  banners in the street when a faction is very angry, an election poster in the
  last months before the vote, and fireworks when you win.

### Changed

- Taking the developer's donation on the register now costs a little more
  with progressives.
- The "sleep on it" hint names the key you bound, not always Z.
- Election night is now a full-screen show of its own, after you have read
  the term's last front page. The polls close, then Calder's regions declare
  one by one, smallest first, with the chamber filling seat by seat and a
  running count of your side against the 76 needed. The studio clock runs
  through the night, the last region gets its own drum roll, and the
  verdict lands as a stamp. It takes under a minute; click or press Space to skip
  to the result. Reduced motion goes straight to the result.
- The Dry Summer: putting farmers first now costs a little more with city
  voters, and rationing a little less with farmers, so it is a closer call.
- At large text sizes (Options → UI scale) the top bar moves the vote outlook
  and view settings to a second row instead of letting them overlap.
- The clock counts months now, not quarters. Each decision moves the
  calendar on by one to five months (two crises can land a month apart,
  then a quiet spell), and dates read as "March, Year 2" everywhere. A term
  still has twelve decisions and the election still falls in the same
  month, and the same seed always gives the same calendar.
- Building on Linux now needs the ALSA headers (`libasound2-dev`).
- New type: titles, headings, buttons, tabs and nameplates use a bundled
  pixel font (Silkscreen) to match the art, and running text uses Atkinson
  Hyperlegible, a font designed for easy reading. Text sizes now follow one
  small scale, so every screen matches.
- One frame style across the game: menus, the options and pause windows, the
  first-game guide, the dilemma folder, option slips, the newspaper report,
  street quotes, the chronicle notebook and speech bubbles now share square
  pixel frames with a dark outline, a 2px bevel and hard shadows. Speech
  bubbles get stepped pixel tails, and screen headings sit on brass
  nameplates.
- The top bar shows the date ("July, Year 1") instead of the quarter number,
  which is still in its tooltip.
- The interface around the pixel-art scenes now matches them: the top bar,
  side panel, buttons, tick boxes, tabs and windows use the game's night,
  plum and gold palette with square corners, instead of plain grey with a
  blue highlight.

## [0.0.3] - 2026-12-01

### Added

- Breaking news: some crises (the Ransom Note, the River at Varn and Forty
  Ventilators) now arrive as a newspaper that spins onto the desk, with a
  countdown. Hesitate too long and events decide for you. Countdowns pause
  with the game, and "Countdown timers" in Options turns them off.
- Two more ministers can turn on you. Dr. Oskar Lind signs a doctors' open
  letter warning the hospitals are "one bad winter from collapse", and Aldo
  Fenn, your Chief of Staff, is seen with a backbencher gathering names for a
  leadership challenge. Winning that contest or funding Lind's winter plan
  comes back up when Moravec or Halloran turn against you later.
- Housing, pensions and same-sex marriage now echo later in your term. Rent
  controls or public homes come up in the nurses' pay ballot, loosened
  planning rules show up in the flood-insurance crisis, a raised pension age
  or a two-tier pension comes back in the teachers' strike, and the marriage
  vote colours the drought briefing and the trade bloc talks.
- The nation's meters are now brass dial gauges, with a red danger arc and
  a green arc for good health. With hidden stats the needle rests in the
  middle of a band and the dial shows its word.
- The chronicle is a ruled notebook with a spiral binding, written in ink.
- A "Classic" switch in the top bar (or `--classic`) brings back the plain
  layout: bars, a plain card and a plain chronicle, without the office,
  folder, notebook or gauges. The pollsters are then on a button by the
  meters.
- A digital arc of four dilemmas: hackers hold the health records to ransom,
  intelligence blames Durmark but can't prove it, a deepfake of a minister
  spreads before a by-election, and a firm offers a secret algorithm to catch
  benefit fraud. Earlier choices (surveillance powers, the Durmark standoff)
  change how they play out.
- A honeymoon after winning an election: every sitting minister's
  confidence rises.
- Coalition government now has consequences. If you need partners to govern,
  the junior partner names its price, vetoes one of your bills, and if you
  break with it you face a motion of no confidence.
- Election night now has a results map of Calder: five regions (the
  capital, Selm and the coast, the Varn valley, the northern mill towns and
  the Kessel border) colour in one at a time as they declare, in the colour
  of the party that carried them, with a running list of who won where.
- A big swingometer beside the map swings from your last result (or your
  standing when you took office) to tonight's vote, wobbling while the count
  is on. Click to skip to the final result.
- When your time in office ends, a chart shows your projected vote and every
  meter quarter by quarter, with the elections and ministers' resignations
  marked. Click a line's name to show or hide it, and hover for the numbers
  in any quarter. Saves now record this history as you play.
- Harbour Rise: after a gang massacre in Selm, the Interior minister asks for
  emergency powers. Grant them, limit them, fund prevention instead, or broker
  a quiet truce. Full powers come back ninety days later as a vote on renewing
  them, and the prisons remember both the sweep and the truce.
- A guided first game: during your first three quarters, short notes point at
  one thing at a time (the nation's dials and their fail lines, your cabinet,
  the re-election gauge, the factions and the chronicle). Skip them whenever
  you like; once finished or skipped they don't come back.
- "How to play" on the title screen: what you are trying to do, how a quarter
  works, how you lose and how you see the country.
- Election night shows the chamber: a hemicycle of 151 seats that fills in
  party by party as results declare, with the majority line at seat 76, your
  party and partners outlined, and a legend of votes, seats and the change
  since the last election. Click the chart to skip the count.
- History will judge you: the game-over screen now has three rival accounts
  of your time in office, from an admiring biographer, a hostile opposition
  paper and a school textbook written a generation later. Each picks out
  the decisions that defined you and the state you really left the country
  in. `polsim play` prints them at the end too.
- The Ledger convictions: hundreds of Calder Post branch managers were jailed
  for money a faulty accounts system invented. Quash every conviction by law,
  fast-track the appeals, or pay compensation first; a few quarters later the
  inquiry finds the Post's board and a former minister from your own party
  knew, and you decide whether to prosecute, wait, claw back bonuses or settle.
  Prosecuting comes back to haunt a later cabinet scandal.
- Ministers now act on their own agendas. One you keep overruling for three
  quarters in a row turns disloyal and starts working against you: Ines
  Moravec briefs the papers, Tomas Brand leaks a classified memo, Petra
  Halloran breaks ranks at the union congress. Sack them, buy them back, or
  face them down.
- A minister who stays firmly on side becomes a loyal ally. Amara Vos may
  offer to take the blame for a scandal that is really yours.
- Ministers have hidden personal agendas. A loyalist tells you the truth, a
  careerist keeps quiet about the risks of whatever is popular, and a plotter
  lets you walk into the option that hurts you most. You learn who to trust
  from how their advice turns out; the end of the game reveals who was who
  (`polsim play --reveal` shows them from the start).
- Name cards on the cabinet table: each minister's card shows a pixel-art
  icon for their ministry, their name and the ministry they run, edged in
  their colour while they speak.
- A second minister scandal: Foreign Minister Mira Castell's husband holds
  shares in the Durmark shipping firm her treaty helps. Stand by her and
  her leaked messages come next.
- Four new dilemmas about everyday life: a teachers' strike before exams,
  a winter of doubled heating bills, facial-recognition cameras at Calder
  Central, and a supervised drug-use room on Kade Street.
- The morning papers: under each decision's front page, two rival papers,
  the left-leaning Daily Beacon and the right-leaning Calder Sentinel, give
  their own headline on it. They praise, wait and see or attack depending
  on whose side the choice was on and how the Press treats you, so a
  hostile press shows on both papers. The terminal game prints them too.
- "Eighteen": once the Durmark crisis has turned tense, the army chief asks
  for national service to return. Draft every eighteen-year-old, hold a
  ballot, pay volunteers, or buy drones and lean on allies. Conscription
  echoes later at the Kessel front line and on Liberty Square.
- Content authors can gate a dilemma on any one of several flags with
  `requires = { any_flags = [...] }`.
- The marsh ruling: a court freezes nine thousand homes to save the Ostra
  marshes from farm runoff. Buy out the farms, pay them to change, cut the
  nature law or keep the freeze. Buyouts can bring tractors onto the capital's
  ring road and a new farmers' party, the Furrow, that offers you a pact.
- When a minister resigns, a named successor takes the seat, announced on the
  report card with a one-line bio. They start with a fresh relationship (no
  inherited grudge or loyalty), while the resignation still counts toward
  bringing the government down.
- Your office now sits behind the game screen in pixel art: a panelled wall,
  a tall curtained window onto the capital at night, the Calder flag on its
  pole, and your desk along the bottom with a reading lamp, the telephone and
  an in-tray of papers. At wider windows the window and flag stand either
  side of the card.
- An options screen, from the title menu and the pause menu, with three
  tabs. Video: window mode (windowed, borderless or fullscreen), window
  size, text and UI size, and VSync. Audio: master, music, effects and voice
  volume and mute, ready for when the game has sound. Gameplay: hidden
  stats, advisor estimates, chronicle, classic layout and countdown timers.
- Settings are saved as you change them and applied the next time you
  start the game, including the checkboxes on the top bar.
- Press Escape during play for a pause menu: resume, save, options (hidden
  stats, advisor estimates, chronicle, fullscreen), return to the title or
  quit to the desktop. Leaving asks first and reminds you the game is saved.
- The press plays back. The Daily Beacon and the Calder Sentinel now dig for
  the things you hoped stayed buried (a paid ransom, a shielded informant,
  the Dorn report, the Interior's snooping) and may run them, which puts
  "The Story Breaks" on your desk. Which paper runs what depends on its
  slant, its appetite for scandal and how it feels about you.
- A press office on the phone: once a quarter, grant a paper an interview,
  hand it a story about the opposition, or attack it in public. Each has a
  cost, and papers you court print kinder headlines.
- Two new dilemmas that follow from it: a newspaper owner offering a truce,
  and the opposition tracing a leak back to your office.
- "No Room at Harl": Calder's prisons are full. Release prisoners early, rent
  cells in Talvara, build a jail on an old army base, or stop jailing short
  sentences. Each has a cost that may only show up later.
- "The Released Man": if a prisoner freed early reoffends, the victim's family
  and the papers come for your early-release scheme.
- Replay files for bug reports: every finished game leaves
  `last-game.replay.json` next to the save (seed, content version and every
  decision and poll). Attach it to a bug report and it rebuilds your game
  exactly.
- `polsim replay <file>` prints a recorded game turn by turn, and
  `polsim play --record <file>` records a terminal game.
- `leader --replay <file> --autoplay N` steps through a replay to any turn,
  so a screenshot can be taken there.
- "Sleep on it": put a decision off for two quarters instead of answering it
  now. Being seen to dither costs some stability and press at once, and
  when the paper comes back every option hurts more. Each decision can only
  be put off once, and real crises (a bomb plot, a flood, a no-confidence
  vote) can't wait at all.
- Starting scenarios: pick which Calder you take over on the title screen.
  "A fresh mandate" is the usual game; "A steady hand" is a gentler first
  term with fuller coffers, calmer streets and a trusting cabinet; "After
  the crash" starts with a bare treasury and angry workers; "A fragile
  coalition" gives you a restless press and a Finance Minister who wanted
  your job. Saves and replays remember the scenario.
- Voices from the street: after each decision the morning paper quotes two
  or three ordinary people from the groups it moved most (a docker in Selm,
  a dairy farmer in the Varn valley), each with a small pixel portrait,
  their name and job, and a mood colour. The angriest leads, in the biggest
  card. Some decisions have their own lines.
- A new digital dilemma, "Too Young to Scroll": a grieving family's campaign
  wants social media banned for under-16s. Ban it with ID checks for every
  adult, leave enforcement to the platforms, ban phones in schools instead, or
  trust teenagers to cope. Earlier surveillance and face-scanner choices
  colour the argument, and a ban comes back a year later when the regulator
  reports that children moved to apps nobody can see.
- A new economy dilemma, "Varn Water Runs Dry": the indebted private water
  company that has been pouring sewage into the Varn can't pay its debts.
  Bail it out on conditions, take it into state administration, let its
  creditors take the loss, or let it put bills up. The drought and climate
  dilemmas remember what you chose.
- The dry years: three new dilemmas follow The Dry Summer on the Varn. A third
  dry year forces bans, metering, a desalination plant or water bought from
  Durmark; then you decide who gets a shrinking allocation (farms, factories
  or households), and finally what Calder's plan for a hotter climate is.
  Earlier choices in the drought, the flood arc and the Oskel dam all echo
  through it.

### Changed

- Decisions now play out in the cabinet room: every minister sits side by
  side at a pixel-art table, and whoever speaks on the option you pick says
  their piece in a speech bubble above their head. Ministers who resign
  leave an empty chair.
- The main screen is calmer: every option of a dilemma now fits on a
  1280×720 screen as a compact card showing the faces of the ministers for
  and against. Click an option to hear their arguments, then press
  **Decide** to commit.
- The side panel shows the nation's stats, plus only the factions and
  ministers close to trouble. Faction approval and cabinet confidence open
  in full with a click, and every bar's tooltip says what it does to the
  game (for example, when it brings the government down).
- The chronicle is hidden by default. Turn it on with the **Chronicle**
  box in the top bar.
- Brighter text and clearer panels for legibility.
- The starting scenarios have moved off the title menu onto their own
  "Choose your start" screen after "Take the oath". Each start is labelled
  Easy, Normal or Hard and says plainly what makes it so.
- Each dilemma now arrives as an opened manila cabinet folder on your desk,
  and its options are numbered paper slips. The option you pick gets a red
  "CHOSEN" rubber stamp before you decide.
- New games start with hidden stats on: meters read as words and arrows
  instead of numbers, as your ministers would describe them. The "Hidden
  stats" toggle still switches to exact numbers, and `leader --show-stats`
  starts with numbers shown.
- Joining the Northern Trade Bloc and fast-tracking refugee doctors now
  carry real costs, so they are no longer the obvious choice.
- The report after each decision is now the next morning's front page of
  *The Calder Courier*: the dilemma as the kicker, your choice as the
  headline, the outcome as the standfirst and each consequence as a line of
  the story. Exact changes sit in a small "The numbers" box (left out when
  stats are hidden). Delayed consequences and echoes of earlier decisions
  run as follow-up stories, the ministers' mood as "Cabinet corridors", and
  election night as a TV graphic set into the page.
- The telephone on your desk now rings the pollsters: click it (or "Ring the
  pollsters" under the faction meters) to open a small window with the latest
  poll and the buttons to commission another. The polls no longer sit inside
  the faction list, where they were easy to miss.
- Minister portraits and the title scene now stay crisp at any UI scale or
  hi-DPI setting (150%, 200% and so on), instead of only at whole-number
  display scales.
- The game's art is built into the program, so a portrait missing from the
  `content/` folder no longer falls back to initials. Dropping a PNG into
  `content/portraits/` still replaces one.
- The top bar now shows your **re-election chance** on a small swingometer:
  the line at the top is a majority, the needle shows the seats your
  government would hold, and the percentage is how often you keep office
  across the swing the campaign and the quarters left could still bring.
  Hover it to see the projected vote and what is costing you most. With
  hidden stats it reads ahead, too close to call or behind.

### Fixed

- The cabinet table and seats no longer jump up and down as you pick
  different options: the room keeps space for the longest speeches of the
  whole dilemma, and shorter speech bubbles hang down from the top of it.
- Your party is now marked with a ★ everywhere parties appear: the top bar
  (which spells out "Your party: Civic Union" on the first turn), the
  election results, where your row is bold and labelled "your party", and
  the opinion poll, whose vote line now names your party.
- In the cabinet room, two neighbouring ministers' speech bubbles no longer
  push one bubble sideways off its speaker; bubbles narrow instead so each
  sits over the minister who is talking.
- "One Dose": the lines about Mila's father and Edvin Raske's offer now say plainly what they mean.
- The game no longer crashes when the window is very narrow at a large UI
  scale.
- "The Dry Summer" no longer reads like a different river when it follows the
  Varn floods: the briefing now says it is the same Varn, and if you flooded
  the valley farms, those farmers say the state owes them the water.

## [0.0.2] - 2026-11-30

### Added

- A new title screen: the Calder parliament at dusk in animated pixel art,
  with a setting sun, twinkling stars, drifting clouds, parallax skylines,
  waving flags and people crossing the square. "Press any key" opens the
  main menu, which you can drive with the mouse or the arrow keys and Enter.

### Changed

- Elections are now a real multi-party contest. Your approval turns into
  votes for the Civic Union against four opposition parties, votes become
  seats in a 151-seat parliament, and you stay in office if you can command
  76 seats, alone or with partners who still trust you. 38% can be a win;
  the election card shows every party's votes and seats, the coalition you
  formed or failed to form, and the two factions that cost you most.
- The projected vote, polls and the terminal game now show your party's
  share of the vote rather than an average of faction approval.

## [0.0.1] - 2026-11-29

### Added

- The flood season: a three-dilemma arc in which the Varn bursts its banks.
  Choose who gets flooded, who pays to rebuild, and whether to dam the river.
- Tester builds: each release on GitHub has a Windows zip and a Linux tar.gz
  with a README on how to run the game and report bugs.
- Ministers appear as pixel-art characters. Briefings and advice are shown as
  speech bubbles: green from the left when a minister backs an option, red
  from the right when they oppose it. Placeholder portraits for now; drop a
  PNG into `content/portraits/` to replace one.
- Save and continue: the game autosaves after every decision, and the title
  screen offers **Continue** to resume on the same quarter and dilemma. The
  save is cleared when the game ends. Saves live in `~/.local/share/the-weight-of-office/`
  (Linux) or `%APPDATA%\the-weight-of-office\` (Windows).
- Cabinet advice: ministers argue for and against each option from their brief.
- Unintended consequences: delayed effects that can land quarters later, shown
  with "because of ..." so you can see what caused them.
- Linked decision tree: earlier choices set flags that later dilemmas read.
- First playable prototype: the Republic of Calder, a dilemma each quarter, a
  coalition to keep together and two terms to survive. Desktop GUI (`leader`)
  for Windows and Linux, plus a terminal player in `polsim`.
- "Hidden stats" toggle on the title screen and in the top bar (or
  `--hidden-stats`): meters show words and a stepped bar ("Treasury:
  strained", "Business: restless") instead of numbers, changes show as
  arrows (▲▲, ▼) and the vote projection becomes "ahead", "too close to
  call" or "behind". Content can set its own words per meter with `bands`.
- Four new dilemmas of conscience, where there is no clearly right answer: a
  kidnapped aid worker and a ransom, a rich donor who wants his daughter moved
  up the transplant list, an informant who once committed a murder, and one
  dose of a drug with two patients who need it. Choices come back later, and
  some of them link to each other.
- Opinion polls. With hidden stats on, commission a poll from the left
  panel to see each faction's approval and your vote as a figure with a
  margin of error ("Workers 63% ±3"): a free street poll once a year (±6),
  a standard poll (±3, costs Treasury) or a private poll (±1, costs more).
  One poll a quarter; old polls fade out.

### Changed

- The central bank standoff is now a real choice: leaning on the governor in
  private spares mortgage holders and farmers straight away, at the risk of
  an inflation spiral that costs Calder its economy and its credibility
  abroad, so respecting the bank's independence is no longer the obvious
  answer.
- The Selm docks strike is a harder call: the phased compromise can now
  unravel into wildcat walkouts or lose freight to Durmark, and standing back
  can end in a docker's death. The rest of the Selm arc (the rail strike, the
  nurses' ballot, Emil Varga's mother) now turns up far more often.
- The Wilk inquiry can no longer be quietly buried. Redacting the report
  costs you your Justice Minister and is likely to leak, so publishing in
  full or sacrificing your chief of staff are real choices, and Wilk's
  tell-all memoir now turns up in more careers.


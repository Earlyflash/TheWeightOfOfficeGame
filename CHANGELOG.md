# Changelog

All notable user-facing changes to The Weight of Office are recorded here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and releases are tagged with [Semantic Versioning](https://semver.org/)
(`v0.1.0`, `v0.2.0`, ...).

Don't edit this file in a PR. Each PR adds its own fragment to
[`changes/`](changes/README.md) instead, so parallel PRs never touch the same
lines. `scripts/prepare-release.sh` folds the fragments in under the new
version and deletes them; `scripts/changelog.sh` previews what is unreleased.

Each entry ends with the GitHub issue it comes from. Entries in 0.0.1 predate
the issue tracker, so they link their pull request where there was one.

## [Unreleased]

## [0.0.8] - 2026-12-29

### Added

- Ask for it in writing: when two ministers disagree about the facts, you can
  ask one of them to sign their account. A minister who is right nearly
  always signs; one who isn't usually finds some caveats, but not always. It
  costs a little of their confidence, and a signed note changes the news when
  the truth comes out. Click "In writing?" beside a minister, or press N (left
  trigger on a pad) for the one you believe. ([#624](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/624))
- Who you were before politics now shows on your desk. Each background opens
  five options nobody else is offered and closes one that others can take:
  a former officer can ring Durmark's general directly, and a former doctor
  can't sign away the hospitals. ([#576](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/576))
- Each background has a private aim, shown when you pick it. At the end the
  biographer, the opposition paper and the school textbook each say whether
  you stayed true to it. ([#576](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/576))
- The budget room: each new year opens with the budget. Set taxes, welfare,
  defence and infrastructure, and see what the year ahead adds up to before
  you sign. Raising money costs you goodwill, spending it buys some back, and
  leaving everything as it stands is free. ([#202](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/202), [#203](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/203), [#204](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/204))
- Each page of the calendar between turns now makes a short paper sound as it
  turns. It follows the sound effects volume. ([#390](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/390))
- Your leader: before a new game, name your leader and your party, and pick
  pronouns, an age and one of eight portraits. The papers, resignation
  letters, election night, coalition talks and the history books all use
  them. It changes words and pictures only, never how the game plays. ([#103](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/103))
- Compare your games. The Record page at the end of a game can now set it
  beside your last few: bars for the vote, time in office, lean or any
  meter, and two games' votes on one chart. "Your record" has the same on
  its new Compare tab. It counts games finished from this version on. ([#82](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/82))
- Ready for the first long crisis: while one runs, a folder pinned to your
  desk tells you its stage and which way the minister in charge says it is
  going. Open it (F, or Select on a controller) for what you decided at each
  stage and what it has cost. The calendar and the Chronicle flag its turns.
  ([#570](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/570))
- The first long crisis: Ostrand Bank, Calder's second-largest lender, runs
  short of money, and the question comes back to your desk for up to a year.
  Guarantee it, take it over, find it a buyer or let it go. What you commit
  early makes the later choices harder, and walking away always looks weak,
  even when it is wise. The history books remember how it ended. ([#571](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/571))
- `polsim balance` reports how each long crisis ended and how many decisions a
  career holds. ([#571](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/571))
- Four new scenarios with goals: win a snap election with one year to do it,
  mind the shop as a caretaker nobody voted for, get through a general
  strike with workers and employers both still speaking to you, and hold the
  border while the country next door falls apart. Each opens with a decision
  you won't see in any other game, and what you choose comes back later.
  Beat "After the crash" and "A fragile coalition" to start unlocking
  them. ([#443](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/443))
- Great projects: early in a career you may put your name to one of six, from
  a high-speed line to a national care service, or to none. It has to be paid
  for every year and takes longer than a term, so only a leader who is
  re-elected sees it finished. Pause, protect or cancel it on each year's
  budget. ([#577](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/577), [#578](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/578))
- Every project has a crisis of its own, some decisions let you raid its money,
  and the history books remember what you built, gave up or left to somebody
  else. ([#578](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/578))
- The handover file: a new game's first red box holds the outgoing Cabinet
  Secretary's notes on your ministers, one line each about whether to trust
  their figures or their motives. About three in four are right. Hover over a
  minister to see their note, or open the file again from the Ministries
  window. ([#446](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/446))
- When the game is over, "The truth" shows which of those notes were right,
  beside how honest each minister was and what they really wanted. ([#446](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/446))
- When two ministers disagree about the facts, small items in the morning
  papers and talk on the street now point to who is right, before you
  decide. Which one is true changes from game to game, and nothing tells you
  what is a clue until the truth comes out. ([#564](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/564))
- Twelve more dilemmas have two ministers who disagree about the facts, with
  clues in the papers and on the street: Varn Water's debts, the housing
  shortage, the full prisons, the teachers' strike, the winter bills, the room
  on Kade Street, the marsh, the flood insurance, the vaccine, Kanal Nord, the
  Harbour Rise shootings and the pension age. That makes twenty-five, so you
  will meet several in every career, and what you learned last time may be
  wrong this time. ([#566](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/566))
- The history books now remember far more of what you did: the donor's
  money (found out or not), the broadcaster you silenced, the votes of
  conscience, the ransom, Marshal Thale and the ministers you kept or let
  go, each told by all three historians. ([#449](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/449))
- The Calder you left: when a career ends you can return to the same country
  four years later as a new leader. Its laws still stand, its treasury is
  partly as you left it and its unfinished business is waiting. It's on the
  game-over card and on "Choose your start", with a page that shows what you
  take over, and "Your record" joins up careers that followed one another.
  ([#572](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/572), [#573](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/573))
- Choose who you were before politics: union organiser, army officer, doctor
  or company boss. Some voters and ministers start warmer to you and others
  cooler. Pick "None" to play as before. ([#575](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/575))
- Leaks: overrule a minister too often and somebody at the cabinet table may
  start briefing The Calder Courier. You aren't told who. Sack a suspect and
  hope, set a trap with a different false detail for each, or let it go and
  watch the leaks spread. ([#211](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/211))
- A new three-part story about false figures: a hospital clerk shows you that
  eleven thousand patients were counted as treated when they weren't. Sack the
  minister, own up, fix it quietly or bury it; a second ministry and a public
  inquiry follow, and what you buried can still come out. ([#356](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/356))
- Ministers can now disagree about the facts. On the Selm docks, Kessel Pass
  and Liberty Square dilemmas two of them tell you different things, and only
  one is right. Believe one of them, or neither, before you decide: the truth
  comes out later and changes what your decision led to. ([#210](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/210))
- Track records: small squares on a minister's name card, and in the
  Ministries window, show how often their accounts proved right. ([#210](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/210))
- The mood of the country: click "By region" beside "Your voters" to see how
  each kind of voter feels in each region. ([#234](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/234))
- Polls can be broken down by region or by wealth, for a little more from the
  Treasury. ([#234](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/234))
- Fifteen new voices from the street. ([#234](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/234))
- Nine more dilemmas have two ministers who disagree about the facts, with
  clues in the papers and on the street: Velorum's factory, the trade bloc,
  the refugee boats, the fever, the arms sale, the Midsummer plot, the station
  cameras, the dry summer and the Tarn bridge. The best answer now depends on
  who is right, and that changes from game to game. ([#565](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/565))
- Music for three more moments: a bright fanfare when you win an election or
  serve every term, a prowling piece when a scandal lands on your desk, and a
  wary back-and-forth while you negotiate a coalition.
  ([#471](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/471))
- When you take over a country an earlier leader left behind, their decisions
  come back to you: the dam that was built has cracked, a deal has come due,
  savers are still waiting for their money. Eight new dilemmas, and new
  briefings on ten old ones. ([#574](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/574))
- The papers, people in the street and the handover file talk about the last
  leader by name. Some miss them, and some don't. ([#574](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/574))
- Political capital: win elections, stay popular and keep your promises to
  bank it, then spend it on a hard call to halve what it costs you with your
  ministers or with the voters it hurts most. The pips are in the top bar;
  press Capital on the option you have picked, or X. ([#81](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/81))
- "Put it to cabinet": once a term, let your ministers vote on an ordinary
  dilemma. Each votes for the option they argue for, or the one that suits
  their department, you must carry out whatever wins, and nobody loses confidence for being overruled. The press
  will ask whether you can decide anything, and the history books notice if
  you make a habit of it. The button sits beside Decide (C on the keyboard, Y
  on a gamepad, and you can change the key in Options). ([#447](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/447))
- Question time: a few times a year the leader of the opposition asks you
  three questions in the chamber, and you deflect, attack or concede. Hit back
  at a fair question and the papers will say so; give one away and the minister
  responsible will remember it. Your ministers pass you notes, and they aren't
  always right. ([#208](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/208))
- The website shows the SHA-256 checksum beside each download, so you can
  check it arrived whole. ([#287](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/287))
- A broken release can be withdrawn: its page warns you off it, and the
  download button goes back to the last good version. ([#287](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/287))
- Three save slots. Keep up to three careers side by side: "Careers" on the
  title menu lists each one with its leader, party, date and start, to resume
  or delete. "Continue" goes back to the one you played last, and a new game
  asks before replacing a career when all three slots are taken. ([#357](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/357))
- Scenarios can have a goal and a clock. "After the crash" now gives you
  eight quarters to get the economy back on its feet, and "A fragile
  coalition" asks you to reach the election and win it. The game-over card
  says whether you met the goal, missed it or earned gold, and why. ([#441](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/441))
- Scenarios now form a ladder: meet the goal in "After the crash" to unlock
  "A fragile coalition". Your best result in each scenario is kept between
  games, with a silver medal for meeting the goal and a starred gold one for
  gold. When a win opens a new scenario, the game-over card says so and
  takes you straight into it with the same leader. ([#442](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/442))
- Beating a scenario now adds something to every later game. "The caretaker"
  brings a new candidate for the Interior, gold in "After the crash" brings one
  for Foreign Affairs, and "The border" opens a four-part story about a grave
  above Kessel. "Choose your start" shows what each one unlocks, and the end
  of a game says what you have won. ([#444](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/444))
- The Selm coast asks to run its own affairs. A new four-part story: a sum
  painted on a harbour wall, a vote you can allow, soften, trade away or
  refuse, a letter from a mother in the north, and the morning after. How you
  treated the docks sways the count, later budgets and strikes remember how it
  ended, and the history books tell it four ways. ([#626](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/626))
- Daily challenge: one country a day, the same for everyone, with your best
  score for the day kept. Find it under "Daily challenge, seeds" on the title
  menu. ([#83](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/83))
- Play any seed by typing it in. The game-over card has a Score page with
  the seed, a button to copy it, and one number to beat: the terms you
  served times your final share of the vote. ([#83](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/83))
- Subjects to skip: in Options, under Access, choose subjects you would rather
  not meet, such as the death of a child or epidemics, and your next new game
  leaves them out. Your choice is never sent to us. ([#625](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/625))
- The Calder Statistics Bureau publishes the true treasury and economy
  figures, a quarter late. Click the dated slip beside "The nation" to read
  them. With "Ministers brief the numbers" on, it names any minister whose
  figure was off. ([#241](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/241))
- Two new dilemmas about who controls the figures: hold back a bad one before
  an election, leave the bureau alone, or replace its chief and live with
  numbers nobody believes. ([#241](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/241))
- Five parliaments for the title screen: the Old Assembly you know, plus the
  River Hall and its clock tower, the Spire Palace, the Glass Forum and the
  High Senate. The game picks one each time you start it, or choose your
  favourite under Options, Video, "Title building". ([#199](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/199))
- Two papers, one evening: about one turn in three, more than one paper
  reaches your desk and there is time for only one. The minister who brought
  the other settles it their own way, mostly on their department's budget, and
  leaves you a note about what they did. ([#567](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/567), [#568](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/568))
- Voiced narration: a voice reads each paper and what came of your decision,
  with its own volume under Options, Audio. The voice files come with the
  Windows and Linux downloads, which are about 33 MB bigger for it. In a copy
  built from source, `scripts/gen-voice.sh` makes them. ([#76](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/76), [#555](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/555))
- Retirees are now a voter type: one voter in five, spread across every
  region. They judge you mostly on security, tradition and fairness, the Health
  Minister speaks for them, and pensions, heating bills and hospital triage
  move them directly. ([#233](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/233))
- "Your record" on the title menu remembers every game you finish. Endings
  shows the ways a term in office can finish, with the ones you haven't
  reached as "???". Dilemmas lists every dilemma you have met and how often
  you chose each option; the rest give away only their storyline. Career
  adds up your games, wins, average lean, best vote and the minister who
  walks out on you most. It counts games finished from this version on.
  ([#80](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/80))

### Changed

- "The Annual Budget" is now "A Hole in the Budget": the row over the money
  that ran out, not the yearly plan. ([#204](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/204))
- New music, written not to grate. The title, your desk, a crisis, the
  Courier, election night and the end of a run each have their own piece,
  with its own key, pace and instruments.
  ([#389](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/389))
- The music no longer loops: it composes new passages as it plays, with quiet
  rests between them, and fades from one piece to the next.
  ([#389](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/389))
- The music is quieter, and its default volume is 50 instead of 70.
  ([#389](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/389))
- Elections now count voters by who they are, where they live and what they
  earn, and election night tells you which two groups' votes moved most since
  last time. New Dawn picks up more of the voters who care about the
  environment, and the Country League more of those who care about tradition.
  ([#230](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/230))
- Accepting every one of Velorum's factory conditions costs you slightly more
  with progressives. ([#356](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/356))
- The Military no longer votes. It keeps its mood, its minister and its coup,
  and its share of the vote goes to the people who live alongside it. Polls no
  longer cover it, and political capital can't soften a blow to it. ([#231](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/231))
- Four dilemmas are rebalanced to match: the dry summer, the refugee doctors,
  the marriage bill and the hospital cyberattack. ([#231](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/231))
- Voices from the street say who is speaking ("Mara, a docker in Selm"), and
  come first from the region where your decision moved people most. ([#234](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/234))
- If you keep the country open during the fever, crowded hospitals no longer
  always mean a disaster: how bad it gets depends on how deadly the fever is
  this time. ([#565](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/565))
- The papers and the people in the street no longer repeat themselves: no
  article opening or street quote comes back until every other one that fits
  has had its turn. Each paper also has five new openings for decisions it
  can't make up its mind about. ([#482](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/482))
- Election night's swing dial is pixel art, like the dials on your desk,
  and no longer shows faint seams across its coloured band.
  ([#183](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/183))
- The danger warning triangle, the marks and ballot box on the term's
  timeline, and the dots on the Road page are pixel icons too, crisp at
  every zoom level.
  ([#183](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/183))
- The "Your voters" ring, the seats of parliament on election night, the
  lamps on the cabinet room wall, the end point of each trend line, the
  Chronicle's spiral binding and the arrows on folding sections and drop-down
  lists are pixel art, matching the dials and icons around them.
  ([#183](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/183))
- A few options that take a stand now earn political capital, and some of
  their rivals are a little less generous. ([#81](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/81))
- Forty Ventilators: putting frontline workers first now upsets retirees, so
  it is less of an automatic answer. ([#208](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/208))
- On "Form a government", the "Refuse every deal" button now has the same
  pixel look and width as the buttons above it. ([#495](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/495))
- The game you have in progress moves into slot 1 the first time you start
  this version. ([#357](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/357))
- "Choose your start" is now a list beside the details of the scenario you
  pick: its goal, how long you have, what gold takes and your best result.
  ([#442](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/442))
- "Cabinet corridors" gives each minister one line an evening, even when you
  and a colleague both decided something. ([#568](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/568))
- How you handle the kidnapped nurse, the donor's daughter, the informant, the
  last dose and the assisted dying law now shapes whether voters see you as
  fair, firm or traditional. So does what you do about Fenn's plotting. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- Ransoms, fake videos, fraud algorithms and children online now shape whether
  voters see you as firm, fair or a keeper of tradition. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- Ordering the platforms to pull a fake video is a harder sell, and answering
  it with evidence an easier one. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- Budgets, pensions, housing and the water company now shape whether voters
  see you as fair, good for growth or neither, on top of who gains and loses
  on the day. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- Decisions about rivers, farms, water and the climate now shape what voters
  think you stand for, such as nature, growth or tradition. That moves
  everyone who cares about it, not only the groups the decision touches, and
  the report says why. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- How you handle the refugee boats, the trade bloc, the arms sale, Durmark's gas
  and national service now shapes whether voters see you as fair, firm,
  traditional or good for growth. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- How you handle the fever, the forty ventilators and the vaccine now shapes
  whether voters see you as safe, fair, traditional or good for growth. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- How you handle the teachers' strike, the winter heating bills, the station
  cameras and the overdose room now shapes whether voters see you as fair,
  safe, traditional, green or good for growth. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- How you treat Velorum and the town of Dorn now shapes whether voters see
  you as a friend of growth, of fairness or of clean water, and so does giving
  the finance minister her borrowing cap. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- Owning up to a bad front page is a better bet than it was, and burying it
  under another story a worse one. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- How you deal with full prisons, and with what a released man does next, now
  shapes whether voters see you as firm or fair. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- How you handle the dock strike, the rail strike, the nurses' pay claim and
  Emil Varga's mother now shapes whether voters see you as fair, firm or good
  for growth. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- What you do about Osric Venn's money and his waterfront now shapes whether
  voters see you as fair, traditional or good for growth. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- How you handle the lost patrol, the Marshal's letters and the names on the
  wall now shapes whether voters see you as fair or traditional. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- How you handle the Calder Post convictions and the people behind them now
  shapes whether voters see you as fair or traditional. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- The opening crises of Snap election, The caretaker, Strike winter and The
  border now shape whether voters see you as fair, firm, traditional or good
  for growth. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- How you answer a bomb plot, a border clash or a gang massacre now shapes
  whether voters see you as strong on security, and whether they see you as
  fair. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- Ministers' scandals, protests, marriage law and the dry summer now shape
  whether voters see you as fair, firm or a keeper of tradition. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- Licensing refugee doctors is a closer call: the one-year exam now wins you
  a name for fairness, and skipping it looks careless. ([#232](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/232))
- "Rural Calder" is now Farmers and "Progressives" is now Young people, so the
  voters you see are workers, business, farmers, the young and retirees. Past
  games you compare keep their numbers. ([#233](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/233))
- Pensioners now react to pension and heating decisions themselves, instead of
  workers and the countryside reacting for them. ([#233](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/233))

### Fixed

- The ministers' faces on the option cards now line up at the right edge,
  whether an option has a minister for it, against it or both.
  ([#459](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/459))
- On "Choose your start", the Back and Begin your term buttons now line up
  with the edges of the start cards above them and with each other.
  ([#461](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/461))
- Bullet points that run onto a second line now line up under their first
  word, on "What we collect", the Courier's inside page and the decision map.
  ([#460](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/460))
- The Cabinet confidence list names every minister the same way, with the
  same short department as the name cards on the desk. ([#505](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/505))
- Forming a government and the election-night speech fit the window without
  scrolling when you play with the dyslexia-friendly font or wider line
  spacing, even with two coalition partners. ([#488](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/488))
- The election-result and Chronicle headings now match the other panel
  headings, and the charts and maps have square corners like everything else.
  ([#278](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/278))
- The fold in the Calder Courier's front page no longer runs across the print
  like a stray line. It used to strike through the byline when the headline
  took two lines; now it shows only as a crease at the paper's edges.
  ([#452](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/452))
- With the dyslexia-friendly font, wide line spacing and 150% zoom, a crowded
  cabinet paper now fits the window without scrolling: options set side by
  side close up instead of leaving gaps. ([#550](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/550))
- The longest dilemmas on "Your record" fit their panel at the widest text
  setting. ([#623](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/623))
- Previous and Next on the Dilemmas tab of "Your record" now look like the
  buttons on the other title-screen cards, and grey out on the first and last
  page instead of going round to the other end. ([#515](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/515))
- Election night plays in full in every game. In a second game without
  closing the window, the first election used to jump straight to the result.
  ([#475](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/475))
- After a hung parliament, Form a government and the election-night speech fit
  the window: every button is on screen without scrolling.
  ([#480](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/480))
- A second game without closing the window starts fresh. The calendar flips
  its pages again, breaking news gives you the full countdown, and the
  coalition card opens with no partners picked from the game before. ([#500](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/500))
- When two papers wait on the desk, the evening's gossip about both gets a
  page of its own in the Courier instead of running off the street page. ([#566](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/566))
- The privacy page fits again in the widest text spacing. ([#566](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/566))
- The History page at the end of a game no longer runs off the window with
  the dyslexia-friendly font or wide line spacing. A long account now turns
  over pages with Previous and Next. ([#519](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/519))
- After a lost election, "Lead the opposition" and "Return to title" sit side
  by side, so the last page fits the window in the dyslexia-friendly font at
  150%. ([#211](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/211))
- Opening Faction approval or Cabinet confidence shows every faction or
  minister at once, without scrolling. One list is open at a time, and the
  dials and the voter ring fold to one line each while it is. ([#481](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/481))
- The words inside the approval and confidence bars are no longer cut off. ([#481](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/481))
- The game no longer prints leftover "DBG slack=…" debug lines to the terminal
  while the cabinet is on screen.
  ([#472](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/472))
- The title and date in the top bar now sit on the same line as your party
  and the re-election chance, instead of a few pixels above them. ([#591](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/591))
- When a minister warns that a meter is about to run out, the left panel no
  longer needs scrolling: on a shorter window the dials fold to one line each
  to make room for the warning. ([#528](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/528))
- The phone window no longer runs off the top of a small screen once a poll is
  in: the pollsters now sit beside the press office and the reshuffle. ([#234](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/234))
- The game-over card fits at 150% zoom when you compare games, and after a
  gold result with the widest text spacing. ([#565](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/565))
- In large text on a small window, a long paper with four options no longer
  runs off the bottom of the desk. ([#565](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/565))
- The nation panel's text no longer touches its gold frame: headings, the
  voter legend and the last lines sit a few pixels clear of it at every size.
  ([#458](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/458))
- A second game in the same sitting starts clean: no option already picked,
  the red box opens, the street voices fade in, the meters don't jump from
  the last game's figures, and the phone and Ministries windows are shut.
  ([#503](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/503))
- The Courier opens on its front page after you sign a coalition deal, and in
  a second game, instead of on the last page you left it at.
  ([#479](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/479))
- The paper before an election, the top bar and the count no longer give the
  result away before election night does.
  ([#479](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/479))
- The first-game guide says where to find the Chronicle now, and your
  ministers call you President, as everyone else does.
  ([#479](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/479))
- The calendar's "Click or press Space to go on" has room under the months.
  ([#479](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/479))
- The paper after a hung parliament leads on the deal you struck, not on your
  last decision before the vote.
  ([#479](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/479))
- The Courier no longer prints two full stops after a quoted press line, as in
  "'The campaign that forgot to campaign.'.".
  ([#453](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/453))
- The "What we collect" privacy pages fit the window without scrolling at
  every text size and spacing, on the first-run card too, and a long table no
  longer repeats its headings partway down a page. ([#521](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/521))
- Secret choices stay secret: when you pay a ransom quietly or bury a report,
  the next morning's papers lead on what the public can see, and the Courier
  keeps the rest "For your eyes only" until somebody talks. ([#483](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/483))
- The Courier's cabinet page no longer runs off the bottom of the window when
  five or more ministers react to a decision that also brings in a new one:
  the appointment gets a page of its own. ([#241](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/241))
- A switched-off menu button now looks the same everywhere: Continue on
  "Before you start" and Previous and Next on "What we collect" fade whole,
  as they already did on "Choose your start", instead of only their words
  turning grey. ([#523](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/523))
- On Careers, a slot whose save can't be continued fades too, with the reason
  still easy to read. ([#523](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/523))
- With a career saved, the title menu's button for starting another now says
  "New game", so its label no longer runs up against the button's edge. ([#514](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/514))
- With hidden stats on, "Too close to call" in the top bar is always gold.
  It used to be green or red, which gave away which way the vote was leaning.
  ([#506](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/506))
- The left panel no longer needs scrolling when a group of voters has turned
  hostile, and long entries fit the chronicle in large text. ([#568](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/568))
- The Calder Courier fits the screen again at 150% zoom with the dyslexic
  font and relaxed or wide line spacing, so its page buttons are never below
  the fold. The page number moves up into the band under the masthead there.
  ([#289](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/289))
- Testers: the nightly UI walk's election screenshots (the election paper,
  election night and the result) now always land on the first general
  election, using the new `--to-election` flag, instead of drifting to an
  ordinary paper when new content changes the autoplayed path.
  ([#415](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/415))

## [0.0.7] - 2026-12-22

### Added

- When a minister resigns, the morning paper now opens on a full page with
  their portrait and their resignation letter, in their own words, naming
  the decision that broke them and earlier ones they warned you about. A
  minister you pushed out answers your demand instead. The front page that
  follows carries the news in an "Also today" line.
  ([#381](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/381))

### Changed

- The Choose your start card now has the same full-width, centred title banner
  as the other menu cards.
  ([#414](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/414))
- New Dawn's coalition deal now really puts their leader, Linnea Sarre, in your
  cabinet as Minister of Agriculture and the Regions. The deal screen names
  her before you sign, the report announces her as New Dawn's minister, her
  name card takes New Dawn's election-night colour, and the Ministries
  overview and her card's tooltip name her party. She leaves with her party
  if you later govern without New Dawn.
  ([#385](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/385))
- The Calder Courier no longer has a row of page tabs: you read it one page at
  a time, in order. A small "Page 2 of 4" line says where you are, Turn the
  page (or Enter) goes on, and a Back button beside it returns to the page
  before.
  ([#376](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/376))
- Every Calder Courier front page now carries the event's picture beside its
  headline, including when you slept on a decision, and the lead story quotes
  the minister who backed your choice (or, if nobody did, the one who warned
  you off it) under the opening paragraph.
  ([#378](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/378))
- The Calder Courier's front page has a proper masthead: heavy double rules,
  the paper's name in a printed display face between two Calder crests, and
  an inked band with the edition date, the issue number and the paper's ear.
  ([#192](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/192))
- The Calder Courier's front page reads more like a newspaper: a byline and
  a rule under the headline, the story set in two ruled columns under the
  standfirst, and the crease where the paper was folded.
  ([#377](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/377))
- The game-over card's page tabs (Verdict, History, Record, ...) and the
  history books' account tabs now use the same pixel tabs as the Options
  card, in even rows.
  ([#301](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/301))
- The title screen no longer has a "Hidden stats" checkbox under its menu.
  Hidden stats is a setting like the others: switch it in Options, Gameplay.
  ([#392](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/392))
- How to Play and Credits now close with the same full-width "Back" bar as
  Options and the privacy page, in the same font and place, instead of a
  small separate button.
  ([#196](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/196))
- A low Press meter now has consequences. Once your coverage drops to 35 or
  below, the papers go hunting for a scalp ("The Press Smells Blood"), and if
  it falls to 30 the hostile coverage starts moving votes ("The Drumbeat").
  Every way out costs something, so keeping the press onside is worth a
  thought.
  ([#75](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/75))
- Building the Varn dam now also brings construction jobs to the valley towns.
  ([#75](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/75))
- The Courier's "Cabinet corridors" now has each minister tell you what
  they think of your decision, in their own department's voice, beside
  their portrait and mood badge, instead of a bare "felt heard (+3)" or
  arrows. The exact confidence change still shows when numbers are on.
  ([#380](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/380))
- "What the papers say" now prints the start of each paper's article under
  its headline: two or three sentences in the paper's own voice, so the
  Daily Beacon and the Calder Sentinel read differently on the same story.
  ([#379](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/379))
- The last ▲▼ text arrows are gone: a meter's hover note and the change
  that floats up from a meter now use the same pixel arrows as the rest of
  the desk when stats are hidden, and the changes in the hover note are
  coloured green or red for good or bad news.
  ([#183](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/183))
- The red "may resign" warning under Cabinet confidence is now in the pixel
  lettering of the panel's headings. It fits on one line: one minister by
  surname ("MORAVEC MAY RESIGN"), several by count, with their names on hover.
  ([#373](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/373))
- "The road" on the game-over card is now a vertical timeline you read top
  to bottom: one row per decision, with its date, the dilemma, what you
  chose and what came of it ("Led to …", "Later …") in plain words instead
  of unexplained boxes, curves and "???" nodes. Long reigns page with
  Earlier and Later buttons instead of dragging and zooming; hover a row
  for its effects and the roads you didn't take.
  ([#388](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/388))
- The title screen has new life instead: small flocks of birds cross the
  dusk sky, cars with their lights on drive past parliament's steps, and now
  and then a plane blinks across high overhead.
  ([#198](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/198))
- The ministers round the cabinet table are drawn larger, so each face is as
  wide as the name card in front of them, wherever the desk has the height.
  ([#391](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/391))

### Fixed

- The cabinet's name cards use one naming form for the whole row: full names
  when they all fit, otherwise every card shows a surname, instead of a mix
  of the two when the Chronicle is open.
  ([#310](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/310))
- The Calder Courier's edition date now matches the month in the top bar. It
  used to be dated to the month of your last decision, so it could run a few
  months behind. A put-off dilemma's paper is dated too, as a late edition.
  ([#421](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/421))
- The Calder Courier's Back and Turn the page buttons stay in the same place
  on every page of a paper, so you can click through without chasing them.
  Pages after the front carry a short masthead strip with the paper's name
  and date, and "Cabinet corridors" gets its own page, so an issue with a
  resignation and a new appointment no longer needs a scrollbar.
  ([#420](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/420))
- With the dyslexic font, the cabinet paper no longer needs scrolling on a
  1280x800 screen: when the desk is short of room, ministers' speech bubbles
  widen (their tails slant across to the speaker) and sit a little closer to
  the heads, so every option and the Decide button stay on screen.
  ([#289](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/289))
- With the dyslexia-friendly font at 150% zoom, the desk with every panel
  open and the Ministries window fit without scrolling: the Ministries
  window lays its eight seats out in two rows of four, the Chronicle is a
  little narrower on narrow windows, and when the desk is short of height
  the ministers' speech bubbles give just the speaker's name (their name
  card already says the department).
  ([#289](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/289))
- With the dyslexic font at 150% zoom, breaking news no longer pushes the
  cabinet paper into a scroll: the countdown's words sit beside its bar and
  the newspaper is a little shorter, so every option and Decide stay on
  screen (on the desk, the phone, the pause menu and the ministries view).
  ([#289](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/289))
- With the dyslexic font, the "Government falls at 3 resignations" line in
  the side panel shortens instead of wrapping when it would not fit on one
  line (hover it for the full sentence), so "Seen as" is no longer cut off
  at the bottom of the panel.
  ([#289](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/289))
- The How to play page now sets its sections in two columns on a wider card,
  so it fits on screen without scrolling with the dyslexic font and relaxed or
  wide line spacing.
  ([#289](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/289))
- "Return to title" and the other big buttons no longer wrap their label onto
  two lines; the button grows to fit it.
  ([#301](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/301))
- After a resignation, the new minister's card no longer looks like a choice
  between two newcomers when only one other person is in line. It says the
  newcomer takes the seat unless you choose otherwise, and the alternative is
  a single "Appoint … instead" button with their background beneath it.
  ([#382](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/382))
- Election night's "Election night · 4:00 AM" clock and the "Swing since the
  last vote" heading are in the same pixel capitals as the other headings,
  and so is the "Every decision" list on the game-over card.
  ([#374](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/374))
- The top bar now uses one font throughout: the date, your party, the
  re-election chance and its reading are in the same pixel capitals as the
  game's title and the Menu button, and the reading ("ahead", "too close to
  call" or the percentage) sits on the same centre line as everything else.
  ([#374](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/374))
- The Options tabs are sized to their labels, so "Gameplay" has as much room
  around it as "Video" or "Keys" instead of touching its tab's edges.
  ([#314](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/314))
- The phone and the in-tray no longer open over the top bar on smaller
  screens, so the date and your re-election chance stay in view while you
  commission a poll or work the press.
  ([#313](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/313))
- The phone's buttons line up: the three poll buttons share one width, as do
  each paper's press-office buttons, and Sack and Swap in the reshuffle. The
  reshuffle's "Choose a minister" dropdowns now use the same pixel lettering
  as the buttons beside them.
  ([#309](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/309))
- The red dispatch box no longer stays on the desk after it opens. It used to
  sit above the cabinet paper with its "press any key to skip" line, pushing
  the paper below the window behind a scroll bar.
  ([#371](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/371))
- A new minister who replaces one who resigned or was sacked now has their
  own pixel portrait, instead of a plain box with their initials (e.g. "GS"
  for Greta Sorell). All sixteen ministers in line for a seat have one.
  ([#383](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/383))
- On the title screen the palace dome now sits on the building: a roof block
  behind the pediment fills the gap where the setting sun used to show
  under the dome.
  ([#197](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/197))
- "Sleep on it" beside Decide is now a pixel button in the same font, height
  and border as Decide, with a quieter fill, instead of small body-font text
  in a thin outline.
  ([#369](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/369))
- The city behind parliament on the title screen no longer slides past like
  the view from a train: the buildings stand still (they shift a touch with
  the mouse for depth).
  ([#198](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/198))
- "The Story Breaks" no longer comes up twice in a row when two papers run
  stories in consecutive quarters. Each story still lands with its headline
  and fallout, but you face the press conference at most once a year.
  ([#384](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/384))
- On election night, the swing gauge's "-10" and "+10" labels sit below the
  ends of the arc instead of on top of them, so the arc no longer cuts
  through the digits and "-10" is no longer clipped at the left edge.
  ([#302](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/302))
- With wide line spacing at 150% zoom and every panel open, the desk no
  longer scrolls. When the ministers' speech bubbles still don't fit, they
  drop the speaker's name (their name card and the bubble's tail show who
  is speaking) and open with "for" or "against", and if needed the speech
  is set a size smaller.
  ([#289](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/289))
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
  ([#289](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/289))

## [0.0.6] - 2026-12-15

### Added

- When a minister resigns and more than one successor is waiting, the paper's
  appointment card now shows the others in line with their portraits. You can
  appoint one of them instead, free, until your next decision; the one you
  turn down stays in line for the seat.
  ([#67](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/67))
- Reshuffle night: when you sack a minister you now choose which of the two
  people in line takes the seat. Each briefs you in their own way, and the
  one you pass over stays in line in case the seat falls vacant again.
  ([#67](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/67))
- Every dilemma now has a pixel-art picture beside its headline: a flooded
  street, a picket line at the docks, police lights, a march, the Assembly
  at dusk and more, chosen by the dilemma's subject. Modders can give any
  dilemma its own picture with `image = "events/<name>.png"`.
  ([#72](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/72))
- The Options window has an info panel beside the settings: move to or hover
  over any setting (Hidden stats, Chronicle, Classic layout and the rest) and
  it says what that setting does and what On and Off mean.
  ([#195](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/195))
- Lead the opposition: lose an election but keep at least 30 seats, and the
  result screen offers to stay on as leader of the opposition. Your first
  decision on the other side of the chamber is the new government's first
  budget; after it the story is "to be continued" for now.
  ([#205](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/205))
- Former ministers write the book. When a minister resigns, a publisher signs
  their memoir, and how you handle the deal decides whether (and how soon) it
  comes out, one to two years later. When it does, you choose to answer it
  point by point, sue, or say nothing, and the history books remember which.
  ([#243](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/243))
- The Ministries overview: click any name card at the cabinet table to see
  every ministry, who runs it, what it is responsible for and which meters
  it cares about. Escape or the cross closes it, and breaking-news
  countdowns wait while it is open.
  ([#97](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/97))
- Ministers who warned you are proven right: when a delayed consequence of
  a decision lands and hurts, every minister who argued against that
  decision gains a little confidence in you and says so in the follow-up
  ("Finance (Ines Moravec): “I did put the costs in writing...”"). Hover a
  minister in the cabinet room to see how often they warned you and were
  right. Whoever argued for that decision loses the same confidence.
  ([#353](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/353))
- Every release page now carries screenshots of that version
  (`screenshot-<name>.png`), and the README's gallery is refreshed from the
  released build, so it always shows the game as it is.
  ([#263](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/263))
- Reshuffle night: instead of sacking someone, you can use the term's
  reshuffle to swap two ministers' departments from the phone. Each takes
  their own way of briefing with them (how straight they report, which way
  they shade the figures, their leaning and hidden agenda) and their
  confidence in you, so you can put your most honest minister where you most
  need the truth. The brief and the line of successors stay with the
  department. Being moved costs each minister a little goodwill, unless they
  are already a loyal ally, and a swap that would make one resign isn't
  allowed.
  ([#67](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/67))
- Replacement ministers have a political leaning. A union-friendly Labour
  minister stops warning you off concessions to the unions, and a
  sentencing hardliner at Justice stops backing lenient options, so who
  you appoint changes what you hear in cabinet. Each candidate's reputation
  ("Seen as …") is shown when you choose between them and when they take
  the seat.
  ([#67](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/67))
- The Strait Summit: the neighbours invite you abroad. Go, and for one turn
  your deputy (the minister most confident in you) decides in your place,
  by temperament: cautious, bold, loyal or ambitious. You come back to their
  memo on a new "Your deputy" page of the morning paper. Send the Foreign
  Minister instead, or decline, and the neighbours remember.
  ([#209](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/209))
- Crash reports: if you said yes to "Send crash reports?", the game sends a
  report the next time you start it after a crash, once. It holds the crash
  log (with your home folder and user name taken out) and the game you were
  playing up to the crash, so the crash can be reproduced and fixed. The
  privacy page lists exactly what's in it.
  ([#89](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/89), [#255](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/255))
- The Chronicle opens with a timeline of the term: one mark per quarter,
  with an icon for each decision's ministry, a diamond and a line back to
  the decision behind each "because of" consequence, a red cross for each
  minister who resigned or was sacked, and a ballot box for the election at
  the end. Hover a quarter to read what happened in it.
  ([#73](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/73))
- The website has a Release history: every version as a page off the wall
  calendar, newest first, each with what changed, its downloads and the
  screenshots taken from that build. A Compare page shows the same screens
  from two versions side by side, or under a before/after slider you can
  drag or move with the arrow keys.
  ([#266](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/266))

### Changed

- The Windows build no longer needs the Visual C++ Redistributable.
  ([#288](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/288))
- Every release is now launched on clean machines before it ships: stock
  Ubuntu, Debian and Fedora with only a desktop runtime, and Windows Server
  2022 and 2025. The tester README lists exactly which Linux libraries the
  game needs, with the install command for Debian, Ubuntu and Fedora.
  ([#288](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/288))
- The chronicle no longer scrolls: it shows as many entries as fit, newest
  first, with Newer and Older buttons to page back through the rest.
  ([#173](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/173))
- With the chronicle open on a short window (1280x800, or 150% zoom), the
  cabinet paper packs tighter so it fits without scrolling: its title and the
  Decide and Sleep on it buttons move up beside the folder's tab, and the
  briefing takes the event picture's width.
  ([#173](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/173))
- The game-over card no longer scrolls: its verdict, what you were told,
  the history books, your record, legacy, politics and the road you took
  are now tabs under the headline, one page at a time, with the way back to
  the title always in view.
  ([#173](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/173))
- The morning paper after each decision now comes in pages (front page, the
  rival papers, voices from the street, and the inside pages with follow-ups
  and the cabinet), so it fits the window without scrolling. "Turn the page"
  (or Enter) moves on; the tabs at the top jump straight to a page.
  ([#173](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/173))
- The top bar no longer carries the Classic, Chronicle, Hidden stats and
  Advisor estimates checkboxes. They are set-and-forget settings, so they live
  in Options (Gameplay) only. A small Menu button in the top bar opens the
  pause menu, as Esc does.
  ([#190](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/190))
- Your party's star, the faction pawn in option effects, the election ticks
  and crosses on the end-of-run chart and the chosen tick on the privacy
  buttons are now drawn as pixel icons instead of font glyphs.
  ([#183](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/183))
- The last font symbols on the desk are now pixel icons from the game's icon
  sheet: the hooked arrow on "because of" lines in the Chronicle and the
  timeline, the coloured dots on the end-of-run chart's legend, and the
  hidden-stats arrows in the morning report's story tallies and cabinet
  corridors lines.
  ([#183](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/183))
- The nation's dial gauges are now pixel art: a stepped brass rim, chunky
  danger and health zones, and a needle that moves in whole pixels.
  ([#183](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/183))
- Arrows, ticks and crosses come from one pixel icon sheet instead of font
  glyphs: the trend arrows under the gauges, the hidden-stats arrows on each
  option, the ministers' "for"/"against" in the cabinet room, the mood of
  each street voice and the election results on the game-over card.
  ([#183](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/183))
- Every part of the game screen now sits in the office: the top bar is a dark
  wooden strip with a brass rail, "The Nation" column is a leather desk
  blotter with tooled gold edging and corner pockets, and the cabinet-room
  prototype meets in front of the office's panelled wall. The classic layout
  keeps its plain panels.
  ([#184](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/184))
- Tick boxes (the top bar's view toggles, Hidden stats on the title
  screen, and choosing coalition partners) are drawn as pixel art to match
  the rest of the desk, and the top bar's re-election swingometer is now a
  pixel dial like the nation's gauges.
  ([#183](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/183))
- The Border Posts Move: removing the posts by force now pleases rural
  voters a little less, since the valley's farmers end up working beside
  soldiers.
  ([#353](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/353))
- The morning report now ends with the voices from the street: you read the
  news, the follow-ups and the cabinet column first, and the street's
  reactions come last, with the button that moves the game on.
  ([#191](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/191))
- Election night keeps you guessing: seats now fill the chamber from both
  ends as they are declared, seat by seat in a mixed order, so the blocks no
  longer give away the result early, and the regions declare in the order
  that keeps the race closest, with the majority won or lost as late as it
  can be.
  ([#273](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/273))
- The ministers' faces in the cabinet room are bigger: each portrait is now
  as wide as the name card in front of it, still crisp pixel art. On short
  windows or with larger text they grow only as far as the desk still fits.
  ([#193](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/193))

### Fixed

- The cabinet's name cards show each minister's whole department again: at
  1280x800 the line was cut off at the card's bottom, and with the Chronicle
  open "Foreign Affairs" and "Chief of Staff" ran past the card's sides. Long
  names now wrap onto a second line and every card grows to fit.
  ([#300](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/300))
- Text now uses one set of styles on every screen. Every button uses the same pixel lettering; before, some buttons were in the body font, depending on how they were coded. Section headings on the side panel and the phone ("The Nation", "Your Voters", "The Press Office", "The Reshuffle") now match. Small print, dropdowns and body text follow the reading font setting, so OpenDyslexic reaches text it used to miss, while the top bar keeps its fixed font so it still fits.
  ([#278](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/278))
- The Decide button no longer drops off the bottom of a 1280x800 screen once
  you pick an option. The key hints, "Sleep on it" and Decide now share one
  row under the options, and Decide stays in place (greyed out) until you
  pick one.
  ([#343](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/343))
- With the OpenDyslexic font at 1280x800, the cabinet paper's options no
  longer fall off the bottom of the desk. OpenDyslexic is drawn at about the
  standard font's size and line height (Relaxed and Wide spacing still open
  it up), option slips keep the ministers' faces beside the label, and on
  short windows the advisor estimates sit on the same line as the option.
  ([#339](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/339))
- On short windows with advisor estimates on, an option's estimates move
  under its label when they don't fit beside it. Before, picking an option
  could squeeze them into a column one letter wide.
  ([#173](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/173))
- The Credits, How to Play and privacy pages no longer scroll. Credits and
  How to Play sit in the same pixel frame as Options, with the credits in two
  columns; the privacy page ("What we collect") turns like a book, with
  Previous and Next buttons or the arrow keys.
  ([#173](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/173))
- At 150% zoom on a 1080p screen the nation panel on the left fits without
  scrolling: the dial gauges pack a little closer on short windows.
  ([#173](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/173))
- On shorter windows (1280x800, or 150% zoom) the cabinet paper packs
  tighter so it fits without scrolling: smaller heads and name cards in the
  cabinet room, slimmer margins and option slips, and breaking news no
  longer prints its headline twice. The same fix stops the paper behind the
  pause menu and the pollsters' phone from needing a scrollbar.
  ([#173](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/173))
- With the dyslexic font, the "Your voters" legend no longer loses its
  percentages at the panel edge: the vote ring shrinks to make room. The
  nation panel fits again at 1280x800, 1920x1080 and 150% scale, helped by a
  shorter cabinet line ("Government falls at 3 resignations (0 so far)").
  ([#308](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/308))
- The menus on the title, pause, options and privacy screens now share one look. The title menu's rows were a darker purple than the others.
  ([#278](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/278))
- With the cabinet folded away, a minister close to resigning now shows as
  one warning line in the nation panel instead of a full bar, so the panel
  fits late in a game at 150% zoom.
  ([#209](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/209))
- Late in a run the top bar's date ("Term 2 of 2 · September, Year 5") no
  longer runs into the party name at 1280x800: when space is short the
  "Re-election chance" words step aside (the gauge still explains itself on
  hover), and if that isn't enough the outlook moves to a second row.
  ([#299](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/299))

## [0.0.5] - 2026-12-08

### Added

- A website for the game, in its own pixel-art style: a home page with the
  office window passing from day to night, the cabinet and a download
  button for the latest tester build, plus Testers, Privacy and Press kit
  pages. Its colours come straight from the game, with the same
  colour-blind, high-contrast and dyslexia-friendly options.
  ([#264](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/264))
- "Your voters" on the left panel: the factions as a donut, each slice as
  wide as its share of the vote and filled as far as its approval reaches,
  in the meters' good, middling and bad colours. Hover a slice or its legend
  line for the details. With hidden stats the fill stops mid-band, so it
  never gives away a number. The classic layout is unchanged.
  ([#71](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/71))
- Opt-in telemetry for testers. The first time you start the game, it asks
  two questions, "Share how I play?" and "Send crash reports?", with
  nothing picked for you. Nothing is collected unless you say yes. Sharing
  sends the choices you make and how your games end, never your name or
  anything you type. "Exactly what we collect" lists every field, and
  **Options → Privacy** lets you change your answers, see what's waiting to
  be sent, reset your ID or delete everything you've sent. Only released
  versions send anything. Crash reports themselves come in a later version.
  ([#254](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/254))
- The website has a Features page: a card for each of the game's features
  with a screenshot from the game, a filter by area, "New in" badges for the
  latest release, and a lightbox for the screenshots that works from the
  keyboard.
  ([#265](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/265))

## [0.0.4] - 2026-12-07

### Added

- The options screen's Access tab now offers a dyslexia-friendly reading font
  (OpenDyslexic) and wider line spacing (Relaxed or Wide) for dilemmas,
  reports and speech bubbles. Both are saved with your settings, and can be
  set for one run with `--font dyslexic` and `--line-spacing wide`.
  ([#63](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/63))
- An Access tab in the options: a colour-blind palette (good and bad
  become blue and orange, and party colours are re-picked), a high-contrast
  palette, and reduced motion (no spinning newspapers, fades or seat count,
  and a still title scene). Text size and countdown timers are on the tab
  too. All of it is saved with your settings.
  ([#63](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/63))
- `--colours colourblind|high-contrast` and `--reduced-motion` launch
  flags, for trying them out and for screenshots.
  ([#63](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/63))
- A new conscience dilemma, "A Good Death": a backbench bill on assisted dying
  for terminally ill adults. Back it, allow a free vote, whip against it or
  promise a referendum, with a cabinet row, a hospice revolt or a campaigner's
  last letter waiting down the line.
  ([#134](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/134))
- If the law passes, "The First Year" follows: a disputed case puts the
  safeguards on trial, and you choose between a judge on every case, standing
  by the law or paying for hospice care.
  ([#134](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/134))
- Reshuffle night: once a term, between decisions, you can sack a minister
  from the phone window ("The reshuffle") and bring in the next in line, who
  starts with a fresh relationship. It costs Press and Stability, but unlike
  a resignation it doesn't count towards the cabinet walking out. Every
  ministry now has a second replacement waiting.
  ([#67](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/67))
- A sacked minister doesn't go quietly: a new dilemma, "Out of Cabinet, Into
  the Studio", asks what to do about their book.
  ([#67](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/67))
- `leader --reshuffle ID` sacks that minister after autoplay (for screenshots).
  ([#67](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/67))
- A playable prototype of a real-time cabinet room: start the game with
  `--cabinet-room` to sit in on the Selm dock strike as your ministers argue
  live in speech bubbles. Back a minister, cut one off, ask Aldo Fenn for
  the numbers, or call it before the cameras arrive. It is a test scene
  only and doesn't touch a real game.
  ([#47](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/47))
- Campaign promises: in the last quarter of each term the campaign asks for
  a manifesto pledge (no new taxes, hands off pensions, no cuts to public
  services, or nothing at all). A pledge wins over the voters it courts, and
  breaking it later, with a tax rise, a pension reform or a cut, costs those
  same voters and the press, shown "because of" the pledge. Standing
  promises are listed in the re-election chance tooltip.
  ([#58](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/58))
- A hung parliament is now your call. When no party wins a majority, you
  pick your coalition partners after election night and pay each one's
  price (a pay rise, a rates cut, farm support or a coal closure date).
  Parties whose voters are wary can still be courted, at double the cost
  and with restless backbenchers later. If you are the largest party you
  can govern alone as a minority, or you can refuse every deal and go into
  opposition.
  ([#194](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/194))
- Gamepad play, Steam Deck included: the D-pad or left stick moves, A
  decides and continues, B or Start goes back or opens the menu, and X
  sleeps on it. While you play on a pad, the on-screen hints name pad
  buttons instead of keys.
  ([#63](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/63))
- The "Form a government" card can now be played without a mouse: up and
  down walk over the partners and the buttons, and Enter (or A) acts.
  ([#63](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/63))
- Day and night in the office: every turn now falls at an hour of the day.
  Crises, urgent papers and bad news arrive at night under the desk lamp and
  the cabinet room's wall lights; the quarterly report comes at dawn when the
  news is good; quieter turns land by day or at dusk. The window shows the
  matching sky, and the colourblind and high-contrast palettes keep their
  text contrast.
  ([#213](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/213))
- The road you took: a new tab on the game-over card maps every decision
  you made in order, with gold arcs where one choice led to a later
  dilemma, dots for the delayed consequences ("because of …") and faded
  "???" boxes for dilemmas another option would have brought to your desk.
  Drag to move, scroll to zoom, hover a decision to see your choice, its
  effects and what it led to.
  ([#65](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/65))
- A dirty-money arc: a developer offers the party two million with a
  waterfront rezoning hanging over it. Take it openly, launder it through a
  dining club, refuse it, or stall; the favour gets called in, a photograph
  of your chief of staff leaving a hotel needs an answer, and if the money
  surfaces a standards committee wants the books. Cynical options pay off
  now and may be exposed later.
  ([#101](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/101))
- The election-night speech: after every election you survive, the first
  thing on your desk is the speech. Reach out to the whole country, claim
  the win, admit what went wrong, or (in coalition) share the stage with
  your partner or name the red lines. Each choice moves voters, ministers
  and your partners, and a year later the opposition plays it back to you.
  ([#172](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/172))
- The in-tray on the office desk now holds the papers you slept on: a folder
  tied in red tape for each put-off dilemma. Click it to see what is waiting
  and how many quarters until each lands on your desk again.
  ([#39](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/39))
- Play a whole game from the keyboard: `1`–`5` pick an option (the number is
  on each slip's stub), the arrow keys or `W`/`S` move between options,
  `Enter` or `Space` decides and turns the page past the morning paper, `Z`
  sleeps on it, and `Esc` opens the menu. `Enter` also answers the first-game
  guide's notes. A quiet line under the options lists the keys.
  ([#54](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/54))
- A legacy recap on the game-over card: the five decisions that moved the
  country most, with the delayed consequences that traced back to them;
  how the papers treated your politics; which ministers walked out and over
  which decision; and how many dilemmas you never saw this time, naming one
  you missed.
  ([#53](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/53))
- `--form-default` for screenshots: autoplay signs the default coalition
  deal at a hung parliament so it can reach the game-over card.
  ([#53](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/53))
- Warnings before a meter sinks you: when the Treasury, Stability or the
  Military is one typical bad decision from bringing the government down,
  its gauge gets a red frame and the minister responsible warns you on the
  desk (the Finance Minister for the Treasury, the Interior Minister for
  Stability, the Chief of Staff for the generals). No numbers, so it works
  with hidden stats.
  ([#218](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/218))
- Option slips that would cross a fail line say so: "Could bring the
  government down (Treasury)".
  ([#218](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/218))
- Every nation and faction meter now shows where it is heading: a small line
  of its last eight quarters and an arrow with the change since last quarter.
  Hover it to see what moved it, including the steady drain on the Treasury.
  With hidden stats you get only the arrow, sized roughly, and no numbers.
  ([#52](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/52))
- Replacement ministers brief in their own voice. Each successor has their
  own honesty and slant, so the central banker who takes over Finance gives
  you straighter figures than the minister they replaced, while the fixer
  who takes over as Chief of Staff tells you what you want to hear.
  ([#67](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/67))
- Ministers brief the numbers: a new gameplay option (off by default) shows
  each meter as the minister on that brief reported it this quarter, shaded
  by their honesty, their department's slant, their hidden agenda and their
  confidence in you. The briefing minister quotes their figures in the
  cabinet room, each meter's tooltip says who briefed it, and when the game
  ends a "What you were told" section shows how far off each briefing was.
  The true values underneath are unchanged.
  ([#240](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/240))
- Each minister in the cabinet room wears their mood on their chair: a heart
  when loyal, a plain face when onside, a grey cloud when uneasy and a
  thundercloud with lightning when they are on the brink of resigning. Hover
  it for the mood in words, and the exact confidence unless stats are hidden.
  ([#44](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/44))
- Events promised for a named month: when an outcome says something will
  happen "in four months", the Chronicle lists it as expected and the
  calendar pins its month. The joint statement on the Durmark cyber attack
  is the first to use it.
  ([#98](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/98))
- Music and sound. A quiet theme plays on the title and the desk, and turns
  tense when a meter is one bad call from its fail line or the election is
  close. Clicks, a page turn for each new paper, a stamp when you decide,
  and stings for election night, a minister's departure and the end of the
  run. Every sound is made by the game itself, and the master, music and
  effects volumes and "Mute all" in Options now control it. With no sound
  device the game plays on silently.
  ([#61](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/61))
- Rebindable keys: a new Keys tab in the options lets you change the keys
  for moving up and down, deciding or continuing, and sleeping on it. Pick
  an action, press Enter or click it, then press the new key (Esc cancels).
  A key already in use swaps over, Reset keys brings back W, S, Space and Z,
  and the arrows, Enter, 1-9 and Esc always work. Your keys are saved with
  your settings and also drive the title and pause menus.
  ([#63](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/63))
- The red box: each turn opens with your dispatch box on the desk. The key
  turns, the latch flips, the lid lifts and the cabinet papers slide out
  before the dilemma folder appears. It takes about a second; click or press
  any key to skip it, and Reduce motion or the Classic layout leave it out.
  `--red-box [S]` holds it at S seconds for screenshots.
  ([#212](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/212))
- The title screen shows the game's version and build (for example
  `v0.0.3 (6e0a01e)`), so bug reports can say which build they came from.
  ([#64](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/64))
- Crash logs: if the game crashes it writes `crash-<time>.log` (the error,
  where it happened, the version and the seed and turn of your game) to the
  settings folder, and the next launch offers to open that folder.
  ([#64](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/64))
- A Credits page on the title menu.
  ([#64](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/64))
- Closing the window in the middle of a game now asks first, like "Quit to
  desktop" does, and reminds you the game is saved.
  ([#64](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/64))
- Meters move: when a decision lands, each bar and dial glides to its new
  reading over a moment and the change floats up beside it ("+3", "−5", or
  arrows with hidden stats), flashing green or red.
  ([#62](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/62))
- Screens fade in when you move between the title, the desk, the report,
  the calendar and the end of the game; on the classic desk a new paper
  fades in. Reduced motion in Options turns all of this off.
  ([#62](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/62))
- A calendar between turns: a pixel-art wall calendar flips its pages from
  the month of your last decision to the next, over the whole term laid out
  month by month, with months gone crossed off, the election month marked
  and a countdown to the vote. It moves on by itself after a few seconds;
  click, Enter or Space to go on at once. With reduced motion the pages
  don't flip.
  ([#104](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/104))
- The office window now shows the season and the country's mood: snow on the
  roofs in winter, a street tree that blossoms, leafs and turns, a grey sky and
  rain when Stability runs low (smoke over the rooftops when it boils over),
  banners in the street when a faction is very angry, an election poster in the
  last months before the vote, and fireworks when you win.
  ([#68](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/68))

### Changed

- Taking the developer's donation on the register now costs a little more
  with progressives.
  ([#134](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/134))
- The "sleep on it" hint names the key you bound, not always Z.
  ([#63](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/63))
- Election night is now a full-screen show of its own, after you have read
  the term's last front page. The polls close, then Calder's regions declare
  one by one, smallest first, with the chamber filling seat by seat and a
  running count of your side against the 76 needed. The studio clock runs
  through the night, the last region gets its own drum roll, and the
  verdict lands as a stamp. It takes under a minute; click or press Space to skip
  to the result. Reduced motion goes straight to the result.
  ([#171](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/171))
- The Dry Summer: putting farmers first now costs a little more with city
  voters, and rationing a little less with farmers, so it is a closer call.
  ([#172](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/172))
- At large text sizes (Options → UI scale) the top bar moves the vote outlook
  and view settings to a second row instead of letting them overlap.
  ([#54](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/54))
- The clock counts months now, not quarters. Each decision moves the
  calendar on by one to five months (two crises can land a month apart,
  then a quiet spell), and dates read as "March, Year 2" everywhere. A term
  still has twelve decisions and the election still falls in the same
  month, and the same seed always gives the same calendar.
  ([#98](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/98))
- Building on Linux now needs the ALSA headers (`libasound2-dev`).
  ([#61](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/61))
- New type: titles, headings, buttons, tabs and nameplates use a bundled
  pixel font (Silkscreen) to match the art, and running text uses Atkinson
  Hyperlegible, a font designed for easy reading. Text sizes now follow one
  small scale, so every screen matches.
  ([#181](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/181))
- One frame style across the game: menus, the options and pause windows, the
  first-game guide, the dilemma folder, option slips, the newspaper report,
  street quotes, the chronicle notebook and speech bubbles now share square
  pixel frames with a dark outline, a 2px bevel and hard shadows. Speech
  bubbles get stepped pixel tails, and screen headings sit on brass
  nameplates.
  ([#182](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/182))
- The top bar shows the date ("July, Year 1") instead of the quarter number,
  which is still in its tooltip.
  ([#104](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/104))
- The interface around the pixel-art scenes now matches them: the top bar,
  side panel, buttons, tick boxes, tabs and windows use the game's night,
  plum and gold palette with square corners, instead of plain grey with a
  blue highlight.
  ([#179](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/179))

## [0.0.3] - 2026-12-01

### Added

- Breaking news: some crises (the Ransom Note, the River at Varn and Forty
  Ventilators) now arrive as a newspaper that spins onto the desk, with a
  countdown. Hesitate too long and events decide for you. Countdowns pause
  with the game, and "Countdown timers" in Options turns them off.
  ([#56](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/56))
- Two more ministers can turn on you. Dr. Oskar Lind signs a doctors' open
  letter warning the hospitals are "one bad winter from collapse", and Aldo
  Fenn, your Chief of Staff, is seen with a backbencher gathering names for a
  leadership challenge. Winning that contest or funding Lind's winter plan
  comes back up when Moravec or Halloran turn against you later.
  ([#38](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/38))
- Housing, pensions and same-sex marriage now echo later in your term. Rent
  controls or public homes come up in the nurses' pay ballot, loosened
  planning rules show up in the flood-insurance crisis, a raised pension age
  or a two-tier pension comes back in the teachers' strike, and the marriage
  vote colours the drought briefing and the trade bloc talks.
  ([#51](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/51))
- The nation's meters are now brass dial gauges, with a red danger arc and
  a green arc for good health. With hidden stats the needle rests in the
  middle of a band and the dial shows its word.
  ([#39](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/39))
- The chronicle is a ruled notebook with a spiral binding, written in ink.
  ([#39](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/39))
- A "Classic" switch in the top bar (or `--classic`) brings back the plain
  layout: bars, a plain card and a plain chronicle, without the office,
  folder, notebook or gauges. The pollsters are then on a button by the
  meters.
  ([#39](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/39))
- A digital arc of four dilemmas: hackers hold the health records to ransom,
  intelligence blames Durmark but can't prove it, a deepfake of a minister
  spreads before a by-election, and a firm offers a secret algorithm to catch
  benefit fraud. Earlier choices (surveillance powers, the Durmark standoff)
  change how they play out.
  ([#55](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/55))
- A honeymoon after winning an election: every sitting minister's
  confidence rises.
  ([#99](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/99))
- Coalition government now has consequences. If you need partners to govern,
  the junior partner names its price, vetoes one of your bills, and if you
  break with it you face a motion of no confidence.
  ([#99](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/99))
- Election night now has a results map of Calder: five regions (the
  capital, Selm and the coast, the Varn valley, the northern mill towns and
  the Kessel border) colour in one at a time as they declare, in the colour
  of the party that carried them, with a running list of who won where.
  ([#40](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/40))
- A big swingometer beside the map swings from your last result (or your
  standing when you took office) to tonight's vote, wobbling while the count
  is on. Click to skip to the final result.
  ([#40](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/40))
- When your time in office ends, a chart shows your projected vote and every
  meter quarter by quarter, with the elections and ministers' resignations
  marked. Click a line's name to show or hide it, and hover for the numbers
  in any quarter. Saves now record this history as you play.
  ([#82](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/82))
- Harbour Rise: after a gang massacre in Selm, the Interior minister asks for
  emergency powers. Grant them, limit them, fund prevention instead, or broker
  a quiet truce. Full powers come back ninety days later as a vote on renewing
  them, and the prisons remember both the sweep and the truce.
  ([#138](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/138))
- A guided first game: during your first three quarters, short notes point at
  one thing at a time (the nation's dials and their fail lines, your cabinet,
  the re-election gauge, the factions and the chronicle). Skip them whenever
  you like; once finished or skipped they don't come back.
  ([#60](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/60))
- "How to play" on the title screen: what you are trying to do, how a quarter
  works, how you lose and how you see the country.
  ([#60](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/60))
- Election night shows the chamber: a hemicycle of 151 seats that fills in
  party by party as results declare, with the majority line at seat 76, your
  party and partners outlined, and a legend of votes, seats and the change
  since the last election. Click the chart to skip the count.
  ([#40](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/40))
- History will judge you: the game-over screen now has three rival accounts
  of your time in office, from an admiring biographer, a hostile opposition
  paper and a school textbook written a generation later. Each picks out
  the decisions that defined you and the state you really left the country
  in. `polsim play` prints them at the end too.
  ([#70](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/70))
- The Ledger convictions: hundreds of Calder Post branch managers were jailed
  for money a faulty accounts system invented. Quash every conviction by law,
  fast-track the appeals, or pay compensation first; a few quarters later the
  inquiry finds the Post's board and a former minister from your own party
  knew, and you decide whether to prosecute, wait, claw back bonuses or settle.
  Prosecuting comes back to haunt a later cabinet scandal.
  ([#133](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/133))
- Ministers now act on their own agendas. One you keep overruling for three
  quarters in a row turns disloyal and starts working against you: Ines
  Moravec briefs the papers, Tomas Brand leaks a classified memo, Petra
  Halloran breaks ranks at the union congress. Sack them, buy them back, or
  face them down.
  ([#38](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/38))
- A minister who stays firmly on side becomes a loyal ally. Amara Vos may
  offer to take the blame for a scandal that is really yours.
  ([#38](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/38))
- Ministers have hidden personal agendas. A loyalist tells you the truth, a
  careerist keeps quiet about the risks of whatever is popular, and a plotter
  lets you walk into the option that hurts you most. You learn who to trust
  from how their advice turns out; the end of the game reveals who was who
  (`polsim play --reveal` shows them from the start).
  ([#38](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/38))
- Name cards on the cabinet table: each minister's card shows a pixel-art
  icon for their ministry, their name and the ministry they run, edged in
  their colour while they speak.
  ([#97](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/97))
- A second minister scandal: Foreign Minister Mira Castell's husband holds
  shares in the Durmark shipping firm her treaty helps. Stand by her and
  her leaked messages come next.
  ([#100](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/100))
- Four new dilemmas about everyday life: a teachers' strike before exams,
  a winter of doubled heating bills, facial-recognition cameras at Calder
  Central, and a supervised drug-use room on Kade Street.
  ([#100](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/100))
- The morning papers: under each decision's front page, two rival papers,
  the left-leaning Daily Beacon and the right-leaning Calder Sentinel, give
  their own headline on it. They praise, wait and see or attack depending
  on whose side the choice was on and how the Press treats you, so a
  hostile press shows on both papers. The terminal game prints them too.
  ([#46](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/46))
- "Eighteen": once the Durmark crisis has turned tense, the army chief asks
  for national service to return. Draft every eighteen-year-old, hold a
  ballot, pay volunteers, or buy drones and lean on allies. Conscription
  echoes later at the Kessel front line and on Liberty Square.
  ([#139](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/139))
- Content authors can gate a dilemma on any one of several flags with
  `requires = { any_flags = [...] }`.
  ([#139](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/139))
- The marsh ruling: a court freezes nine thousand homes to save the Ostra
  marshes from farm runoff. Buy out the farms, pay them to change, cut the
  nature law or keep the freeze. Buyouts can bring tractors onto the capital's
  ring road and a new farmers' party, the Furrow, that offers you a pact.
  ([#136](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/136))
- When a minister resigns, a named successor takes the seat, announced on the
  report card with a one-line bio. They start with a fresh relationship (no
  inherited grudge or loyalty), while the resignation still counts toward
  bringing the government down.
  ([#41](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/41))
- Your office now sits behind the game screen in pixel art: a panelled wall,
  a tall curtained window onto the capital at night, the Calder flag on its
  pole, and your desk along the bottom with a reading lamp, the telephone and
  an in-tray of papers. At wider windows the window and flag stand either
  side of the card.
  ([#39](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/39))
- An options screen, from the title menu and the pause menu, with three
  tabs. Video: window mode (windowed, borderless or fullscreen), window
  size, text and UI size, and VSync. Audio: master, music, effects and voice
  volume and mute, ready for when the game has sound. Gameplay: hidden
  stats, advisor estimates, chronicle, classic layout and countdown timers.
  ([#43](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/43))
- Settings are saved as you change them and applied the next time you
  start the game, including the checkboxes on the top bar.
  ([#43](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/43))
- Press Escape during play for a pause menu: resume, save, options (hidden
  stats, advisor estimates, chronicle, fullscreen), return to the title or
  quit to the desktop. Leaving asks first and reminds you the game is saved.
  ([#142](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/142))
- The press plays back. The Daily Beacon and the Calder Sentinel now dig for
  the things you hoped stayed buried (a paid ransom, a shielded informant,
  the Dorn report, the Interior's snooping) and may run them, which puts
  "The Story Breaks" on your desk. Which paper runs what depends on its
  slant, its appetite for scandal and how it feels about you.
  ([#49](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/49))
- A press office on the phone: once a quarter, grant a paper an interview,
  hand it a story about the opposition, or attack it in public. Each has a
  cost, and papers you court print kinder headlines.
  ([#49](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/49))
- Two new dilemmas that follow from it: a newspaper owner offering a truce,
  and the opposition tracing a leak back to your office.
  ([#49](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/49))
- "No Room at Harl": Calder's prisons are full. Release prisoners early, rent
  cells in Talvara, build a jail on an old army base, or stop jailing short
  sentences. Each has a cost that may only show up later.
  ([#132](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/132))
- "The Released Man": if a prisoner freed early reoffends, the victim's family
  and the papers come for your early-release scheme.
  ([#132](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/132))
- Replay files for bug reports: every finished game leaves
  `last-game.replay.json` next to the save (seed, content version and every
  decision and poll). Attach it to a bug report and it rebuilds your game
  exactly.
  ([#69](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/69))
- `polsim replay <file>` prints a recorded game turn by turn, and
  `polsim play --record <file>` records a terminal game.
  ([#69](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/69))
- `leader --replay <file> --autoplay N` steps through a replay to any turn,
  so a screenshot can be taken there.
  ([#69](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/69))
- "Sleep on it": put a decision off for two quarters instead of answering it
  now. Being seen to dither costs some stability and press at once, and
  when the paper comes back every option hurts more. Each decision can only
  be put off once, and real crises (a bomb plot, a flood, a no-confidence
  vote) can't wait at all.
  ([#66](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/66))
- Starting scenarios: pick which Calder you take over on the title screen.
  "A fresh mandate" is the usual game; "A steady hand" is a gentler first
  term with fuller coffers, calmer streets and a trusting cabinet; "After
  the crash" starts with a bare treasury and angry workers; "A fragile
  coalition" gives you a restless press and a Finance Minister who wanted
  your job. Saves and replays remember the scenario.
  ([#59](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/59))
- Voices from the street: after each decision the morning paper quotes two
  or three ordinary people from the groups it moved most (a docker in Selm,
  a dairy farmer in the Varn valley), each with a small pixel portrait,
  their name and job, and a mood colour. The angriest leads, in the biggest
  card. Some decisions have their own lines.
  ([#45](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/45), [#50](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/50))
- A new digital dilemma, "Too Young to Scroll": a grieving family's campaign
  wants social media banned for under-16s. Ban it with ID checks for every
  adult, leave enforcement to the platforms, ban phones in schools instead, or
  trust teenagers to cope. Earlier surveillance and face-scanner choices
  colour the argument, and a ban comes back a year later when the regulator
  reports that children moved to apps nobody can see.
  ([#135](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/135))
- A new economy dilemma, "Varn Water Runs Dry": the indebted private water
  company that has been pouring sewage into the Varn can't pay its debts.
  Bail it out on conditions, take it into state administration, let its
  creditors take the loss, or let it put bills up. The drought and climate
  dilemmas remember what you chose.
  ([#137](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/137))
- The dry years: three new dilemmas follow The Dry Summer on the Varn. A third
  dry year forces bans, metering, a desalination plant or water bought from
  Durmark; then you decide who gets a shrinking allocation (farms, factories
  or households), and finally what Calder's plan for a hotter climate is.
  Earlier choices in the drought, the flood arc and the Oskel dam all echo
  through it.
  ([#57](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/57))

### Changed

- Decisions now play out in the cabinet room: every minister sits side by
  side at a pixel-art table, and whoever speaks on the option you pick says
  their piece in a speech bubble above their head. Ministers who resign
  leave an empty chair.
  ([#39](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/39))
- The main screen is calmer: every option of a dilemma now fits on a
  1280×720 screen as a compact card showing the faces of the ministers for
  and against. Click an option to hear their arguments, then press
  **Decide** to commit.
  ([#96](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/96), [#35](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/35))
- The side panel shows the nation's stats, plus only the factions and
  ministers close to trouble. Faction approval and cabinet confidence open
  in full with a click, and every bar's tooltip says what it does to the
  game (for example, when it brings the government down).
  ([#96](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/96), [#35](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/35))
- The chronicle is hidden by default. Turn it on with the **Chronicle**
  box in the top bar.
  ([#96](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/96), [#35](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/35))
- Brighter text and clearer panels for legibility.
  ([#96](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/96), [#35](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/35))
- The starting scenarios have moved off the title menu onto their own
  "Choose your start" screen after "Take the oath". Each start is labelled
  Easy, Normal or Hard and says plainly what makes it so.
  ([#150](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/150))
- Each dilemma now arrives as an opened manila cabinet folder on your desk,
  and its options are numbered paper slips. The option you pick gets a red
  "CHOSEN" rubber stamp before you decide.
  ([#39](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/39))
- New games start with hidden stats on: meters read as words and arrows
  instead of numbers, as your ministers would describe them. The "Hidden
  stats" toggle still switches to exact numbers, and `leader --show-stats`
  starts with numbers shown.
  ([#92](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/92))
- Joining the Northern Trade Bloc and fast-tracking refugee doctors now
  carry real costs, so they are no longer the obvious choice.
  ([#100](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/100))
- The report after each decision is now the next morning's front page of
  *The Calder Courier*: the dilemma as the kicker, your choice as the
  headline, the outcome as the standfirst and each consequence as a line of
  the story. Exact changes sit in a small "The numbers" box (left out when
  stats are hidden). Delayed consequences and echoes of earlier decisions
  run as follow-up stories, the ministers' mood as "Cabinet corridors", and
  election night as a TV graphic set into the page.
  ([#37](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/37))
- The telephone on your desk now rings the pollsters: click it (or "Ring the
  pollsters" under the faction meters) to open a small window with the latest
  poll and the buttons to commission another. The polls no longer sit inside
  the faction list, where they were easy to miss.
  ([#39](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/39))
- Minister portraits and the title scene now stay crisp at any UI scale or
  hi-DPI setting (150%, 200% and so on), instead of only at whole-number
  display scales.
  ([#34](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/34))
- The game's art is built into the program, so a portrait missing from the
  `content/` folder no longer falls back to initials. Dropping a PNG into
  `content/portraits/` still replaces one.
  ([#34](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/34))
- The top bar now shows your **re-election chance** on a small swingometer:
  the line at the top is a majority, the needle shows the seats your
  government would hold, and the percentage is how often you keep office
  across the swing the campaign and the quarters left could still bring.
  Hover it to see the projected vote and what is costing you most. With
  hidden stats it reads ahead, too close to call or behind.
  ([#36](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/36))

### Fixed

- The cabinet table and seats no longer jump up and down as you pick
  different options: the room keeps space for the longest speeches of the
  whole dilemma, and shorter speech bubbles hang down from the top of it.
  ([#144](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/144))
- Your party is now marked with a ★ everywhere parties appear: the top bar
  (which spells out "Your party: Civic Union" on the first turn), the
  election results, where your row is bold and labelled "your party", and
  the opinion poll, whose vote line now names your party.
  ([#95](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/95))
- In the cabinet room, two neighbouring ministers' speech bubbles no longer
  push one bubble sideways off its speaker; bubbles narrow instead so each
  sits over the minister who is talking.
  ([#39](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/39))
- "One Dose": the lines about Mila's father and Edvin Raske's offer now say plainly what they mean.
  ([#94](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/94))
- The game no longer crashes when the window is very narrow at a large UI
  scale.
  ([#34](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/34))
- "The Dry Summer" no longer reads like a different river when it follows the
  Varn floods: the briefing now says it is the same Varn, and if you flooded
  the valley farms, those farmers say the state owes them the water.
  ([#93](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/93))

## [0.0.2] - 2026-11-30

### Added

- A new title screen: the Calder parliament at dusk in animated pixel art,
  with a setting sun, twinkling stars, drifting clouds, parallax skylines,
  waving flags and people crossing the square. "Press any key" opens the
  main menu, which you can drive with the mouse or the arrow keys and Enter.
  ([#42](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/42))

### Changed

- Elections are now a real multi-party contest. Your approval turns into
  votes for the Civic Union against four opposition parties, votes become
  seats in a 151-seat parliament, and you stay in office if you can command
  76 seats, alone or with partners who still trust you. 38% can be a win;
  the election card shows every party's votes and seats, the coalition you
  formed or failed to form, and the two factions that cost you most.
  ([#32](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/32))
- The projected vote, polls and the terminal game now show your party's
  share of the vote rather than an average of faction approval.
  ([#32](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/32))

## [0.0.1] - 2026-11-29

### Added

- The flood season: a three-dilemma arc in which the Varn bursts its banks.
  Choose who gets flooded, who pays to rebuild, and whether to dam the river.
  ([PR #15](https://github.com/Earlyflash/TheWeightOfOfficeGame/pull/15))
- Tester builds: each release on GitHub has a Windows zip and a Linux tar.gz
  with a README on how to run the game and report bugs.
  ([PR #18](https://github.com/Earlyflash/TheWeightOfOfficeGame/pull/18))
- Ministers appear as pixel-art characters. Briefings and advice are shown as
  speech bubbles: green from the left when a minister backs an option, red
  from the right when they oppose it. Placeholder portraits for now; drop a
  PNG into `content/portraits/` to replace one.
  ([PR #5](https://github.com/Earlyflash/TheWeightOfOfficeGame/pull/5))
- Save and continue: the game autosaves after every decision, and the title
  screen offers **Continue** to resume on the same quarter and dilemma. The
  save is cleared when the game ends. Saves live in `~/.local/share/the-weight-of-office/`
  (Linux) or `%APPDATA%\the-weight-of-office\` (Windows).
  ([PR #16](https://github.com/Earlyflash/TheWeightOfOfficeGame/pull/16))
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
  ([PR #23](https://github.com/Earlyflash/TheWeightOfOfficeGame/pull/23))
- Four new dilemmas of conscience, where there is no clearly right answer: a
  kidnapped aid worker and a ransom, a rich donor who wants his daughter moved
  up the transplant list, an informant who once committed a murder, and one
  dose of a drug with two patients who need it. Choices come back later, and
  some of them link to each other.
  ([PR #24](https://github.com/Earlyflash/TheWeightOfOfficeGame/pull/24))
- Opinion polls. With hidden stats on, commission a poll from the left
  panel to see each faction's approval and your vote as a figure with a
  margin of error ("Workers 63% ±3"): a free street poll once a year (±6),
  a standard poll (±3, costs Treasury) or a private poll (±1, costs more).
  One poll a quarter; old polls fade out.
  ([PR #28](https://github.com/Earlyflash/TheWeightOfOfficeGame/pull/28))

### Changed

- The central bank standoff is now a real choice: leaning on the governor in
  private spares mortgage holders and farmers straight away, at the risk of
  an inflation spiral that costs Calder its economy and its credibility
  abroad, so respecting the bank's independence is no longer the obvious
  answer.
  ([PR #12](https://github.com/Earlyflash/TheWeightOfOfficeGame/pull/12))
- The Selm docks strike is a harder call: the phased compromise can now
  unravel into wildcat walkouts or lose freight to Durmark, and standing back
  can end in a docker's death. The rest of the Selm arc (the rail strike, the
  nurses' ballot, Emil Varga's mother) now turns up far more often.
  ([PR #14](https://github.com/Earlyflash/TheWeightOfOfficeGame/pull/14))
- The Wilk inquiry can no longer be quietly buried. Redacting the report
  costs you your Justice Minister and is likely to leak, so publishing in
  full or sacrificing your chief of staff are real choices, and Wilk's
  tell-all memoir now turns up in more careers.
  ([PR #17](https://github.com/Earlyflash/TheWeightOfOfficeGame/pull/17))


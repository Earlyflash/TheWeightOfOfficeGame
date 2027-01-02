# Content schema

All game content lives in `content/`. Files are TOML and unknown fields are
rejected, so typos fail loudly. Run `polsim validate` after every edit.

Players can write dilemmas too, in packs of their own that only add to the
game: see `docs/PACKS.md`. A new field that holds flags has to be known to
`crates/sim/src/packs.rs`, which puts a pack's id in front of its flags; a test
fails until it is.

## `world.toml`

```toml
[game]
title = "The Weight of Office"
country = "the Republic of Calder"
leader_title = "President"      # default "President"
turn_label = "Turn"             # default "Turn"
turns_per_term = 12
terms = 2
election_noise = 3.0            # +/- random swing on election day
months_per_turn = 3             # the clock counts months; average gap (default 3)
month_gap = [1, 5]              # fewest/most months one turn moves on (default [1, 5]);
                                # min <= months_per_turn <= max. A term's gaps always
                                # sum to turns_per_term * months_per_turn, so elections
                                # fall on fixed months. Gaps are seeded per term.

[[stats]]                       # national meters
id = "treasury"                 # snake_case, unique across everything
name = "Treasury"
description = "Tooltip text"
start = 40
min = 0                         # default 0
max = 100                       # default 100
per_turn = -1                   # drift...
drift_every = 1                 # ...applied every N turns (default 1)
fail_below = 0                  # game over at or below (optional)
fail_above = 100                # game over at or above (optional)
fail_text = "Shown on game over"
bands = ["collapsing", "strained", "steady", "healthy"]  # optional: words for the
                                # hidden-stats view, worst first (2-6, distinct).
                                # Split evenly from the fail line (or min) to max.
danger_advisor = "finance"      # optional, needs a fail line: the minister who
danger_text = "Not one more hit." # warns you when the meter is one typical bad
                                # decision from its fail line. The margin is derived:
                                # the upper quartile of the hits options deal this
                                # meter, plus a quarter's drift toward the line.
                                # The desk also marks options that would cross it.

[[factions]]                    # same fields as stats, plus:
weight = 3.0                    # share of the electorate; leave it out for an
                                # institution (see below)
stances = { fairness = 0.6 }    # optional: traits these voters want (see Electorate)
wealth = { low = 0.5, middle = 0.45, high = 0.05 }  # their split across the wealth
                                # bands, adding up to 1; needed once there are bands

[[advisors]]
id = "finance"
name = "Ines Moravec"
role = "Minister of Finance"
faction = "business"            # optional
```

A faction with no `weight` is an **institution**, like the Military: it has a
meter, a minister and voices, but no votes. It needs a fail line, can't have
`stances`, `wealth`, regional `voters` or a party's `appeal`, isn't polled,
isn't moved by your record, and can't be shielded with political capital.

**Elections**: at the end of each term the election model in
`crates/sim/src/election.rs` counts a vote (after a random national swing of
up to `election_noise` approval points):

```toml
[election]
party = "Civic Union"     # the player's party
seats = 151
conversion = 0.8          # share of approving voters who vote for you (0-1)
threshold = 4.0           # % of the vote needed to win any seats

[[election.parties]]      # the opposition; none = one generic opposition
id = "common_cause"
name = "Common Cause"
description = "Tooltip text"
appeal = { workers = 3.0, young = 1.0 }  # who it draws when they don't vote for you
partner_min = 53.0        # joins your government if its factions' approval of you
                          # (weighted by appeal) is at least this; omit = never
appeal_traits = { environment = 0.5 }  # optional: extra draw per point of a voter
                          # group's stance on a trait (see Electorate); a group that
                          # hates the trait is drawn less
```
In `[election]`, `honeymoon = 5` (0-100, default 0) is the confidence every
sitting minister gains when you win an election and stay in office, logged
with `honeymoon_text`. After such a win the sim sets flag `coalition` and
`partner_<party id>` for each partner when you govern with partners, and
clears them when you govern alone; `content/dilemmas/coalition.toml` reads
them.

**Forming a government.** With `[election.forming]` set, a hung parliament
(you short of a majority alone, in any term but the last) stops after
election night and the player chooses (`Game::form_government`): partners
whose seats with yours make a majority, each paying its `deal`; a minority
government if you are the largest party; or opposition, which ends the game
as a lost election. Without the table the sim picks the biggest willing
partners, as before. The balance bots always take that old choice.

```toml
[election.forming]
court_margin = 6.0        # a party this many points short of partner_min can still be courted...
court_factor = 2.0        # ...but its deal's losses cost this many times as much
court_flags = ["coalition_courted"]   # set when you court one
refuse_text = "Log line when you go into opposition."
[election.forming.minority]           # a Deal: governing alone without a majority
ask = "Shown before you choose."
text = "Shown after."
effects = { stability = -4 }
why = { stability = "Every effect needs a why." }
set_flags = ["minority_government"]

[election.parties.deal]   # on each [[election.parties]] with partner_min
ask = "A public-sector pay rise in the first budget."
text = "Outcome when you sign."
effects = { treasury = -2, workers = 3 }
why = { treasury = "...", workers = "..." }
seat = "agriculture"      # optional: the party's own minister takes this seat
```
`minority.set_flags` and `court_flags` are cleared at the next election.

**Partner ministers** (#385). A deal with a `seat` puts the party's own
minister in your cabinet when you sign: the first successor of that seat
whose `party` is the partner's id takes it, and the minister there stands
aside. The report announces them with their party, their name card takes the
party's election-night colour, and the Ministries overview names the party.
They leave with their party: when you next take office without it, the next
of your own successors in line takes the seat. Party successors are never
ordinary replacements after a resignation. The validator requires a deal's
`seat` to have a successor of that party, and every successor with a `party`
to be named by that party's deal.

**Leading the opposition** (#205). With `[election.opposition]` set, an
election loss (or refusing every deal) that leaves your party at least
`min_seats` offers "Lead the opposition" on the game-over card
(`Game::lead_opposition`). The game goes on with `dilemma` on the desk; for
now deciding it ends the run as `Ending::Opposition` ("to be continued"),
with `ending_text`. The dilemma must be `followup_only` and not
`deferrable`, so it never comes up in government. Bots never take the offer.
History fragments can name the `opposition` ending.

```toml
[election.opposition]
min_seats = 30            # 1..seats
offer = "Shown beside the button."
text = "Log line when you take it."
dilemma = "opposition_first_budget"
ending_text = "The ending's paragraph."
```

**By-elections** (#242, `crates/sim/src/byelection.rs`). With
`[election.byelection]` set, one of your party's seats falls vacant once a
term, on a seeded turn, and its region votes. The seat changes hands in
`Game::parliament` until the next general election, but losing it never ends
a game. There are none in a scenario with a goal.

```toml
[election.byelection]
turns = [5, 8]            # first and last turn of the term (from 1) it can fall on
dilemma = "byelection"    # its paper; followups due that turn wait a quarter
midterm = -4.0            # approval points any government loses at one
noise = 5.0               # its own swing, up to this many points either way
rally = 0.5               # share of the smaller parties' vote that goes to
                          # whoever can beat you
transfer = 0.8            # share of your vote that follows you to a partner
spin = 16.0               # points of your lead an utterly crooked minister bends
ballots = [17000, 29000]  # fewest and most people who vote
independent = "Added to the result when the seat costs you your majority."

[[election.byelection.forecasts]]   # exactly two, from different ministers
advisor = "interior"
lines = ["...", "...", "...", "...", "..."]  # you lose badly, lose, too close,
                                             # hold, hold comfortably
[[election.byelection.seats]]       # another seat each term
name = "Selm Harbour"
region = "selm_coast"
vacancy = "Your member for Selm Harbour died ..."  # opens the paper
```

The paper is `followup_only`, repeatable, not `deferrable` and has no
`requires`. `{seat}` and `{partner}` are filled in there, wherever a
minister's placeholder would be. Every option says how you fight:

```toml
[dilemma.options.byelection]
lift = 5.0                # approval points it is worth in that region
stand_aside = true        # or: back a partner's candidate (coalition only)
```

The sim sets `byelection_won` or `byelection_lost` (never both, and neither
when you stood aside) until the next by-election. Automated runs of the game
hold none unless `--byelections` is given, so seeds in `scripts/ui-walk.sh`
don't move; `--expect independent` finds one that cost a majority.

Election night's results map comes from `[[election.regions]]` and
`[election] map`:

```toml
[election]
map = [                   # one character per cell; `.` = sea or abroad
  "..CCVV..",
  ".SSCVVK.",
]

[[election.regions]]
id = "capital"
name = "The capital"
key = "C"                 # marks this region's cells on the map
voters = { workers = 0.6, business = 1.0 }  # this faction's voters living here,
                          # in the same units as the factions' weight
```
Each faction's `voters` across all regions must add up to its `weight`, so
the regions are a breakdown of the national vote, not a second model; the
validator checks that, that every key is on the map and every map character
is a key, and that the rows are the same length. A region declares for the
party with most of its votes. No regions = no map.

**Electorate** (`sim::electorate`, design in `docs/ELECTORATE.md`): voters are
groups, one per voting faction x region x wealth band. You have a hidden **record**
from 0 to 100 on five traits: `security`, `fairness`, `tradition`,
`prosperity` and `environment`. Records start at 50 and never drift.

```toml
[electorate]
k = 0.3                   # approval points per record point off 50, for a group
                          # whose stance on the trait is 1

[[electorate.wealth]]     # wealth bands, poorest first; none = no split
id = "low"
name = "Low income"
stances = { fairness = 0.3 }

[[election.regions]]      # as above, plus (both optional):
stances = { tradition = 0.3 }
wealth.workers = { low = 0.35, middle = 0.5, high = 0.15 }  # its own split here
```

A stance runs from -1 (hates the trait) to 1 (wants it). A group's stance is
its faction's plus its region's plus its band's, stopped at -1 and 1, and its
approval is the faction's meter plus `stance x (record - 50) x k` for each
trait. The faction approval everyone sees is the average over its groups.

An effect can name a trait like any meter, with its `why`:
`effects = { fairness = 3 }`. The player never sees a record: reports show the
approval it moved with each faction instead, with the trait's `why` for any
faction the option doesn't also move directly. `requires.min`/`max` can read a
record too, but scenarios and the statistics bureau can't.

Add a trait effect where a decision says what you stand for, not just who it
helps; leave it out where it only picks between groups. 2 to 6 points, on one
or two traits an option: 5 points moves a group that fully wants the trait by
1.5. `environment.toml` is the example.

Elections count the groups. Your vote is the sum over groups, by size, of
`approval x conversion`; each group's other voters split between parties by
`appeal` to their faction plus `appeal_traits` times the group's stances. The
election night verdict names the two groups that moved the result most since
the last election. `polsim balance --json` reports `lost_by_type` and
`lost_by_region`: who cost the bots the elections that ended their games
(`worst` = in how many they cost most, `points` = the mean vote share). Seats are D'Hondt.
You stay in office with a majority of seats, alone or with willing partners
(biggest first); otherwise it is game over. Surviving all terms is
the win condition ("retired").

## `world.toml` — cabinet & politics

```toml
[cabinet]
heeded = 5            # confidence gained when you pick an option a minister backed
overruled = 8         # lost when you pick an option they argued against
sidelined = 2         # lost when they backed a different option and you ignored it
resign_below = 20     # resigns at or below this
max_resignations = 3  # this many resignations = government falls (game over)
resignation_effects = { press = -10, stability = -3 }
collapse_text = "..."
disloyal_below = 40   # below this for disloyal_after quarters in a row:
disloyal_after = 3    #   the sim sets flag disloyal_<id> (0 = off)
loyal_above = 70      # at or above this for loyal_after quarters in a row:
loyal_after = 3       #   the sim sets flag loyal_<id> (0 = off)
agendas = { loyalist = 4, careerist = 2, plotter = 1 }  # hidden agenda weights
max_plotters = 1      # extra plotter draws become loyalists
reshuffles_per_term = 1  # sack a minister between decisions, once a term (0 = off):
                         #   the next successor takes the seat, the sim sets
                         #   sacked_<id>, and it is not a resignation
reshuffle_effects = { press = -4, stability = -2 }  # its cost (never positive)
move_grudge = -6      # Reshuffle night swaps instead use the term's reshuffle:
                      #   two ministers trade departments, taking their name,
                      #   honesty, slant, leaning, agenda, confidence and
                      #   loyal_/disloyal_ flag with them (the brief and the
                      #   successors stay). Each loses this much confidence
                      #   (-100..0), unless loyal; a swap that would make one
                      #   resign is refused
proven_right_confidence = 5  # 0..20; a minister who argued against a
                      #   decision whose delayed effect later lands and hurts
                      #   (net negative) gains this, a proven-right count
                      #   (cabinet card tooltip) and a line in the news from
                      #   their seat's proven_right pool; whoever argued
                      #   for that decision loses the same. 0 = off
votes_per_term = 1    # "Put it to cabinet": dilemmas a term you may let the
                      #   cabinet vote on (0 = off). Each minister votes for
                      #   the option they argue for; one who backs nothing
                      #   votes for the option best for their `cares` that
                      #   they haven't argued against, or abstains if none
                      #   stands out; ties are drawn by lot. The
                      #   winner binds you and nobody loses confidence for
                      #   being overruled. Not offered on urgent, campaign or
                      #   speech cards. A second vote in one game sets the
                      #   flag rule_by_cabinet (history.toml reads it)
vote_effects = { press = -4 }  # its price (-20..0, at least one meter)
vote_why = { press = "Columnists ask whether the {leader} ..." }  # a reason each

[politics]            # DESIGN EXPERIMENT: press bias against left governments
press_bias_left = 0.75   # press lost per point of average left lean; 0 = off
press_bias_right = 0.0
bias_every = 2
min_decisions = 4

[[advisors]]          # the cabinet
id = "finance"
name = "Ines Moravec"
role = "Minister of Finance"
confidence = 60       # starting confidence (default 60)
resign_text = "Shown when they resign."
disloyal_text = "Shown when they turn disloyal (optional)."
loyal_text = "Shown when they become a loyal ally (optional)."
proven_right = ["I did put the costs in writing.", "..."]  # said when a
                      #   warning comes true; at least two per seat while
                      #   cabinet.proven_right_confidence is on
reactions.heard = ["The numbers add up.", "..."]       # optional: said in the
reactions.overruled = ["I'll send you the bill.", "..."] #   Courier's "Cabinet
reactions.passed_over = ["We hold the chequebook.", "..."] # corridors" after a
                      #   decision (#380); once given, at least two per pool
agenda = "plotter"    # optional: fix the hidden agenda instead of drawing it

[[advisors.successors]]  # optional, in order: who takes the seat after a resignation
name = "Hal Rennick"
bio = "One line for the 'New Minister for …' announcement."
confidence = 60       # optional; defaults to the seat's starting confidence
resign_text = "Shown if they resign too (optional)."
agenda = "loyalist"   # optional; successors default to loyalist (they owe you the job)
honesty = 90          # optional; their own honesty when briefing, else the seat's
slant = "rosy"        # optional; which way they shade figures, else the seat's
leaning = 1           # optional, -3 (left) .. +3 (right); 0 = none
bias = "a free-trader" # needed with a leaning; shown when you choose them
unlock = "caretaker"  # optional: in line only once that scenario is beaten
                      #   (see "Rewards for beating a scenario")
party = "new_dawn"    # optional: a coalition partner's minister (see `seat` on deals)
```

**Successors.** When a minister resigns, the next `successors` entry takes the
seat (unless that resignation brings the cabinet down). The newcomer starts a
fresh relationship: their own starting confidence, no loyalty streak, and
`loyal_<id>`/`disloyal_<id>` cleared. The resignation still counts toward
`max_resignations`, `resigned_<id>` stays set, and every other flag, meter and
scheduled effect carries on. With no successors left, the seat stays empty.
A successor's own `honesty` and `slant` replace the seat's in their
briefings, so a new minister can report the same department quite
differently; the validator rejects a successor honesty outside 0-100.
A successor's `leaning` changes what they say in cabinet once seated: they
keep quiet on `against` advice for options whose `lean` is on their side,
and on `for` advice for options leaning the other way (options with lean 0
are unaffected). Their real view still moves their confidence, as with a
hidden agenda. The `bias` is appended to their bio ("Seen as …") when you
pick between candidates and when they take the seat. The validator rejects
a leaning outside -3..3 or one without a bias.

Turning disloyal clears `loyal_<id>` and the reverse. The streak restarts once
the flag is set, so an option that `clear_flags` it (a minister brought back
in) holds until they sour again. Content reads these flags like any other;
`content/dilemmas/cabinet.toml` has the dilemmas that do.

**Hidden agendas.** At game start each minister draws an agenda from
`cabinet.agendas` (its own RNG stream, so it doesn't change the rest of a
seeded game). It never shows during play and is revealed when the game ends.
It changes which of a minister's `advice` lines the player hears on the
pending dilemma's available options:

- `loyalist`: every line (honest, even when unwelcome).
- `careerist`: no `against` on the most popular option (faction effects by
  faction weight), no `for` on the least popular.
- `plotter`: no `against` on the option that hurts you most (net of every
  meter, including active callbacks and delayed effects by chance), no `for`
  on the one that helps most.

Confidence still follows a minister's real view, said or not, so a silent
minister who minds being ignored is one way to catch them out. Write advice as usual; just don't rely
on a single minister being the only voice against an option, since a plotter
may stay silent and that option then looks unopposed. That trap is the point.

### Anonymous leaks (`[cabinet.leaks]`)

A minister you keep overruling may brief the Calder Courier, and the player
has to work out who (#211, `crates/sim/src/leaks.rs`).

```toml
[cabinet.leaks]
overruled = 4          # leaks once overruled this many times more than heeded (0 = off)
chance = 30            # percent a quarter, once somebody is that fed up
again_chance = 60      # ...while a leaker is at large or `leak_tolerated` is set
cooldown = 4           # quarters between leaks
clue_accuracy = 75     # percent of clues that point at the leaker
effects = { press = -2 }  # what a leak costs (never positive), with a why each
why = { press = "..." }
caught = "leak_caught" # queued when an option's delayed effect sets leak_trap_sprung
[[cabinet.leaks.pairs]]   # a seat is in at most one pair
suspects = ["finance", "labour"]
text = "The news line when it leaks."
dilemma = "leak_pay_figure"   # the hunt; followup_only, queued the same quarter
```

The most overruled minister leaks (a tie is drawn by lot); loyal allies never
do, and decisions put to a cabinet vote or left to a deputy don't count. The
rolls use their own Rng. The sim keeps these flags, and content reads them:

- `leaker_<id>`: at large. Hidden, so use it only in `requires` of the hunt
  and of `delayed` effects, never for text shown before the hunt is over.
- `leak_clue_<id>`: whom the clue points at. Give each hunt a callback for
  both suspects, and word them so that neither sounds more certain.
- `leaker_gone_<id>`: the leaker lost their seat, so a sacking was right.

A swap moves the leaker with the person. In an option's `confidence`, the
name `leaker` stands for whoever it is. Clear every `leaker_<id>` once the
matter is settled, or the leaks go on. `content/dilemmas/leaks.toml` has the
shipped hunts.

### Ministries overview (`remit`, `cares`)

The Ministries window (#97, opened from a name card on the cabinet table)
lists each seat with what it is responsible for and the meters it cares
about. Presentation only; the simulation never reads either field.

```toml
[[advisors]]
id = "finance"
remit = "Sets the budget and taxes, borrows for the state ..."  # one sentence
cares = ["treasury", "economy", "business"]                    # stats or factions
```

Unlike `briefs`, a meter may be on several ministries' `cares`. The
validator rejects a remit over 160 characters, a `cares` entry that is not
a meter or is listed twice, and (once any advisor has a remit) an advisor
without one.

### Briefed values (`honesty`, `briefs`, `slant`, `[briefings]`)

The first step of the core pillar (docs/DESIGN_PILLAR.md). Each advisor may
report some meters to you each quarter:

```toml
[[advisors]]
id = "finance"
honesty = 65                                  # 0-100, default 100
briefs = ["treasury", "economy", "business"]  # stats or factions
slant = "gloomy"                              # or "rosy"; default gloomy

[briefings]
max_skew = 12              # points a fully dishonest minister shades by
low_confidence_below = 40  # below this confidence in you...
low_confidence_widen = 1.5 # ...the slant widens by this factor
loyalist = 0.5             # multipliers by hidden agenda
careerist = 1.0
plotter = 1.5              # a plotter is always rosy
```

The reported value is the truth moved toward the slant by
`max_skew * (100 - honesty) / 100 * agenda * widen * u`, with `u` drawn in
[0.5, 1] from an Rng seeded by the game seed, turn and meter, so it is
deterministic and never moves the game's own random stream. With the seat
vacant the truth is reported. The truth itself never changes: bots and
`polsim balance` read it, and the GUI shows reported values only with the
"Ministers brief the numbers" option. The validator rejects honesty outside
0-100, a brief on an unknown meter or a meter on two briefs, and (once any
advisor briefs) a meter claimed by no minister.

### Statistics bureau (`[bureau]`)

An independent office that publishes the true figures one quarter late
(#241, `crates/sim/src/bureau.rs`), so a player can check a minister's
briefing after the fact. It never moves a meter.

```toml
[bureau]                   # optional; no table = no bulletins
name = "The Calder Statistics Bureau"
meters = ["treasury", "economy"]
tolerance = 1              # 0-20; a briefing this close to the figure isn't remarked on
captured_skew = 12         # 0-30; a captured bureau adds half to all of this
```

Each quarter the sim notes the true value of each meter and what its minister
said. The bulletin (`Game::bulletin`) is the note from the last quarter you
played. The GUI shows it as a slip beside "The nation" and, with "Ministers
brief the numbers" on, names any minister whose briefing was off.
Dilemmas steer it with flags the sim reads: `bureau_held` stops the bulletins
until `bureau_released` is set too (the validator insists something sets it),
and `bureau_captured` makes the figures rosier than the truth until cleared.

### Conflicting briefings (`[briefings.backing]`, `[dilemma.briefings]`)

On some dilemmas two ministers disagree about the *facts* (#210). The player
may believe one of them, or neither, before deciding; who was right changes
what the decision leads to, and comes out some turns later as a news item
with "because of ...".

```toml
[dilemma.briefings]              # on a dilemma, before its options
in_turns = 2                     # 1-6: turns until the truth comes out
[[dilemma.briefings.accounts]]   # exactly two, from different ministers
advisor = "finance"
text = "The strike fund is empty in three weeks."       # said in the cabinet room
truth = "The union's accounts show three weeks' money." # the news if they were right
[[dilemma.briefings.accounts]]
advisor = "labour"
text = "..."
truth = "..."

[dilemma.options.if_right]       # on EVERY option: one entry per account
finance = { text = "You paid to end a strike that was nearly over.", effects = { press = -2 } }
labour = { text = "The price looks fair now.", effects = { economy = 2 } }
```

The news reads `truth`, then the option's `if_right` text, then the backing
line below. Keep each under 170 characters. A good pair is two claims about
one checkable fact, both believable, and neither contradicted by the
dilemma's `text`.

```toml
[briefings.backing]              # world.toml
trusted = 2                      # confidence the minister you believe gains
doubted = 3                      # ...and the other loses, when you decide
text = "You tell the cabinet you believe {minister}."
right_effects = { press = 2 }    # when the truth comes out: you were right...
right_text = "..."               #   (losses in `if_right` are halved too)
wrong_effects = { press = -3 }   # ...or wrong
wrong_text = "..."
clue_text = "The sign was there: {clue}."   # see "Clues" below
```

Which account is true is drawn from its own Rng (game seed and dilemma), so
it never moves the game's random stream. Each minister's account is weighted
by how straight they brief: their `honesty`, bent by agenda and low
confidence as for briefed values. If either seat is vacant there is no
disagreement and `if_right` is ignored. Each minister's **track record** (how
many of their accounts proved right) follows the person, starts afresh with a
successor, and shows as squares on their name card (solid = right, hollow =
wrong) and in the Ministries overview. The validator rejects anything but
two accounts from different ministers, an option missing an `if_right` entry
or with the same effects for both, and briefings on campaign, speech or
urgent dilemmas.

**Whose truth it was, for later dilemmas** (#633). An account can set flags
when it proves right, whatever the player chose:

```toml
[[dilemma.briefings.accounts]]
advisor = "finance"
set_flags = ["zero_hour_banks"]  # set as the truth comes out
```

A dilemma that reads one has to arrive after the truth: `followup_in` no
smaller than `in_turns` (news lands before the next paper is drawn). With one
of the two seats empty nobody is proved right and no flag is set, so write the
other case as "not set" (`not_flags`) rather than with a second flag.
`content/dilemmas/zero_hour.toml` is the example.

#### In writing (`[briefings.writing]`)

Once per disputed dilemma, before deciding, the player may ask one of the
two ministers to put their account in writing (#624). The minister signs or
hedges. It works on every dilemma with `[dilemma.briefings]`; nothing in the
dilemma itself needs writing for it.

```toml
[briefings.writing]              # world.toml
cost = 2                         # confidence the minister asked loses at once
true_signs = 0.9                 # chance that a true account is signed
false_signs = 0.15               # ...and a false one, by a perfectly straight minister
false_shading = 0.6              # added per full step of shading (honesty, agenda, confidence)
false_most = 0.75                # never more than this; must stay below true_signs
signed_wrong_text = "..."        # you believed {minister}, who signed and was wrong:
                                 #   replaces wrong_text, and wrong_effects are halved
leaked_effects = { press = -2 }  # you believed the other one, and {minister}, who signed,
leaked_text = "..."              #   was right: added to the news

[briefings.writing.lines.finance]   # one table per advisor
signs = ["...", "..."]           # at least two of each, 70 characters at most
hedges = ["...", "..."]
```

Write the lines in the department's voice, never the person's (successors
say them too), and about no particular fact, since any dilemma may use them.
The answer is drawn from its own Rng, like the truth, so it never moves the
game's random stream. It is kept if the dilemma is put off.

#### Clues (`[[dilemma.briefings.accounts.clues]]`)

Small things a watchful player could notice *before* deciding (#564). Which
account is true is settled when the dilemma reaches the desk, and stays so
if it is put off or a seat changes hands. The true account's clues then show
in the paper read just before the dilemma ("Also this morning" on the papers
page, "Overheard" on the street page; a page of their own in large text) and in the chronicle.

```toml
[[dilemma.briefings.accounts]]
advisor = "finance"
text = "..."
truth = "..."
[[dilemma.briefings.accounts.clues]]
source = "paper"                 # or "street"
text = "The dockers' union has put its holiday home up for sale..."  # 150 characters
noticed = "the union's holiday home, up for sale in a hurry"         # 70, no full stop
[[dilemma.briefings.accounts.clues]]
source = "street"
text = "My brother-in-law asked me if the mill takes men for nights."
by = "Rena, spinner, the northern mill towns"   # street clues only
noticed = "a docker asking about night work at the mill"
```

A clue points towards the truth but doesn't settle it: write something that
also has an innocent explanation, and never repeat what the minister says.
The game never tells the player that a line is a clue. When the truth comes
out, the news names one of them with `clue_text`, whose `{clue}` is
`noticed`. The validator wants clues on both accounts or neither, and at
least two for each, from different sources. Bots don't read them.

### Secret briefings (`[dilemma.classified]`)

On some dilemmas the player can't say *why* they decided what they did
(#632, `crates/sim/src/classified.rs`): the country sees the decision and
takes it at face value, because the reason would burn whoever gave it.
`content/dilemmas/secret_briefings.toml` is the example.

```toml
[dilemma.classified]             # on a dilemma, before its options
reason = "One of four people in Durmark wrote that letter. ..."  # why it can't be told
public = "Three ships of cheap grain, and queues for bread."
                                 # what the country sees; 110 characters each
hush = ["mould", "clerk"]        # lower case: words that would give it away
comes_out = { in_turns = 4, chance = 0.5 }  # whether and when it gets out
revealed = "The clerk reaches safety abroad and tells the whole story: ..."
burns_source = true              # default; false when nobody told us and the
                                 # secret is the government's own

[dilemma.options.unexplained]    # on every option that keeps the secret
text = "Nobody can think why you'd send bread away. ..."
effects = { workers = -4, press = -3 }  # applied at once, with the option's own
why = { workers = "...", press = "..." }  # no meter may be in both
[dilemma.options.comes_out]      # how it looks once the reason is known
text = "You took the blame for a year to keep one frightened person safe ..."
effects = { press = 5 }          # vindication, or worse

[[dilemma.options]]
label = "Tell the country everything"
tells = true                     # instead of both: nothing is left to come out
```

- An option that `tells` sets the flag `source_burned`, unless the block says
  `burns_source = false`; its costs are its own `effects`. While a reason is a secret the sim keeps the flag
  `secret_<dilemma id>` set, and clears it when the reason comes out. Read it
  in a `[[question]]` (conceding means "there is a reason and I can't give
  it"), in the `requires` of a delayed effect that only makes sense until
  then, and in a `history.toml` fragment ("the papers were opened thirty
  years later").
- A later option can tell the country instead: put `secret_<dilemma id>` in
  its `clear_flags`, and nothing is left to come out. Gate it on that flag.
- The news is `revealed`, then the option's `comes_out` text, "because of" the
  decision. Whether it comes is drawn from its own Rng (game seed and
  dilemma) as you decide.
- An option that keeps the secret writes `headline`, `headline_left` and
  `headline_right`: the decision as it looks from outside. The papers judge
  it by its `lean` as usual, and an opening's `{choice}` is the `headline`,
  since the label may say too much. The Courier puts the rest under "For your
  eyes only" until the reason is out.
- The validator looks for the `hush` words in the title, `public`, the
  headlines, the `unexplained` texts, street voices for the dilemma and
  questions that read its flag. Part of a word counts, so avoid short ones.
- Such a paper is never left to a minister, and can't be a campaign, speech or
  urgent card. The stamp and its two lines take room: keep `text` to about 220
  characters with four options.

### Handover file (`[dossier]`)

On the first turn the red box holds the outgoing Cabinet Secretary's notes
on the ministers you start with (#446): one line each, about either their
honesty or their hidden agenda.

```toml
[dossier]
accuracy = 0.75    # chance that a note is right
low_below = 60     # honesty under this is "low"...
high_from = 75     # ...and from this up "high"; between them, "middling"
intro = "I retire on Friday..."
signed = "Edric Sorley, Cabinet Secretary (outgoing)"

[dossier.honesty.low]        # and .middling, .high
right = ["Have someone outside the department add up the {department} figures."]
wrong = ["If {name} says it is bad, it is exactly that bad."]

[dossier.agenda.plotter]     # and .loyalist, .careerist
right = ["{name} has measured your office for curtains."]
wrong = ["When {name} warns you off something, it is for your sake."]
```

`Game::dossier()` picks each minister's topic, whether the note is right and
the line from an Rng of its own seeded by the game seed, so the same seed
gives the same file and the game's random stream never moves. Nothing in the
simulation reads the notes: bots and balance are unaffected. A note follows
its minister through a swap (`Game::dossier_note`), successors have none, and
the game-over card shows which notes were right.

The validator wants at least one right and one wrong note for every band and
agenda, notes of at most 120 characters, no placeholders but `{name}` and
`{department}`, and every wrong note to be a right note of another band (or
agenda): a sentence used only as a wrong note would give itself away to
anyone who has played twice. Leave the whole block out for no file.

### Inherited countries (`[inheritance]`)

A finished career can hand its country on to a new one (#572):
`Inheritance::of(&game)` takes what it left, `Game::inheriting` starts the
next career from it. The last leader is history, never an opponent.

```toml
[inheritance]
years = 4      # between the two careers
keep = 40      # percent of the way from a meter's normal start to where it was left
most = 6       # but no meter starts further than this from normal
intro = "{years} years on, you take over a country..."   # opens the chronicle
carry = [
  { flag = "oskel_dam", kind = "law", text = "The Oskel dam stands, with a drowned village behind it." },
  { flag = "bank_public", kind = "law", text = "...", unless = ["bank_failed"] },
]
```

- `carry` lists the decisions that outlast a career, by the flag they set.
  `kind` is `law` (still in force) or `unfinished`; `text` tells the next
  leader how things stand; `unless` names flags that mean it was undone.
  Every other flag is dropped, so no arc starts half-finished.
- The new career starts with `inherited_<flag>`, never the flag itself, so
  text about what *you* did can't fire and a normal game never sees it. Read
  it like any flag: `not_flags = ["inherited_oskel_dam"]` keeps a settled
  question off the desk, and a callback can bring it back up.
- What a career inherited and didn't undo goes on to the one after it. An
  option that undoes one sets a flag that the entry's `unless` names.
- Every inherited career also has the flag `inherited_country`, for text about
  the last leader in general.
- **Naming them** (#574): `{last_leader}` is "President Hale", or "the last
  President" when they had no name or share yours; `{Last_leader}` opens a
  sentence; `{last_party}` is their party ("the {last_party}"). They work in
  dilemmas, `press.toml`, `voices.toml` and this block, and only where an
  `inherited_` flag is required, which the validator checks. Avoid pronouns
  for them. Let some people miss them and some not.
- Lines in `press.toml` and `voices.toml` can have a `requires` like a
  dilemma's; one that holds puts them in the pool with the others.
- `[inheritance.handover]` (`served`, `voted_out`, `fell`; at most 240
  characters each) replaces the handover file's `intro`, by how the last
  career ended. `memoirs` (optional, at most 120 characters, with `{title}`
  and `{line}`) goes under it when the last leader wrote their memoirs.
- `content/dilemmas/inherited.toml` holds the dilemmas only an heir meets.
- Scenarios, shared seeds and the daily challenge never inherit. Saves and
  replays keep the inheritance; replays leave the old leader's name out.
- `polsim balance --chain` plays first careers, then reports how each bot does
  after bad, average and good ones and after the worst and best twentieth.
  `check.sh` holds the careful bot to its `balance.toml` targets in all five,
  and judges dead content and dominant options there for the dilemmas that
  need an inheritance (normal games leave those out).

The validator wants carried flags that something sets, each once, a text of
at most 120 characters, a `most` that keeps every meter clear of its fail
line, and no option setting an `inherited_` flag. A carried flag that nothing
reads is a dangling decision.

## `world.toml` — polls

Polls give a noisy reading of every faction and of the vote, each within
`± margin` of the truth. Commissioning one takes no turn; only one poll a
quarter. Noise is seeded by (game seed, turn, tier), so it is reproducible
and never changes which dilemmas come next. Balance bots don't poll.

```toml
[polls]
stale_after = 4       # turns until a poll has fully greyed out in the GUI

[[polls.tiers]]       # loosest first; each tier tighter AND dearer than the last
id = "street"
name = "Street poll"
description = "..."
margin = 6.0          # readings are off by at most this, either way
cost = {}             # meter changes when commissioned; never positive
cooldown = 4          # turns before this tier can be used again (default 1)

[[polls.breakdowns]]  # optional: a finer sample, offered for every tier
by = "region"         # region | wealth, each at most once
name = "Region"       # its tab on the phone
description = "..."
cost = { treasury = -1 }   # on top of the tier's; must cost something
```

Every poll reads each voter type and the vote. A breakdown adds a reading
for each region or wealth band, within the same margin, and never changes
what the same poll says about the types.

## `world.toml` — the newsroom (the press as a player)

`[newsroom]` makes the papers in `press.toml` act on their own (see
`crates/sim/src/newsroom.rs`). Each quarter (`every`, after
`min_decisions`), every `[[newsroom.story]]` whose `requires` hold and that
hasn't run yet is scored for each `[[newsroom.paper]]`; the best one may run,
rolled with a `Rng` seeded from the game seed and the turn, so the main
random stream is untouched. Chance (%) = `juice` + the paper's `appetite`,
+ `side_bonus` when the story's `side` matches the paper's slant, +
`hostile_bonus` when the paper's slant opposes your lean, − `relation_weight`
× the paper's goodwill towards you, capped at `max_chance`. A story that runs
applies `effects` (each with a `why`), sets `set_flags`, logs
"`{paper}` runs the story: `{headline}`" with "because of" the decision that
set its flag, and queues `dilemma` (usually `followup_only`) the same quarter.

```toml
[[newsroom.story]]
id = "ransom"
requires = { flags = ["ransom_paid"] }   # needs at least one flag
juice = 20
side = "right"          # left | right | any (default)
headline = "Four million to kidnappers, paid by you"
text = "What the paper has."
effects = { standing = -2 }
why = { standing = "..." }
set_flags = ["story_broke"]
dilemma = "press_story_breaks"
```

Press moves (`[[newsroom.move]]`) take no turn; one a quarter, from the
phone. `relation` changes the chosen paper's goodwill, `rivals` every other
paper's, clamped to ±`relation_limit`. `effects` always apply; `if_left` /
`if_right` add effects by the chosen paper's side (e.g. attacking a right
paper rallies the left). Every meter in the three lists needs a `why`. Goodwill
also warms or cools a paper's headlines: one tone step per point.

## `world.toml` — political capital (`[capital]`)

Goodwill you bank and then spend on hard calls (`crates/sim/src/capital.rs`).
Leave the section out, or set `max = 0`, to switch it off.

```toml
[capital]
max = 10              # the most you can hold (1..20)
start = 3             # what you take office with
election_win = 4      # earned by an election that keeps you in office
election_why = "You won. For a while, people return your calls."
approval_gain = 1     # earned each turn your approval, averaged over the
approval_min = 55.0   #   factions by weight, is at least this
approval_why = "A popular quarter."
promise_gain = 2      # earned for each campaign promise still unbroken
promise_turn = 6      #   this many turns into the next term
promise_why = "You have kept your word: {promise}."
cabinet_cost = 2      # price of halving the confidence a decision costs
cabinet_text = "..."  #   added to the outcome when you do
faction_cost = 3      # price of halving its worst hit to a faction
faction_text = "It softens the blow with {faction}."
```

The player spends on one decision at a time (`Game::choose_spending`), on one
thing or the other. Halves round against the player (-7 becomes -4), and
delayed effects and callbacks still land in full. An option earns capital
with `capital = { gain = 1, why = "..." }`: use it for a principled choice
that costs something now, not as a sweetener on the easy one. Every change
and its reason shows when you hover over the pips in the top bar. Your deputy
and the breaking-news countdown never spend. The balance bots spend only
where it saves a lot, and `mean_spends` in the report counts how often.

The validator wants each `why` and text filled in, prices from 1 to `max`,
`promise_turn` inside a term, option gains of 1 to 3, and no option gains
while the section is off.

## `world.toml`: policies (`[[policies]]`)

The yearly budget room (#77, `crates/sim/src/policies.rs`): standing choices
that feed the drift. `policies_enabled`, a top-level key that has to come
before `[game]`, switches it on; while it is `false` the policies are checked
but do nothing.

```toml
[[policies]]
id = "tax"                # unique across meters, ministers and dilemmas
name = "Taxes"
description = "What the state takes."
start = 3                 # the level you take office with, counted from 1
[[policies.levels]]       # 3 to 5, lowest first
name = "Lower"
drift = { treasury = -1, business = 2 }  # optional; 1 to 5 points either way
drift_every = 4           # ...applied every N turns (default 1)
why = { treasury = "Less tax comes in.", business = "Lower bills." }
```

Policy drift lands after the meters' own `per_turn`, and is logged as "Your
budget at work". The shipped levels all land every 4 turns, about once a year.
Keep money dear: raising a point of treasury costs two points or more
elsewhere, and spending one buys about two back at most. With an even trade
the careful bot raises money every year and wins about 90% of games.
`Game::set_policy` moves
a policy between decisions, takes no turn, and works once per policy per
calendar year (January to December on the game's calendar).
`Game::policy_drift` gives the drift over the next turns, also for levels
you are only considering, and `Game::budget_due` says when the year's budget
is still to be set. The game shows it then, before the year's first paper
(`crates/game/src/widgets/budget.rs`, #203); screenshot runs leave the budget
as it stands unless they pass `--budget`. A level with drift must both help and hurt
something, and every drift needs a `why`. The balance bots set a budget only
while the switch is on. Tests switch it on with `Content::with_policies`.

## `question_time.toml`: the opposition's questions

Question time (#208, `crates/sim/src/questions.rs`): every few turns, before
the evening's paper, the biggest opposition party's leader asks `questions`
questions in the chamber, and the player deflects, attacks or concedes each.
It never falls on an evening with two papers, breaking news, a crisis, an
election card or a new year's budget; it waits for the next quiet one.

```toml
enabled = true
first_turn = 3
every = 3          # turns between two question times, at least
questions = 3
again_after = 12   # turns before the same question may come back
# title, intro ({rival} = the party asking), misled ({minister})

[concede]          # and [deflect], [attack]
name = "Concede"
hint = "What it risks."
[concede.fair]     # how it lands when the question was fair; [concede.unfair]
text = "The chamber goes quiet."
effects = { press = 2 }          # stats or factions, 1 to 5 either way
why = { press = "Candour is news." }
minister = -6      # confidence of the minister whose brief it is
cabinet = 0        # ...and of every other minister
cabinet_why = "{minister} heard it from the gallery."
# [deflect.again]: instead, from the second time in one evening

[warns]            # temperament -> the minister's note when it is fair
[scoffs]           # ...and when it isn't
[sketch]           # the papers' line: misfired, gave_away, dodged, candid, steady

[[question]]
id = "childhood_bedroom"
topic = "Rents"
minister = "justice"             # whose brief it is
requires = { flags = ["..."] }   # when it may be asked (optional)
weight = 4                       # default 1; more for what the player did
text = "My daughter is thirty..."
fair = { max = { young = 49 } }  # when it is a fair question; absent = always
truth = "They were right. ..."
untruth = "They were wrong. ..." # only with `fair`
deflect = "..."                  # what you say, in each tone
attack = "..."
concede = "..."
concede_flag = "conceded_rents"  # optional; something must read it
```

`fair` is judged on the true figures. The minister's note judges it on the
figures they report, so a minister who shades their brief is wrong here too,
and the player is told so afterwards. Texts are at most 210 characters.
Draws have a random stream of their own. `Game::question` gives the question
waiting, `Game::answer` answers it (no turn), `Game::sketch` the papers' line
at the end. The careful balance bot sees the truth and concedes fair
questions; keep its win rate about where it is with
`Content::with_question_time(false)`. Screenshot runs stay away unless they
pass `--questions [TONE,..]`.

## `inquiry.toml`: under oath

Once in a career an inquiry asks the player about one decision of theirs
(#726, `crates/sim/src/inquiry.rs`): what they were told, when they knew, and
why they said or did otherwise. To each they give the truth, a half-truth or
"I don't recall". It sits in the second term, on an evening with one ordinary
paper and no question time, takes no turn, and reports `report_in` turns
later. Its screen is `crates/game/src/widgets/hearing.rs` (#727). It has been
on since its decisions were written (#728). To look at it, run the game with `--inquiry [ask][,truth|half|dont..]`: autoplay stops when it sits, or
with three answers and `--report` goes on to its page in the Courier.

```toml
enabled = true
from_turn = 3      # of the second term, counted from 1
report_in = 2
chance = 0.3       # that it can disprove a half-truth nothing else gives away
# title, intro

[truth]            # and [half_truth], [dont_recall]
name = "The truth"
hint = "What it risks."
chair = "What the chair makes of it."
effects = { press = -2 }         # dont_recall: twice as much the second time...
why = { press = "..." }

[proved]           # a half-truth proved wrong, by what did it
note = "... {witness} signed ..."  # also: out, witness ({witness}), record
effects = { press = -4 }
why = { press = "..." }

[counsel]          # what this minister says they think it has
minister = "justice"
note = "There's a signed note ..." # also: out, witness, record, nothing

[findings.candid]  # and .evasive, .misled: text, effects, why

[[decision]]       # only these can be asked about
dilemma = "port_strike"
kind = "disputed"  # backed the account that proved wrong; or "secret" (its
                   # reason was kept); or "signed" (had an account in writing)
weight = 5         # the weightiest that qualifies; of equals, the later
choices = ["..."]  # optional: only after one of these options, by label
minister = "labour"  # optional: only if it was this seat's account
[decision.told]    # and [decision.knew], [decision.why]
text = "What were you told?"
truth = "..."
half_truth = "..."
dont_recall = "..."
```

- What the inquiry holds is settled as it opens and never rolled again. A
  signed note disproves a half-truth on `told` and `knew`, a secret that has
  come out on `knew` and `why`, and a minister who gave an account and has
  left the cabinet on `told` and `why`. On the rest `chance` decides
  (`record`), from an Rng of its own.
- Never show what it holds before a half-truth is proved wrong. The
  minister's line may be wrong: the further they shade their briefings, the
  likelier they say what suits them.
- Telling the truth about a secret still being kept reveals it and, unless
  `burns_source = false`, sets `source_burned`.
- Findings: `misled` if any half-truth was proved wrong, else `candid` with at
  least two truths, else `evasive`. Each sets a flag: `oath_misled`,
  `oath_candid`, `oath_evasive`, read by the history books, the player's
  memoirs and the next leader's country (`carry`). Unanswered questions count as not recalled,
  and an inquiry nobody answers never reports.
- Effects move only voters and `press`, 1 to 8 either way, and never push a
  meter over its fail line.
- Every text is at most 210 characters. Any may say `{decision}` and
  `{choice}`; those of a `disputed` or `signed` decision also `{minister}`,
  whose account it was. Questions and answers other than `truth` can't contain
  the dilemma's `hush` words.
- `Game::hearing` gives the question waiting, `Game::testify` answers it,
  `Game::evidence_shown` is what proved an answer wrong, and
  `GameState::inquiry` is the record. `Content::with_inquiry(true)` switches
  it on for tests and screenshots.

## `world.toml`: great projects (`[[projects]]`)

One national project the player puts their name to in the first year, or none
(#577, `crates/sim/src/projects.rs`). It needs feeding every year and only a
second term finishes it. The six in the game (#578) are switched by the
top-level `projects_enabled` (on since #578); while it is `false`, games play as if this
didn't exist (`Content::with_projects` flips it in tests).

```toml
[[projects]]
id = "canal"               # unique across meters, ministers, policies, dilemmas
name = "The Long Canal"
description = "Water from one coast to the other."
cost = { treasury = -5 }   # each year of work; only takes
why = { treasury = "Diggers want paying." }
advice = [                 # ministers' views before you choose
  { advisor = "labour", stance = "for", text = "..." },
  { advisor = "agriculture", stance = "against", text = "..." },
]
protect_cost = 3           # political capital; 0 (the default) = it can't be protected
paused = { text = "...", effects = { workers = -2 }, why = { workers = "..." } }
starved = { text = "...", effects = { workers = -4 }, why = { workers = "..." } }
cancelled = { text = "...", effects = { workers = -6 }, why = { workers = "..." } }

[[projects.stage]]         # one a year, in order
name = "Survey"
text = "The route is pegged out."     # tells it in the chronicle
effects = { workers = 1 }  # optional, except on the last stage
why = { workers = "There is work." }

[projects.unfinished]      # in the history books, if you left before it was done
biographer = "{finisher} cut the ribbon on what the {leader} began."
opposition = "..."
textbook = "..."
```

- **When it is settled.** The turn a new calendar year begins settles the one
  that ended. A funded year pays `cost` and builds the next stage. A paused
  year pays nothing, builds nothing and lands `paused`. A funded year whose
  money was raided, or whose bill would push a meter over its fail line, is
  not billed: it builds nothing and lands `starved`. So the bill itself never
  ends a game.
- **How long.** One stage a year, so there must be more stages than a term has
  years, and one fewer than the whole game has at most: with two three-year
  terms, four or five. A scenario too short to finish it never offers it.
- **Being asked.** From the third turn, still in the first year,
  `Game::project_due` is true until the player starts one or declines them all.
- **For and against.** At least one minister speaks for it and one against, and
  added up over all its stages, bills included (`ProjectDef::in_all`), it must
  win some voters and lose others.
- **What the player can do** (`Game::move_project`, between decisions, no
  turn): start one in the first calendar year, once a game; pause or resume,
  one change a year; cancel, for good, which lands `cancelled` at once; and
  protect the year's work for `protect_cost` political capital. A protected
  year is built even if its money was raided or there is none; the bill is
  still paid when it can be.
- **Raiding it.** An option with `raids_project = true` takes the year's money.
  It is offered only while there is some to take, its `effects` must gain
  something, and what it costs is the starved year. A minister or deputy who
  decides for the player may take it too.
- **Reading it.** `project_stage` works like a meter in any `min` and `max`: the
  stages built, 0 without a project or once it is cancelled. The sim sets the
  flags `project_<id>` while it is under way, `project_<id>_finished` and
  `project_<id>_cancelled`. Use them for history fragments about those endings.
- **History books.** If you leave office with it under way and a stage or more
  built, each account gains its `unfinished` paragraph before the verdict.
  `{finisher}` is the party that takes over: the strongest opposition party
  if you lost or fell, your own if you served to the end.

`Game::project` gives the one under way and how it stands,
`Game::can_move_project` says why something can't be done. The balance bots
run a project when there are any, and `polsim balance` reports how often each
was chosen, finished, cancelled or left unfinished.

## Painful subjects (`[[subjects]]`, `subjects`)

Some players have lived what the papers are about. In Options, Access,
"Subjects to skip" lets them choose what their next new game leaves out, from
a short list in `world.toml` (at most 6: they share a page):

```toml
[[subjects]]
id = "child_death"
name = "The death of a child"    # up to 36 characters
about = "What it covers, for the player choosing."   # up to 160
```

Put `subjects = ["child_death"]` on every dilemma whose text, options,
outcomes, delayed news or callbacks deal with one. Tag what is there, not only
what the dilemma is about: a player who skips a subject should not meet it in
the small print. A passing word doesn't need it.

What a game does with a skipped subject:

- A tagged dilemma is never drawn. As a `followup`, a newspaper story's
  fallout or a scenario's `opens_with` it is dropped, and an ordinary paper
  comes instead. So don't let a flag that only a tagged dilemma sets be the
  only way to something every game needs.
- A crisis passes over a tagged paper and settles after the stages that are
  left. `subjects` on the `[[crisis]]` itself keeps the whole crisis away.
- The end of the game doesn't count it as missed or name it.

With nothing skipped, tags change nothing. `polsim balance --skip all` (or
`--skip child_death,epidemics`) plays without them. The choice is kept in the
save and the replay, and never sent anywhere (`docs/PRIVACY.md`).

## Breaking news (`urgent`)

A dilemma with `urgent = { seconds, default_option, text }` arrives as a
newspaper flying onto the desk, with a countdown. If the player hasn't
decided when it runs out, the game takes option `default_option` (counted
from 1) and puts `text` before that option's outcome. The sim has no clock:
the GUI runs the timer and calls `Game::time_out()`, which records an
ordinary choice, so replays and saves are unaffected. `polsim` and the
balance bots always choose. The validator wants `seconds` in 5..=120, a
`default_option` that exists and has no `requires`, non-empty `text`, and
`deferrable = false`. Players can turn countdowns off in Options.

## Campaign promises (`campaign`, `promise`, `breaks`)

A dilemma with `campaign = true` is a campaign card: it is drawn only in
the last quarter of a term (the one before each election), and ahead of
everything else, so a followup due that quarter waits one more. It must set
`deferrable = false`; make it `once = false` to come back every term.

An option on a campaign card can make a promise. The sim sets its `flag`.
Any option anywhere with `breaks = ["<flag>"]`, picked while the promise
stands, pays `effects` once (each with a `why`, never positive), logs
`text` "because of" the campaign choice, and clears the flag. Standing
promises are listed with the re-election chance (`Game::promises`), and
bots count a break's cost when weighing an option.

```toml
[[dilemma]]
id = "manifesto_pledge"
campaign = true
once = false
cooldown = 4
deferrable = false

[[dilemma.options]]
label = "Pledge: no new taxes"
effects = { business = 4 }
[dilemma.options.promise]
flag = "promise_no_tax"           # unique snake_case; counts as set
name = "No new taxes"             # listed by the vote projection
text = "You promised no new taxes."  # shown when it is broken
effects = { business = -6, press = -4 }
why = { business = "...", press = "..." }

# elsewhere, on the option that breaks it (counts as reading the flag):
breaks = ["promise_no_tax"]
```

The validator wants promises only on campaign cards, a name and text, a
cost with a `why` per meter, and every `breaks` entry to name a promise.

## Election-night speeches (`speech`)

A dilemma with `speech = true` is a speech card: it is drawn only in the
first quarter of a term after an election you survived (after any coalition
talks), and ahead of everything else, so a followup due that quarter waits
one more. It must set `deferrable = false` and be neither `followup_only`
nor a campaign card. Gate several speech cards on the result flags the
election sets (`coalition`, `partner_<id>`, `minority_government`,
`coalition_courted`) so exactly one fits; make them `once = false` to come
back every term. `content/dilemmas/speech.toml` has the shipped ones.

## Summits abroad (`away`, `temperament`, `[deputy]`)

An option with `away = true` sends you abroad for a turn (the Strait Summit
in `content/dilemmas/summit.toml`). Right after it, your **deputy** decides
the next dilemma for you: the minister in the cabinet most confident in you
(the first listed on a tie), except the away dilemma's own `advisor`, who
travels with you. They pick by their `temperament`, deterministically, from
the options available:

| temperament | picks |
|---|---|
| `cautious` | the option whose losses add up smallest (then the mildest lean) |
| `bold` | the option that leans hardest either way (then the biggest swings) |
| `loyal` (default) | the option closest to your average lean so far |
| `ambitious` | the option that does most for the meters on their `cares` and `briefs` |

A successor can set their own `temperament`; otherwise they keep the seat's.
The report gets a "Your deputy" page with their memo. Campaign and speech
cards are never left to a deputy, and can't send you away. Replays record
only your own choice; the deputy's follows from it.

```toml
[[advisors]]
id = "finance"
temperament = "cautious"   # cautious | bold | loyal | ambitious

[deputy]
title = "While you were away"   # the memo's heading
[deputy.memos]                  # one per temperament in the cabinet
cautious = "{title} could not wait, so I took the careful road: {choice}."
```

The validator requires a `[deputy]` title and a memo for every temperament
any minister or successor has once an option sets `away`, and rejects memos
for unknown temperaments and `away` on campaign or speech cards.

## Two papers, one evening (`[evenings]`)

On some turns more than one paper reaches the desk and there is time for only
one (`crates/sim/src/evenings.rs`, #567). You take one; each of the others is
decided there and then by the minister who brought it (the dilemma's own
`advisor`; your deputy if that seat has emptied), by their `temperament` as
above. The desk shows the papers side by side first, each with its title, the
first sentence of its `text` and a hint at how its minister decides, so make
that first sentence say what the paper is about (20 to 180 characters; a test
checks). Opening one is final in the desktop game.

```toml
[evenings]
enabled = true
chance = 0.5           # that a paper a minister could decide brings another
third_chance = 0.15    # that such an evening brings a third
department_pays = 0.75 # share of a minister's treasury cost their budget meets
forgiven = 0.5         # share of the cabinet's anger at it that you are spared
intro = "There is time for only one tonight."  # over the papers to choose from
paid = "Their own department met most of the cost."  # ends a note when it did
title = "While you read the other paper"   # heading of the ministers' notes
[evenings.hints]       # how such a minister decides; one per temperament
cautious = "Settles things quietly."
[evenings.memos]       # one per temperament in the cabinet
cautious = "I settled {title} the quiet way: {choice}."
```

Papers on one evening always come from different ministers. These always come
alone: followups (and dilemmas you put off), campaign and speech cards,
breaking news, dilemmas with an `away` option, those with no `advisor` or an
empty seat, and the first dilemma of a game.

A second decision a turn would make the game much harder to win (the careful
bot fell from 65% to 39%), so their department pays most of what a minister's
decision costs the treasury (`department_pays`) and colleagues who mind it
hold only part of it against you (`forgiven`). Change either, or `chance`,
only with `polsim balance` beside you.

The rest lands in full in the same quarter, after yours: effects,
callbacks, flags, followups, delayed consequences and the cabinet's reaction.
`Origin::by` names who took each one, and the log and later consequences say
so. The report's `delegated` holds their notes. Sleeping on the open paper
still leaves the others to their ministers.

`Game::papers` lists what is on the desk, `Game::decides` who would take each,
and `Game::open_paper` opens another; that is free until you decide, but not
after a cabinet vote. Replays need no action for it: the dilemma named by the
decision says which paper you took. The careful bots take the paper where the
minister's pick looks worst to them, and `mean_delegated` in the balance
report counts the rest. Tests switch it on with `Content::with_evenings`.

The validator wants `chance` above 0 and up to 1, `third_chance`,
`department_pays` and `forgiven` from 0 to 1, an `intro`, a `title`, `paid`
when departments pay anything, and a hint and a memo for every temperament any
minister or successor has.

## Long crises (`[[crisis]]`)

A situation that stays on the desk for a year or more
(`crates/sim/src/crisis.rs`, #569). It is an ordered set of four to six
stages, each with its own paper, and a hidden `severity` from 0 to 100. Put
the `[[crisis]]` in the `dilemmas/*.toml` file that holds its papers, or in
`world.toml`. With none, games play as if this didn't exist.

Its papers come on **extra turns**. You decide the turn's ordinary paper, then
the crisis paper, and only then does the clock move, so elections, drift and
delayed effects keep their dates. A crisis turn has the turn number and month
of the paper before it.

```toml
[[crisis]]
id = "bank_run"
title = "The Bank That Can't Pay"
advisor = "finance"        # the minister in charge
requires = { min_turn = 4 }  # when it may start
chance = 0.1               # each turn, once it may; at most once a game
severity = 45              # where it starts, 1 to 99
drift = 3                  # added every turn (default 0)
every = 1                  # turns from one paper to the next (default 1)
counts = "treasury"        # whose losses count as spent on it (the default)
settles_below = 50         # after the last stage: won below this, else lost
intro = "Queues form outside the bank."   # opens it in the chronicle
push = [                   # added every turn that `requires` holds
  { requires = { max = { treasury = 30 } }, severity = 4, why = "Nobody believes we can pay." },
]
won = { text = "...", effects = { economy = 4 }, set_flags = ["bank_saved"] }
lost = { text = "...", effects = { economy = -8 }, set_flags = ["bank_failed"] }
backed_out = { text = "...", set_flags = ["bank_dropped"] }

[[crisis.stage]]           # four to six, in order
name = "Rumours"
dilemma = "bank_rumours"   # followup_only = true, deferrable = false, no requires
```

An option on one of its papers says what it does to the crisis:

```toml
crisis = { severity = -15 }      # better; positive is worse
crisis = { back_out = true }     # ends it here
```

- **How it ends.** Severity 0 wins it and 100 loses it, but not before its
  fourth paper is decided. After the last stage `settles_below` decides. An
  option with `back_out` ends it at any stage. Its price is the option's own
  `effects`, so the player sees it before choosing; `backed_out` can't have any.
- **What you have spent.** `crisis_severity` and `crisis_spent` work like
  meters in `min` and `max`, only on a crisis's own papers and in its `push`.
  Use them in `callbacks` so a paper or its consequences bring up what you have
  already sunk into it: `requires = { min = { crisis_spent = 15 } }`. Both read
  0 once it is over, which a `delayed` effect may outlive.
  An ordinary paper that shouldn't come up beside a crisis can say
  `requires = { max = { crisis_severity = 0 } }`: only when none is running.
- **When it waits.** One crisis runs at a time, never from the first turn, and
  only with room for every stage before the game ends. While an `away` option
  has you abroad it waits, and your deputy never decides its papers.
  They can't be slept on.

While it runs, a folder on the desk shows its `title`, the current stage's
`name` and which way it is heading, in the words of the minister in `advisor`
(#570). Open, it lists each decision and its cost, and the minister gives the
`why` of any `push` at work, so write a `why` they could say aloud. The
severity itself is never shown. Keep `title` short (about 30 characters) so it
fits the folder and the calendar. `leader --crisis` plays with a made-up
crisis (`crates/game/fixtures/crisis.toml`) for screenshots.

The first real one is the run on Ostrand Bank (`dilemmas/ostrand_bank.toml`).
`polsim balance` reports in how many games each crisis came up and how it
ended, and a test fails if one of its endings is never reached.

`Game::crisis` gives the running one and how it stands, `Game::crisis_turn`
says whether its paper is on the desk, and `state.crises` keeps every decision,
its cost and the outcome.

The validator checks all of this, and that some option backs out at a price.

## `world.toml` — sleep on it

Any dilemma can be put off ("Sleep on it") unless it sets
`deferrable = false`. Deferring pays `cost` at once, the quarter passes with
no decision, and the dilemma comes back `in_turns` later (even if its
`requires` no longer hold) with every **loss** on its options multiplied by
`escalate`; gains stay as they were. A dilemma can be put off only once, and
not when it would return after the last quarter or when paying the cost would
cross a fail line. Balance bots: greedy and populist defer when the cost now
plus the escalated best option (lightly discounted) beats deciding; random
never defers. A dilemma deferred nearly every time it lands counts as a
dominant option.

```toml
[defer]
in_turns = 2          # quarters until it returns (0 = no deferring at all)
escalate = 1.5        # losses on return are multiplied by this (>= 1)
cost = { stability = -2, press = -3 }   # never positive; at least one
why = { stability = "...", press = "..." }  # one per cost entry
text = "You send \"{title}\" back for more work."  # outcome; {title} = dilemma
returning_text = "Back on your desk ..."   # briefing line on return
```

## `portraits/<advisor id>.png`

Each minister's face, found by naming convention (no TOML field). A
successor in line for a seat is `portraits/<advisor id>_<k>.png`, where
`k` is 2 for the first `[[advisors.successors]]` entry, 3 for the second,
and so on. The GUI
shows it beside their speech bubbles and in the cabinet report.

- 32×32 pixel art, transparent background, any 8-bit PNG colour type.
  Drawn at whole-number scales with nearest-neighbour filtering, so pixels
  stay sharp.
- The build embeds every portrait into the binary; a file here overrides
  the embedded copy at run time, so replacing art needs no rebuild.
- An advisor with no portrait at all gets a coloured tile with their
  initials.
- Art rules (palette, scaling, naming): `docs/ART.md`.
- `cargo test -p game` checks that every advisor and every successor has
  a 32×32 portrait embedded in the binary, and that no PNG is orphaned, so
  nobody who can sit in the cabinet ever falls back to the initials tile.
- The current set are placeholders from `scripts/gen-placeholder-portraits.py`.
  Record the source and licence of any replacement art in
  `portraits/CREDITS.md`.

## `events/*.png`

The picture beside each dilemma's headline (#72). 48×32 pixel art, drawn
at whole-number scales like portraits (`docs/ART.md`). Which one a dilemma
gets:

1. its own `image = "events/<name>.png"`, if set;
2. else `events/<tag>.png` for the first of its `tags` that has one;
3. else `events/default.png` (the Assembly at dusk).

- Embedded into the binary; a file here overrides the embedded copy.
- Art only: `image` is not part of the content version, so new pictures
  never stop old saves or replays loading.
- `polsim validate` errors if an `image` is not a PNG under `events/` or the
  file is missing; `cargo test -p game` checks every picture is 48×32,
  embedded, and named after a tag or an `image` (no orphans).
- The current set are placeholders from `scripts/gen-placeholder-events.py`.

## `dilemmas/*.toml`

Any number of files, any sub-folders. One file per story arc. A top-level
`unlock = "<scenario id>"` keeps the whole file for players who beat that
scenario (see "Rewards for beating a scenario"). Long text and
per-meter reasons read best as TOML sub-tables:

```toml
[[dilemma]]
id = "port_strike"
title = "The Docks Fall Silent"
advisor = "labour"              # who briefs you (optional)
tags = ["economy", "arc:selm"]
subjects = ["police_violence"]  # painful subjects it deals with; see below
image = "events/port_strike.png"  # optional picture; see `events/` below
weight = 10                     # relative draw chance (default 10)
once = true                     # default true; false = repeatable
cooldown = 4                    # min turns between repeats (repeatable only)
followup_only = false           # true = only reachable via `followup`
text = """2-4 sentences. A real dilemma: people on both sides have a point."""
requires = { min_turn = 3, flags = ["x"], not_flags = ["y"], min = { stability = 20 } }
                                # also any_flags = ["a", "b"]: at least one set
                                # and in_post / out_of_post = ["finance"]: see
                                # "Naming a minister" below
unlock = "the_border"           # optional: only once that scenario is beaten
deferrable = true               # default; false = a crisis that can't wait
urgent = { seconds = 30, default_option = 2, text = "Events overtook you." }
                                # optional breaking news; see below

[dilemma.deferred]              # optional: how it reads if you slept on it
text = "What got worse while you waited (briefing paragraph)."
escalate = 2.0                  # overrides [defer] escalate for this one

[[dilemma.callbacks]]           # briefing text that only appears if...
requires = { flags = ["caved_selm"] }
text = "The nurses' leader reminds everyone you paid the dockers."

[[dilemma.options]]             # 2-5 options
label = "Meet their demands"
lean = -2                       # hidden: -3 left .. +3 right
headline_left = "..."           # optional: the left paper's headline
headline_right = "..."          # optional: the right paper's (press.toml)
secret = false                  # true: nobody outside the room knows (see press.toml)
headline = "..."                # secret options, and those that keep a secret
                                # briefing's reason: the Courier's headline
outcome = "Narrative shown after choosing."
effects = { treasury = -8, workers = 10 }
set_flags = ["caved_selm"]      # remember this decision
clear_flags = []
confidence = { finance = -10 }  # direct hit to a minister (e.g. blaming them)
capital = { gain = 1, why = "..." }  # optional: political capital it earns (1-3)
followup = "port_strike_return" # queue another dilemma...
followup_in = 4                 # ...this many turns later (default 1)
followup_in_months = 0          # or: on the first turn this many months later (0 = off)
requires = { ... }              # option hidden unless met
[dilemma.options.why]           # REQUIRED: a reason for every effect
treasury = "The state guarantees wages while cranes sit idle."
workers = "Every union watched the dockers win."
[[dilemma.options.advice]]      # REQUIRED: >= 1 minister against each option
advisor = "finance"
stance = "against"              # "for" | "against"
text = "Pay this and every union will be at my door by spring."
[[dilemma.options.delayed]]     # unintended consequences
in_turns = 5                    # or in_months = 6: lands on the first turn at least
                                # six months on, and is shown coming (Chronicle and a
                                # pin on the calendar). Exactly one of the two.
chance = 0.7                    # may not happen at all (default 1.0)
requires = { max = { economy = 40 } }  # checked when due, not when chosen
text = "Shown with 'because of: <this decision>'"
effects = { economy = -4 }
set_flags = []
leaves = "finance"              # optional: that minister leaves the cabinet; see
                                # "Naming a minister" below
[[dilemma.options.callbacks]]   # extra consequences only if the past matches
requires = { flags = ["dorn_coverup"] }
text = "Because you buried the Dorn report, Velorum leaks it."
effects = { press = -12 }
```

**Naming a minister.** The cabinet changes hands: ministers resign, are
sacked, swap seats, or make way for a coalition partner's. So a text never
simply says "Ines Moravec".

- About the *job*: `{minister:finance}` is the holder's full name and
  `{surname:finance}` their surname, filled in when the text is shown (a
  `delayed` text when the decision is made, so it means the person you dealt
  with). An empty seat reads "the acting Minister of Finance". The holder may
  be anyone, so write around "he" and "she". They work in `text` (the
  dilemma's, and its `deferred`, `urgent`, `callbacks` and `delayed` ones),
  `outcome` and `why`. Titles and labels are also listed outside a game: say
  "your Chief of Staff" there.
- About the *person*: use the name, and say when it is true with
  `requires.in_post = ["finance"]` (the minister `world.toml` puts in the seat
  still holds it) or `out_of_post = ["finance"]` (they have left the cabinet),
  on the dilemma or on the callback. A paper about someone who has left the
  post is dropped, even if you slept on it, and nobody can sack or move a
  minister while a paper about them is on the desk.

- When the person *goes* for reasons of their own, put `leaves = "finance"` on
  a `delayed` effect. As it lands, the minister `world.toml` puts in that seat
  leaves the cabinet, from whichever seat they hold by then, and the next in
  line takes over. It is no resignation: no cost beyond the effect's own, no
  `resigned_` flag, nothing towards the cabinet's collapse, and none of their
  `resign_text`, so the delayed text has to be the news. If they have already
  gone, nothing in it happens. `in_turns = 1` puts it in the same report as
  the decision. `content/dilemmas/between_us.toml` is the example.

The validator rejects a minister's surname with neither, any successor's full
name, and a placeholder where it isn't filled in.

### Mechanics notes

- Effects are clamped to `[min, max]`; the UI shows the *actual* change, each
  with its `why`.
- Ministers' reactions: backing an option they argued **for** → `heeded`;
  **against** → `overruled`; they backed another option → `sidelined`.
  Resigned ministers stop advising and set flag `resigned_<id>`.
- Delayed effects and their origin are shown together ("↩ because of …"),
  so consequences are surprising *before* and legible *after*.
- Callbacks are evaluated against the state *before* the current choice.
- Followups take priority over random draws when due.

## `scenarios/*.toml`

One starting scenario per file: a different Calder to begin in, picked on
the title screen (`--scenario <id>` for `polsim balance`/`play` and the GUI).
Everything but `id`, `name` and `description` is optional and overrides
`world.toml` for games started in it. Values are absolute, not deltas.

```toml
id = "after_the_crash"
name = "After the crash"
description = "One line for the picker."
order = 2                      # picker position, lowest first
difficulty = "hard"            # easy | normal (default) | hard
intro = "Opens the chronicle." # optional, < 700 chars
flags = ["disloyal_finance"]   # set at game start; a dilemma must read each
[start]                        # meter id -> starting value
treasury = 25
[per_turn]                     # meter id -> drift
[fail_below]                   # meter id -> fail line
[confidence]                   # minister id -> starting confidence
```

A scenario can also set its own clock and a goal:

```toml
quarters = 8                   # end after this many quarters, not terms
[goal]                         # all must hold at the end
summary = "Get the economy back to 45 and still have 20 in the treasury."
economy = { at_least = 45 }    # meter id -> at_least and/or at_most
treasury = { at_least = 20 }
flags_all = []                 # flags that must be set
max_resignations = 1           # at most this many ministers resigned
seats = 60                     # at least this many seats for your own party
                               # at the last election
[goal.gold]                    # optional: on top of the goal, for gold
summary = "Rebuild the treasury to 30 as well."
treasury = { at_least = 30 }
```

- The clock is optional; without `quarters` the goal is judged after the
  last term. `quarters` without a goal is an error.
- Goals read the true values, not the briefed ones, once, when the clock
  runs out. The result (failed, met or gold) is the game's ending
  (`Ending::Scenario`), so saves and replays carry it.
- Losing office first (a collapse, a cabinet walk-out, a lost election)
  fails the goal. Elections keep their usual dates: a scenario shorter
  than a term has none, and one that ends on election day has to win it
  (as in the last term, a hung parliament that day goes to the willing
  partners).
  A lost goal scenario doesn't offer to lead the opposition.
- `term = 4` makes a term four quarters long, so the election comes early
  (and more terms fit in the same game).
  With `quarters = 4` the clock runs out on election day. `seats` needs an
  election before then.
- `opens_with = "general_strike"` puts that dilemma on the desk in the first
  quarter. It must be `followup_only`, so no other game draws it, and its
  options can queue the rest of the scenario's story with `followup`. The
  shipped ones are in `dilemmas/scenario_openings.toml`.
- `polsim --scenario <id> balance` prints how often each bot meets the
  goal and reaches gold. Aim for 25% to 60% for the greedy bot, which
  doesn't know the goal. It isn't a `balance.toml` target.

Scenarios with goals can form a ladder, each opened by beating another:

```toml
unlocked_by = "after_the_crash" # locked until this scenario's goal is met
unlock = "gold"                 # optional: needs gold there (default "met")
```

- Without `unlocked_by` a scenario is always open. The scenario it names
  must have a goal (and a `[goal.gold]` for `unlock = "gold"`), and the
  chain can't loop.
- The player's best results live in the game's `profile.json`, never in the
  sim. `--unlock-all` opens everything in the GUI, and `--scenario <id>`
  starts a locked one.
- Neither field counts towards the content version, so re-ordering the
  ladder doesn't turn away saved games.

### Rewards for beating a scenario (`unlock`)

A successor, a dilemma or a whole dilemma file can wait for a win:

```toml
unlock = "the_border"           # that scenario's goal met
unlock = "after_the_crash:gold" # gold there
```

- Until the player has that win, the successor is never in line and the
  dilemma is never drawn. After it, they are in every later game.
- The scenario must exist and have a goal (and a `[goal.gold]` for `:gold`).
  A `followup` may lead to a locked dilemma only from one waiting for the
  same win. A scenario's `opens_with`, the opposition's dilemma, a newsroom
  story and a coalition partner's minister can't be locked.
- The sim is handed the player's wins when a game starts
  (`Game::with_unlocks`), and saves and replays keep them. A game from
  "Play a seed" or the daily challenge starts with none, so it is the same
  for everyone.
- `polsim` plays with everything unlocked; `polsim balance --locked` plays a
  new player's game. `check.sh` holds both to `balance.toml`.
- "Choose your start" lists the rewards by itself. List a seat's locked
  successors last, so they don't change who a resignation brings in.

The scenario with the lowest `order` should have no overrides: it is the
default game, and `balance.toml` targets apply to it. A game, save or replay
in a scenario carries its id and its own content version.

`difficulty` labels the scenario on the "Choose your start" screen that
follows "Take the oath"; say how hard it is in the `description` too. A
scenario marked easy or hard must override something.

## `history.toml`

How the history books remember a finished game: three rival accounts on the
game-over screen (and at the end of `polsim play`), built by
`sim::legacy::legacy`. Each fragment is written three times, by a
sympathetic biographer, a hostile opposition paper and a neutral school
textbook. An account is one **opening** (the heaviest that fits the
ending), up to four **decisions** (heaviest first, ties by id) and one
**verdict**. Requirements are checked against the *true* final state.

```toml
[biographer]                  # also [opposition] and [textbook]
title = "The Weight They Carried"
byline = "An admiring biography of the {leader}"

[[fragment]]
id = "dec_imf"
part = "decision"             # opening | decision (default) | verdict
weight = 8                    # higher = more consequential, told first
endings = ["lost_election"]   # optional: retired | lost_election | scenario |
                              # collapse | cabinet_collapse, or an exact
                              # cause like collapse:treasury, lost_election:term1,
                              # scenario:gold (or :met, :failed)
requires = { flags = ["imf_program"], min = { treasury = 40 } }
biographer = "..."
opposition = "..."
textbook = "..."
```

Placeholders: `{country}`, `{leader}`, `{party}`, `{quarters}`, `{lean}`.
Refer to the leader with the pronoun placeholders, which follow the player's
choice: `{they}`, `{them}`, `{their}`, `{theirs}`, `{themselves}`, with
`{They}`, `{Their}`, `{Theirs}` to open a sentence, and `{were}` / `{have}`
for the verb after `{they}`. Write "the {leader}" in a sentence (see
`leader.toml` below). The validator rejects any other placeholder, and
wants three different texts per fragment, real flags, meters and endings, an
unconditional opening for every ending kind and an unconditional verdict, so
no account is ever empty. Reading a flag here doesn't stop it counting as
dangling: a dilemma must still read it.

## `own_memoir.toml`

Your own memoirs, written from the History page once a game is over
(`sim::own_memoir`). A chapter for each of the first three decisions in
`history.toml`'s account that you took yourself; you stand by it, own the
mistake or blame a minister who spoke on it. Three reviewers answer from the
record. Story only: it changes nothing in the game.

```toml
[by]                          # who reviews it, in the three history voices
biographer = "Your biographer"

[passages]                    # what you write: stand, own, blame
blame = "I was badly advised. {minister} sat at that table, ..."

[oath]                        # added to the chapter an inquiry asked about,
candid = "I said so under oath, ..."  # by its finding: candid, evasive, misled

[titles]                      # by how most of it is told: stand, own, blame, mixed
stand = ["No Regrets", "..."]

[[review]]                    # several per finding take turns by seed
finding = "blamed_warner"     # blamed_warner | blamed_backer | stood_wrongly |
                              # stood_rightly | owned_wrongly | owned_rightly
biographer = '... "{paper}" ... {minister} ...'
opposition = "..."
textbook = "..."

[[closing]]                   # the last word on the whole book
record = "some"               # the record backs all | some | none of it
biographer = "..."
opposition = "..."
textbook = "..."              # kept in Your record and the next handover file
```

"Wrongly" and "rightly" mean whether the record backs you: a decision did
harm when everything that came of it, on the day and later, adds up to a loss.
`{paper}` is the decision's title and has to be in every review, `{minister}`
in every one that blames. The leader's placeholders work as in
`history.toml`. The validator wants every finding and every closing covered,
and lines short enough to fit (135 characters a review line, 80 a closing,
60 an oath line, 28 a title). A history fragment that reads an `oath_` flag is
about the decision the inquiry asked about.

## `press.toml`

The morning papers: under the lead story on the report card, each paper
gives its own headline on the decision (`TurnReport::papers`, built by
`sim::press`). A paper's tone is **friendly**, **neutral** or **harsh**:
its `slant` times the option's `lean` (agreement), plus one step per
`press_step` points the Press meter sits above or below 50 after the
choice. So a hostile press turns even a friendly paper cold. Templates
and openings take turns in an order drawn from the seed
(`sim::rotation`), so none comes back until its pool runs out. That order
never touches the game's RNG, so press content can't change how a seed plays
or the balance.

```toml
press_step = 20

[[paper]]
id = "beacon"
name = "The Daily Beacon"
slant = -2                    # -3..-1 left, 1..3 right; never 0
motto = "For the people who do the work"

[[template]]
tone = "harsh"                # friendly | neutral | harsh
side = "left"                 # optional: left | right (default any)
text = "{choice}: the powerful win again"

[[opening]]                   # the article's first lines, under the headline
tone = "harsh"
side = "left"
text = "Once again the bill lands on the people least able to pay it. ..."
```

Placeholders: `{choice}` (the option label as a headline), `{title}`,
`{leader}`, `{country}`. Avoid `{title}` mid-sentence, since some titles
end in "?". An option's `headline_left` / `headline_right` replaces that
side's template while the Press meter leaves the paper's tone where a
neutral press would put it. The validator wants every paper to have a
template for each tone, only known placeholders, and overrides of
1..110 characters. Once there are any `[[opening]]`s, every paper needs one
for each tone written for its own side (so rivals never print the same
article), each of two or more sentences and at most 320 characters.

**Secret options.** `secret = true` marks an option nobody outside the room
knows you took ("Pay quietly"). No paper may name it the next morning, so it
must write three headlines about what the public *can* see: `headline` for
the Courier, whose front page then puts the outcome under "For your eyes
only", and `headline_left` / `headline_right` for its rivals. Both rivals
stay neutral and open with a `[[opening]]` marked `secret = true` (neutral,
at least one per side, never `{choice}` and never hinting that a decision was
taken). The validator checks all of this, and rejects a `voices.toml` line
tied to a secret option. Write the leak as a `delayed` effect or a
`[[newsroom.story]]`. Don't mark an option secret when its `outcome` or `why`
shows the public finding out at once.

## `leader.toml`

What "Your leader" offers before a new game (`sim::leader`): the player's
name, their party's name and a portrait. Those are cosmetic, so they aren't
part of the content version. The first of each list is the default.

```toml
names = ["Rowan Hale", "Maren Keane"]        # at most 24 characters
parties = ["Civic Union", "Reform League"]   # at most 20; reads well after "the"
portraits = ["leader_1", "leader_2"]         # content/portraits/<id>.png
```

The leader and party then appear in the words of the game. Nothing special
is needed in a dilemma: the party's name from `world.toml` ("the Civic
Union") becomes the player's, and the first "the President" in a text
becomes "President Hale" (later ones stay). In `press.toml` and
`history.toml`, "the {leader}" works the same way, and a bare `{leader}`, as
in a headline, is the surname alone. Without a leader (bots, `polsim`,
autoplay) all of them read "the President", known as "they".

The validator wants plain names within the limits, no repeats, the first
party to match `world.toml`, no rival's name and art for every portrait.

### Who you were before (`[[background]]`)

What the player did before politics (`sim::background`). Unlike the rest of
the file it changes how a game plays, so its numbers count towards the
content version (its words don't).

```toml
[[background]]
id = "doctor"                                  # sets the flag was_doctor
name = "Doctor"                                # at most 20 characters
story = "Before politics you ran a hospital ward. ..."  # at most 150
aim = "Never sell a patient's place ..."       # private; at most 110
start = { retirees = 6, press = -6 }           # meters, 1 to 8 either way
confidence = { health = 10, chief_of_staff = -10 }  # ministers, 1 to 12
```

- `start` and `confidence` each add up to 0: no background is the easy one.
  The story opens the chronicle; the picker adds who starts warmer and
  cooler by itself.
- "None" is always on offer and plays as if backgrounds didn't exist. Shared
  seeds and the daily challenge always play it. Saves and replays keep the
  pick.
- `was_<id>` reads like any other flag, in `requires` and `callbacks`. Only a
  background can set one.

An option can depend on the background, with the reason shown on its slip
(at most 90 characters):

```toml
[[dilemma.options]]
label = "Ring the generals yourself"
open_to = { army_officer = "You served with half of them." }

[[dilemma.options]]
label = "Close the hospital"
closed_to = { doctor = "You trained there. You can't sign this." }
```

- `open_to`: only these backgrounds are offered it. Nobody else hears of it.
- `closed_to`: these backgrounds see it under a padlock and can't take it.
- Each background opens five options and closes one
  (`crates/sim/tests/background.rs`), and none may be the noble one or the
  villain. A special option is different, not better: a minister argues
  against it and it has a real cost.
- An open option adds a line to its slip. Breaking news (`urgent`) has no
  room for one in large text, so don't give it any.
- Not both on one option. Whoever the player was, and with "None", at least
  two options without `requires` must stay open.

**The private aim.** `aim` completes "Your private aim: ..." in the picker and
in the chronicle's first line. Nobody in the game mentions it, but the
history books judge it: `history.toml` has three `aim_*` fragments for each
background, `met`, `broken` (a flag went against it) and `short` (none did,
but the final meter is too low). Exactly one of the three must fit any
finished game, and their weight puts them before every decision.

Check them with `polsim balance --backgrounds`, which also says how often
each aim is met, or play one with
`polsim --background doctor play` or `leader --background doctor`.

## Validator checks (`polsim validate`)

Errors: duplicate/invalid ids, unknown meters/advisors/followups, flags that
are required but never set, < 2 or > 5 options, start outside bounds or past
a fail line, empty text, bad turn ranges, **an effect without a `why`**,
**an option no minister argues against**, **fewer than two ministers on a
dilemma**, **free lunches** (an option with no cost now, later or via the
past), lean outside -3..3, chance outside (0, 1], a `[defer]` that pays you
or has a cost without a `why`, a `[dilemma.deferred]` block on a dilemma with
`deferrable = false`, an `unlock` naming a win nobody can have, honesty outside 0-100, a meter on two
ministers' `briefs` or (once anyone briefs) on none, a dilemma `image` that
isn't a PNG under `events/` or doesn't exist, an `away` option without
`[deputy]` memos for every temperament in the cabinet, a subject that
`world.toml` doesn't list, and anything wrong with a translated dilemma (see
"Dilemmas in another language").

Warnings: a subject nothing is about, overlong text/labels, missing outcome text, unreachable followups,
every option gated, **dangling decisions** (a flag set but never read — every
remembered decision should matter later), **Pareto-dominated options** (one
option is at least as good on every meter — not a real dilemma).

## `voices.toml`

Voices from the street: after each decision the report card quotes up to
three people from the factions the decision moved most, angriest first
(`sim::Game::street_voices`). A faction that rose is **pleased**, one that
fell by less than 4 is **worried**, and one that fell by 4 or more is
**angry**. Lines take turns in an order drawn from the seed
(`sim::rotation`), so nobody repeats themselves until that faction and mood's
pool runs out, and picking never changes the game. Of the lines whose turn it
is, one whose `region` is where that faction moved most goes first, so spread
each pool over the regions its voters live in.

```toml
[[line]]                      # a pool line
faction = "workers"
mood = "angry"                # pleased | worried | angry
name = "Gerda"
job = "shop steward"
place = "Selm"                # printed "Gerda, a shop steward in Selm"
region = "selm_coast"         # optional: the [[election.regions]] it is in
text = "We built this country with our backs."   # no quotation marks, <= 200 chars

[[line]]                      # a dilemma line: replaces the pool
faction = "workers"
dilemma = "port_strike"
choice = "Meet the union's demands"   # optional: only after this option
# mood = "pleased"                    # optional: any mood if left out
name = "Mara"
job = "docker"
place = "Selm"
text = "My kids saw their mum win."
```

For a faction, an option's own lines win over its dilemma's, which win
over the pool. The validator wants a pool line for every faction in every
mood, real factions, dilemmas and option labels, and a name, job and place
for everyone. Pool lines must fit any decision that moved that faction
that way, so write how it lands on the person, not the policy's name.

## `guide.toml`

The first-game guide and the "How to play" page, read by the desktop
front-end only (the simulation never sees it). The guide shows its notes one
at a time during a player's first game, until they finish or skip it; it
then never returns (`guide_seen` in the player's settings).

```toml
[[step]]
turn = 0              # the quarter (0-based) from which it may show: 0, 1 or 2
point = "meters"      # where it sits: meters, factions, ministers, vote, chronicle
title = "The nation"
text = "These dials are Calder ..."

[[how_to_play]]       # one section of the page on the title screen
heading = "Your job"
text = "You lead the government ..."
```

Steps must be in turn order and within the first three quarters, and every
step and section needs words; the `game` crate's tests check the shipped file.

## `credits.toml`

The credits page, opened from the title menu and read by the desktop
front-end only. Sections show in order, each a heading, one line per name and
optional small print.

```toml
[[section]]
title = "Fonts"
names = ["Silkscreen, by The Silkscreen Project Authors"]
note = "Under the SIL Open Font License 1.1."   # optional
```

Every section needs a title and at least one name; the `game` crate's tests
check the shipped file and that every bundled font is credited. A missing or
broken file leaves the page empty rather than stopping the game.

## Interface text (`lang/*.toml`)

The front-end's own words (buttons, labels, notes) live in `lang/en.toml`,
looked up by key. The simulation never reads them. Every screen is done (#79),
and `crates/game/src/lang_lint.rs` fails on English written in the code. The
dilemmas are translated in files of their own, below. Other words from
`content/` (`world.toml`, `press.toml`, `voices.toml`, the scenarios and so
on) can't be translated yet.

```toml
[language]
name = "English"               # what it calls itself, for the list in Options

[title.menu]
quit = "Quit"                  # the key title.menu.quit

[title]
footer = "{version} · {count} dilemmas loaded · prototype build"
```

- In code: `lang::t("title.menu.quit")`, or
  `lang::fill("title.footer", &[("version", &v), ("count", &n)])` to fill in
  the `{placeholders}`. Write whole sentences with placeholders, not pieces
  joined in code: word order differs between languages.
- Write keys out in full as literals. The tests check that each one is in
  `en.toml`, and that nothing there is unused.
- A translation is `lang/<code>.toml` with the same keys. Options, Gameplay
  offers every one there is (the row is hidden while there is only English)
  and applies it on restart; `--lang <code>` plays in it for one run. Keep every `{placeholder}`, in any order. An entry that is
  missing falls back to English (debug builds list them); one that is empty,
  has other placeholders or isn't a key in English is reported and ignored.
  The tests fail on those in the files we ship.
- `--lang test` shows a made-up, half-finished language
  (`crates/game/fixtures/lang/`), to see which words come from a file.
- `en.toml` is also built into the game, so the words survive a missing
  `content/` folder.

## Dilemmas in another language (`lang/<code>/dilemmas/*.toml`)

A translation's dilemmas go in a folder named after its code, beside its
`lang/<code>.toml`. The files have the shape of the English ones and are
matched by dilemma id, so they can be split up in any way. The easiest start
is to copy an English file and change its words:

```toml
[[dilemma]]
id = "bombing_plot"              # the English dilemma it translates
title = "La Saint-Jean"
text = """..."""

[[dilemma.options]]              # the same options, in the same order
label = "Adopter la loi telle quelle"
outcome = "..."
why = { stability = "..." }
```

- **Leave out** what you haven't translated: it stays in English. A list
  (options, advice, callbacks, delayed consequences) is matched by position,
  so give it as many entries as the English has; an entry may be empty.
- **Only words change.** Anything else (effects, flags, `advisor`, `chance`)
  may be left out, or repeated exactly as in English. `hush` is a list of
  words in your own language.
- `{placeholders}` can move or be left out, but not added. Write your party as
  `world.toml` names it ("Civic Union"): the player's own replaces it.
- `[[crisis]]` works the same way, by crisis id.
- `polsim validate` checks every language in `lang/`: an id that isn't in
  English, a list of another length, a changed rule, and everything it checks
  in the English words, such as their length. In the game, an entry that can't
  be used is printed and stays in English.
- The language changes no rule. Seeds, saves and replays work in all of them;
  what is already in a career's records stays in the language it was played in.
- In code, an option's label is not its name: use `Dilemma::taken` to find the
  option behind a decision, and `Choice::key` to remember one.

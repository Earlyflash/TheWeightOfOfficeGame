# Design: a richer electorate (#74)

Status: **agreed**. Paul settled the two open questions on 5 Dec (see
"Decisions" at the end).

## The problem

Before this work, Calder's voters were five flat factions (workers, business,
rural, progressives, military) with a weight each. They mixed three different
things: an occupation (workers, business), a place (rural) and a set of values
(progressives). That made them hard to extend: there was no way to say "the
young in the capital" or "poorer pensioners in the mill towns", and no way
for a decision to land differently in the north and the south.

Regions already exist (#40): each `[[election.regions]]` lists how many of
each faction's voters live there, and election night counts seats region by
region. What's missing is approval that varies by place and by wealth, and
an effect vocabulary that isn't just "+3 workers".

## The model in one paragraph

A **group** is one cell of *type × region × wealth band*: e.g. retired, in
the Varn valley, low income. Each group has a share of the electorate. Its
approval of you is its **type's approval** (today's faction meter, kept as
is) plus how well your **record** on five **traits** matches what that cell
cares about. Decisions move type approval directly (as now), move your
record on traits, or both. Elections count groups, not factions.

## Pieces

### Types

The existing faction meters stay and become the type axis, so all ~700
existing faction effects in `content/dilemmas` keep their meaning with no
migration. Each type keeps `start`, `drift`, `bands`, `fail_below` and its
minister link.

End state (decision 2): workers, business owners, farmers,
students and young people, retirees. `rural` becomes `farmers` and
`progressives` becomes `young` by a mechanical rename (the effects already
fit those groups); `retirees` is new and reached mostly through traits.
Military is no longer a voter type (decision 1).

### Regions

The five regions in `world.toml` stay. Each region's `voters` table already
says how many of each type live there; that becomes the group shares.

### Wealth bands

Three bands: `low`, `middle`, `high`. Each type says how its voters split
across them (`wealth = { low = 0.5, middle = 0.4, high = 0.1 }`); a region
may override it (the capital's workers are better paid). Bands are static at
first; letting the economy move people between bands is a later idea.

### Traits and your record

Five traits: `security`, `fairness`, `tradition`, `prosperity`,
`environment`. Your **record** on each is a hidden meter, 0..100, starting
at 50: what the country thinks you stand for. Effects can name a trait like
any meter (`effects = { fairness = 3, prosperity = -2 }`, each with a
`why`). Records do not drift and nothing fails on them.

Each group has a **stance** on each trait from -1 (hates it) to +1 (wants
it). Stances are additive, so content writes 5 numbers per type, per region
and per band instead of per cell:

```toml
[[factions]]            # the type
id = "workers"
stances = { fairness = 0.8, prosperity = 0.4, tradition = 0.1 }

[[election.regions]]
id = "varn_valley"
stances = { tradition = 0.4, environment = -0.3 }

[[electorate.wealth]]
id = "high"
stances = { fairness = -0.4, prosperity = 0.6 }
```

A group's stance is the clamped sum of the three.

### Approval of a group

```
approval(group) = clamp(type_meter
                        + sum over traits of stance(group, t) * (record[t] - 50) * k,
                        0, 100)
```

`k` is a world knob (start around 0.3, so a record of 70 on a trait a group
fully wants adds 6 points). With every record at 50 this is exactly today's
model, which is what makes step 1 safe. Type approval shown anywhere (the
nation panel, ministers' briefings, `fail_below`) becomes the
share-weighted mean over that type's groups.

All maps are `BTreeMap` and the order of types, regions, bands and traits is
the order in content, so the sum is deterministic.

### Elections

`election::count` already runs per region. It now sums groups: each group's
votes are `share × approval × conversion` for you, and the rest split by the
parties' `appeal`. Parties gain optional trait appeal
(`appeal_traits = { environment = 2.0 }`), so New Dawn picks up green votes
in any type, and the Country League picks up tradition. Election night's
breakdown gains "who moved": the two groups whose votes shifted most since
the last election. As built, the second is the biggest mover of another type,
because one type's neighbouring groups mostly move together.

### What the player sees (the pillar)

The player never sees the grid of numbers. They see it through people:

- **Ministers** brief on their own types and regions in character ("the
  mill towns are furious about the pay freeze"); slant and agendas apply as
  now.
- **Polls** can be bought by type, by region or by band, each with the
  usual margin. A national poll stays cheapest.
- **Street voices** pick speakers from the groups a decision moved most, so
  the line can say who they are: "a retired teacher in Selm".
- **State of the Nation** (#71) shows a type × region grid of mood icons,
  not numbers; exact numbers stay behind the show-stats option.
- **Records** (traits) are never shown as numbers. The press describes
  them ("the papers have started calling you the law-and-order premier").

### Bots and balance

Bots see true values, as now. The greedy bot scores options by the change
in seats-weighted approval, so it values trait effects through the same
sum. `polsim balance` gains per-type and per-region loss causes in `--json`
so content writers can see if one region always deserts.

Risk: trait effects move many groups at once, so they are stronger than a
faction effect of the same size. Keep `k` small and add trait effects to
content gradually, one dilemma file per PR, checking the greedy term-2
election-loss share (the tightest limit today).

## What does not change

- Faction effects in existing dilemmas, voices and history lines.
- Saves are versioned; a save without records loads with every record at 50.
- Replays stay deterministic: no new randomness except poll noise, which
  already uses `sim::rng::Rng`.

## Build steps

Each is one Idea issue and one PR. All six are built
(`crates/sim/src/electorate.rs`, `crates/sim/src/election.rs`).

1. **Groups and trait records in sim** (#229). Schema (`stances`, wealth bands,
   `[electorate]` with `k`), validator, group approval, type approval as the
   mean. No content uses traits yet, so balance must come out identical.
2. **Elections count groups** (#230). Per-group votes, `appeal_traits`, "who
   moved" in the election breakdown. Depends on 1.
3. **Military as an institution** (#231). Keeps its meter, coup and minister;
   loses its votes and party appeal. Depends on 1. As built, a faction with no
   `weight` is an institution, and the Military's voters in each region were
   shared out among the types who live there, so regions keep their size.
4. **Trait effects in content** (#232). One dilemma file per PR (`Part of`),
   adding trait effects where a decision is about values, not one group.
   Depends on 2.
5. **New types: farmers, young, retirees** (#233). The rename plus retirees, with
   voices and party appeal. Depends on 2. As built, retirees are 20% of the
   vote, taken from the four other types with every region keeping its size;
   the Health Minister speaks for them; and only decisions plainly about
   pensioners (the pension age, heating, triage) move them directly. The
   `rural` dilemma tag stays: it names a theme, not a voter type.
6. **See the electorate** (#234). Polls by type, region and band; mood grid on
   State of the Nation; voices name their group. Depends on 2; pairs with
   #71. As built, every poll already reads the types, and `[[polls.breakdowns]]`
   adds regions or wealth bands for a price. The grid opens from "Your voters"
   and uses the ministers' mood badges. A speaker comes from the region where
   their type moved most, when a line from there is due.

## Decisions

1. **Military is an institution only** (Paul, 5 Dec). It keeps its meter,
   coup (`fail_below`) and minister, but has no votes; its weight moves to
   the other types. No separate service-families voter type.
2. **Types are workers, business owners, farmers, young people and
   retirees** (Paul, 5 Dec): rename `rural` and `progressives`, add
   `retirees`.

Still open, for later: should wealth bands shift with the economy?

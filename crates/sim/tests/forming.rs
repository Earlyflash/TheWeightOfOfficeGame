//! Forming a government after a hung parliament (`[election.forming]`).

use sim::content::Content;
use sim::game::GameError;
use sim::validate::{Severity, validate};
use sim::{Ending, Game, Government, Replay};
use std::sync::Arc;

fn content() -> Arc<Content> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    Arc::new(Content::load_dir(dir).expect("content loads"))
}

/// Play the first available option until a hung parliament waits for a
/// government (Some) or the game ends without one (None).
fn hung(c: &Arc<Content>, seed: u64) -> Option<Game> {
    let mut g = Game::new(Arc::clone(c), seed);
    while !g.is_over() {
        if g.forming_government().is_some() {
            return Some(g);
        }
        let (i, _) = g.available_options()[0];
        g.choose(i).unwrap();
    }
    None
}

/// The first `n` seeds that reach a hung parliament.
fn hung_games(c: &Arc<Content>, n: usize) -> Vec<(u64, Game)> {
    (0..400)
        .filter_map(|s| hung(c, s).map(|g| (s, g)))
        .take(n)
        .collect()
}

#[test]
fn a_hung_parliament_waits_for_the_player() {
    let c = content();
    let games = hung_games(&c, 5);
    assert!(!games.is_empty(), "no seed reached a hung parliament");
    for (seed, mut g) in games {
        let count = g.forming_government().unwrap().clone();
        assert!(count.yours().seats < count.majority, "seed {seed}");
        let el = g.state.elections.last().unwrap();
        assert!(el.hung && !el.won, "seed {seed}");
        assert!(g.current_dilemma().is_none());
        assert!(!g.is_over());
        assert_eq!(g.choose(0).unwrap_err(), GameError::NoDilemma);
        assert!(!g.coalition_offers().is_empty() || g.minority_possible());
    }
}

#[test]
fn a_coalition_pays_its_price_and_sets_the_partner_flags() {
    let c = content();
    let mut checked = 0;
    for (seed, mut g) in hung_games(&c, 30) {
        let Government::Coalition { partners } = g.default_government() else {
            continue;
        };
        let log = g.state.log.len();
        let r = g.form_government(Government::Coalition {
            partners: partners.clone(),
        });
        let r = r.unwrap();
        assert!(g.state.flags.contains("coalition"), "seed {seed}");
        for p in &partners {
            assert!(g.state.flags.contains(&format!("partner_{p}")));
            let name = &c
                .world
                .election
                .parties
                .iter()
                .find(|x| &x.id == p)
                .unwrap()
                .name;
            assert!(
                g.state.log[log..]
                    .iter()
                    .any(|l| l.text.starts_with(&format!("Coalition deal with {name}"))),
                "seed {seed}: no deal logged"
            );
        }
        assert!(!r.consequences.is_empty() && !r.outcome.is_empty());
        assert!(r.consequences.iter().all(|x| !x.why.is_empty()));
        let el = g.state.elections.last().unwrap();
        assert!(el.won && el.count.as_ref().unwrap().coalition == partners);
        assert!(g.is_over() || g.current_dilemma().is_some());
        assert!(g.forming_government().is_none());
        checked += 1;
    }
    assert!(checked > 0, "no hung parliament with a willing coalition");
}

#[test]
fn minority_and_opposition() {
    let c = content();
    let (mut minority, mut opposition) = (false, false);
    for (seed, g) in hung_games(&c, 30) {
        if g.minority_possible() {
            let mut m = g.clone_game();
            m.form_government(Government::Minority).unwrap();
            assert!(m.state.flags.contains("minority_government"), "seed {seed}");
            assert!(!m.state.flags.contains("coalition"));
            assert!(m.state.elections.last().unwrap().won);
            minority = true;
        } else {
            let mut m = g.clone_game();
            assert_eq!(
                m.form_government(Government::Minority).unwrap_err(),
                GameError::InvalidGovernment
            );
        }
        let mut o = g.clone_game();
        let r = o.form_government(Government::Opposition).unwrap();
        assert!(matches!(r.ending, Some(Ending::LostElection { .. })));
        assert!(o.is_over() && !o.state.elections.last().unwrap().won);
        opposition = true;
    }
    assert!(minority && opposition);
}

#[test]
fn an_impossible_coalition_is_refused() {
    let c = content();
    let (_, mut g) = hung_games(&c, 1).pop().unwrap();
    let count = g.forming_government().unwrap().clone();
    let bad = |partners: Vec<&str>| Government::Coalition {
        partners: partners.into_iter().map(String::from).collect(),
    };
    for gov in [bad(vec![]), bad(vec!["nobody"])] {
        assert_eq!(g.can_form(&gov).unwrap_err(), GameError::InvalidGovernment);
    }
    // Any single offer too small for a majority is refused.
    for o in g.coalition_offers() {
        let gov = bad(vec![o.party.as_str()]);
        if count.yours().seats + o.seats < count.majority {
            assert_eq!(g.can_form(&gov).unwrap_err(), GameError::InvalidGovernment);
        }
        // Naming a partner twice doesn't count its seats twice.
        let twice = bad(vec![o.party.as_str(), o.party.as_str()]);
        assert!(g.can_form(&twice).is_err());
    }
    assert!(g.form_government(bad(vec![])).is_err());
    assert!(
        g.forming_government().is_some(),
        "a refused deal changes nothing"
    );
}

#[test]
fn courted_partners_cost_more_and_set_the_court_flag() {
    let c = content();
    let forming = c.world.election.forming.as_ref().unwrap();
    for (seed, g) in hung_games(&c, 60) {
        let Some(o) = g.coalition_offers().into_iter().find(|o| !o.willing) else {
            continue;
        };
        let deal = c
            .world
            .election
            .parties
            .iter()
            .find(|p| p.id == o.party)
            .unwrap();
        let deal = deal.deal.as_ref().unwrap();
        for (k, v) in &deal.effects {
            let want = if *v < 0 {
                (*v as f32 * forming.court_factor).round() as i32
            } else {
                *v
            };
            assert_eq!(o.effects[k], want, "seed {seed}: {k}");
        }
        // Court everyone on offer: enough for a majority whenever the
        // offers add up to one.
        let all: Vec<String> = g.coalition_offers().into_iter().map(|o| o.party).collect();
        let mut m = g.clone_game();
        if m.form_government(Government::Coalition { partners: all })
            .is_ok()
        {
            for f in &forming.court_flags {
                assert!(m.state.flags.contains(f), "seed {seed}");
            }
        }
        return;
    }
    panic!("no courted offer turned up");
}

#[test]
fn forming_a_government_replays_and_saves() {
    let c = content();
    let (_, mut g) = hung_games(&c, 1).pop().unwrap();
    // Round-trips through a save while waiting.
    let saved = g.to_save().to_json();
    let save = sim::SaveGame::from_json(&saved).unwrap();
    let loaded = Game::from_save(Arc::clone(&c), save).unwrap();
    assert!(loaded.forming_government().is_some());
    let gov = g.default_government();
    g.form_government(gov).unwrap();
    while !g.is_over() {
        if g.forming_government().is_some() {
            g.form_government(g.default_government()).unwrap();
            continue;
        }
        let (i, _) = g.available_options()[0];
        g.choose(i).unwrap();
    }
    let replay: Replay = g.to_replay().unwrap();
    assert!(
        replay
            .actions
            .iter()
            .any(|a| matches!(a, sim::Action::Form { .. }))
    );
    let again = replay.run(Arc::clone(&c)).unwrap();
    assert_eq!(again.state.values, g.state.values);
    assert_eq!(again.state.flags, g.state.flags);
}

#[test]
fn the_validator_checks_deals() {
    let base = content();
    let mut c = (*base).clone();
    c.world.election.parties[0].deal = None;
    let issues = validate(&c);
    assert!(
        issues
            .iter()
            .any(|i| i.severity == Severity::Error && i.message.contains("needs a `deal`")),
        "{issues:?}"
    );
    let mut c = (*base).clone();
    let deal = c.world.election.parties[0].deal.as_mut().unwrap();
    deal.why.clear();
    let issues = validate(&c);
    assert!(
        issues
            .iter()
            .any(|i| i.severity == Severity::Error && i.message.contains("has no why"))
    );
    let mut c = (*base).clone();
    c.world.election.forming.as_mut().unwrap().court_factor = 0.5;
    assert!(
        validate(&c)
            .iter()
            .any(|i| i.message.contains("court_factor"))
    );
}

/// A partner whose deal includes a seat puts its own minister in your
/// cabinet, and the game names their party from then on (#385).
#[test]
fn a_partner_minister_joins_the_cabinet_under_their_party() {
    let c = content();
    let (party, seat) = c
        .world
        .election
        .parties
        .iter()
        .find_map(|p| {
            let d = p.deal.as_ref()?;
            (!d.seat.is_empty()).then(|| (p.id.clone(), d.seat.clone()))
        })
        .expect("a deal with a cabinet seat");
    // Never an ordinary replacement for the seat.
    let fresh = Game::new(Arc::clone(&c), 1);
    assert!(
        fresh
            .candidates(&seat)
            .iter()
            .all(|(_, s)| s.party.is_empty())
    );
    assert!(fresh.minister_party(&seat).is_none());

    let mut checked = 0;
    for (seed, mut g) in hung_games(&c, 200) {
        let offers = g.coalition_offers();
        let Some(o) = offers.iter().find(|o| o.party == party) else {
            continue;
        };
        let (name, role) = o.minister.clone().expect("offer names the minister");
        let count = g.forming_government().unwrap().clone();
        let mut seats = count.yours().seats + o.seats;
        let mut partners = vec![party.clone()];
        for other in offers.iter().filter(|x| x.party != party) {
            if seats >= count.majority {
                break;
            }
            seats += other.seats;
            partners.push(other.party.clone());
        }
        if seats < count.majority {
            continue;
        }
        let before = g.minister_name(&seat).to_string();
        let r = g
            .form_government(Government::Coalition { partners })
            .unwrap();
        assert_eq!(g.minister_name(&seat), name, "seed {seed}");
        assert!(g.in_cabinet(&seat));
        let (_, p) = g.minister_party(&seat).expect("their party");
        assert_eq!(p.id, party);
        let ap = r
            .appointments
            .iter()
            .find(|a| a.advisor == seat)
            .expect("the report announces them");
        assert_eq!(
            (ap.name.as_str(), ap.role.as_str()),
            (name.as_str(), role.as_str())
        );
        assert_eq!(ap.replaces, before);
        assert!(ap.bio.contains(&p.name), "seed {seed}: {}", ap.bio);
        checked += 1;
    }
    assert!(checked > 0, "no hung parliament offered the seat");
}

#[test]
fn the_validator_checks_partner_seats() {
    let base = content();
    let mut c = (*base).clone();
    let p = c
        .world
        .election
        .parties
        .iter_mut()
        .find(|p| p.deal.as_ref().is_some_and(|d| !d.seat.is_empty()))
        .unwrap();
    p.deal.as_mut().unwrap().seat = "finance".into();
    let issues = validate(&c);
    assert!(
        issues
            .iter()
            .any(|i| i.severity == Severity::Error && i.message.contains("needs a successor")),
        "{issues:?}"
    );
    assert!(
        issues
            .iter()
            .any(|i| i.severity == Severity::Error && i.message.contains("has no deal")),
        "{issues:?}"
    );
}

trait CloneGame {
    fn clone_game(&self) -> Game;
}

impl CloneGame for Game {
    fn clone_game(&self) -> Game {
        Game {
            content: Arc::clone(&self.content),
            state: self.state.clone(),
        }
    }
}

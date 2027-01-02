//! Forming a government after a hung parliament.
//!
//! When no party wins a majority alone, the game stops after election
//! night and asks the player how to govern (see `[election.forming]` in
//! `world.toml`):
//! - **Coalition.** Pick one or more partners whose seats, with yours, make
//!   a majority. Each partner names its price ([`PartyDef::deal`]), paid the
//!   moment you agree. A party whose voters are a little short of wanting
//!   the deal (within `court_margin` of its `partner_min`) can still be
//!   courted, but its losses cost `court_factor` times as much and set
//!   `court_flags`, which later content reads.
//! - **Minority.** If you are the largest party, govern alone without a
//!   majority, at the price of `forming.minority`.
//! - **Opposition.** Refuse every deal and leave office: the game ends as a
//!   lost election.
//!
//! Everything here is a pure function of the game state, so replays and
//! the balance bots stay deterministic.
//!
//! [`PartyDef::deal`]: crate::content::PartyDef::deal

use crate::content::{Deal, Effects, Reasons};
use crate::election::Count;
use crate::game::{Consequence, Ending, Game, GameError, LogEntry, TurnReport};
use crate::replay::Action;
use serde::{Deserialize, Serialize};

/// How the player chose to govern after a hung parliament.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Government {
    /// With these partners (party ids), whose seats and yours make a majority.
    Coalition { partners: Vec<String> },
    /// Alone, without a majority.
    Minority,
    /// Not at all: refuse every deal and leave office.
    Opposition,
}

/// One party's offer to partner you.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub party: String,
    pub name: String,
    pub seats: u32,
    /// Its voters want the deal. False = courted at a higher price.
    pub willing: bool,
    /// What it wants, in a line.
    pub ask: String,
    /// What agreeing costs you now (losses already raised when courted).
    pub effects: Effects,
    pub why: Reasons,
    /// The minister the party puts in your cabinet if you sign, as
    /// (their name, the post they take), when its deal includes a seat.
    pub minister: Option<(String, String)>,
}

impl Game {
    /// The hung parliament waiting for a government, if there is one. No
    /// dilemma is pending until [`Game::form_government`] is called.
    pub fn forming_government(&self) -> Option<&Count> {
        if !self.state.forming || self.is_over() {
            return None;
        }
        self.state.elections.last()?.count.as_ref()
    }

    /// Every party that would partner you now, biggest first (content order
    /// breaks ties). Empty when no government is being formed.
    pub fn coalition_offers(&self) -> Vec<Offer> {
        self.forming_government()
            .map(|c| self.offers_for(c))
            .unwrap_or_default()
    }

    /// Whether going it alone as a minority government is on the table:
    /// you are the largest party.
    pub fn minority_possible(&self) -> bool {
        self.forming_government()
            .is_some_and(|c| self.minority_for(c))
    }

    /// Whether `government` can be formed now.
    pub fn can_form(&self, government: &Government) -> Result<(), GameError> {
        if self.is_over() {
            return Err(GameError::GameOver);
        }
        let count = self.forming_government().ok_or(GameError::NotForming)?;
        self.check(count, government)
    }

    /// The government the sim formed before players chose: the biggest
    /// willing partners until a majority, or opposition if they don't reach
    /// one. The balance bots use it, so balance runs play as they did.
    pub fn default_government(&self) -> Government {
        let Some(count) = self.forming_government() else {
            return Government::Opposition;
        };
        let mut seats = count.yours().seats;
        let mut partners = Vec::new();
        for o in self.offers_for(count).into_iter().filter(|o| o.willing) {
            if seats >= count.majority {
                break;
            }
            seats += o.seats;
            partners.push(o.party);
        }
        if seats >= count.majority {
            Government::Coalition { partners }
        } else {
            Government::Opposition
        }
    }

    /// Form `government` after a hung parliament: pay the deals' prices,
    /// take office (or leave it) and move on to the next dilemma.
    pub fn form_government(&mut self, government: Government) -> Result<TurnReport, GameError> {
        self.can_form(&government)?;
        let count = self
            .forming_government()
            .cloned()
            .ok_or(GameError::NotForming)?;
        let offers = self.offers_for(&count);
        let cfg = self
            .content
            .world
            .election
            .forming
            .clone()
            .unwrap_or_default();
        self.state.appointing.clear();
        self.state.actions.push(Action::Form {
            government: government.clone(),
        });
        self.state.forming = false;
        let turn = self.state.turn;
        let mut report = TurnReport::default();

        let partners = match &government {
            Government::Opposition => {
                let text = if cfg.refuse_text.trim().is_empty() {
                    "You refuse every deal and lead your party into opposition.".to_string()
                } else {
                    cfg.refuse_text.trim().to_string()
                };
                self.state.log.push(LogEntry {
                    turn,
                    text: text.clone(),
                    changes: Effects::new(),
                    origin: None,
                    proven_right: Vec::new(),
                });
                report.outcome = text;
                let term = self.state.elections.last().map_or(0, |e| e.term);
                let share = count.yours().votes;
                self.end(Ending::LostElection { term, share }, &mut report);
                self.snapshot_turns();
                return Ok(report);
            }
            Government::Minority => Vec::new(),
            Government::Coalition { partners } => partners.clone(),
        };

        if let Some(e) = self.state.elections.last_mut() {
            e.won = true;
            if let Some(c) = &mut e.count {
                c.won = true;
                c.coalition = partners.clone();
            }
        }
        // Clears last term's flags and sets `coalition` / `partner_<id>`.
        self.take_office(&partners, &mut report);

        let mut outcome = Vec::new();
        if government == Government::Minority {
            outcome.push(self.pay(
                &cfg.minority,
                &cfg.minority.effects,
                "minority",
                &mut report,
            ));
        }
        let mut courted = false;
        for id in &partners {
            let Some(o) = offers.iter().find(|o| &o.party == id) else {
                continue;
            };
            let Some(deal) = self.deal_of(id).cloned() else {
                continue;
            };
            courted |= !o.willing;
            outcome.push(self.pay(&deal, &o.effects, &o.name, &mut report));
            if !deal.seat.is_empty() {
                self.seat_partner_minister(&deal.seat, id, &mut report);
            }
        }
        if courted {
            for f in &cfg.court_flags {
                self.state.flags.insert(f.clone());
            }
        }
        report.outcome = outcome
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" ");

        if !self.draw_next(&mut report.events) {
            self.advance(&mut report);
        }
        self.hear_street(&mut report);
        self.open_inquiry();
        self.snapshot_turns();
        Ok(report)
    }

    /// Whether any government at all (other than opposition) can be formed
    /// from `count`.
    pub(crate) fn can_form_any(&self, count: &Count) -> bool {
        if self.content.world.election.forming.is_none() {
            return false;
        }
        let reach: u32 = self.offers_for(count).iter().map(|o| o.seats).sum();
        self.minority_for(count) || count.yours().seats + reach >= count.majority
    }

    fn deal_of(&self, party: &str) -> Option<&Deal> {
        self.content
            .world
            .election
            .parties
            .iter()
            .find(|p| p.id == party)?
            .deal
            .as_ref()
    }

    fn offers_for(&self, count: &Count) -> Vec<Offer> {
        let ec = &self.content.world.election;
        let Some(cfg) = &ec.forming else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for p in &ec.parties {
            let (Some(min), Some(deal)) = (p.partner_min, &p.deal) else {
                continue;
            };
            let Some(r) = count.parties.iter().find(|r| r.id == p.id) else {
                continue;
            };
            if r.seats == 0 || (!r.willing && r.mood < min - cfg.court_margin) {
                continue;
            }
            let factor = if r.willing {
                1.0
            } else {
                cfg.court_factor.max(1.0)
            };
            let effects = deal
                .effects
                .iter()
                .map(|(k, v)| {
                    let v = if *v < 0 {
                        (*v as f32 * factor).round() as i32
                    } else {
                        *v
                    };
                    (k.clone(), v)
                })
                .collect();
            out.push(Offer {
                party: p.id.clone(),
                name: p.name.clone(),
                seats: r.seats,
                willing: r.willing,
                ask: deal.ask.trim().to_string(),
                effects,
                why: deal.why.clone(),
                minister: self.partner_minister(&deal.seat, &p.id),
            });
        }
        // Stable: equal seats keep content order.
        out.sort_by_key(|o| std::cmp::Reverse(o.seats));
        out
    }

    fn minority_for(&self, count: &Count) -> bool {
        let Some(cfg) = &self.content.world.election.forming else {
            return false;
        };
        if cfg.minority.ask.trim().is_empty() {
            return false;
        }
        let mine = count.yours().seats;
        mine > 0 && count.parties.iter().skip(1).all(|p| p.seats <= mine)
    }

    fn check(&self, count: &Count, government: &Government) -> Result<(), GameError> {
        match government {
            Government::Opposition => Ok(()),
            Government::Minority if self.minority_for(count) => Ok(()),
            Government::Minority => Err(GameError::InvalidGovernment),
            Government::Coalition { partners } => {
                let offers = self.offers_for(count);
                let mut seats = count.yours().seats;
                for (i, id) in partners.iter().enumerate() {
                    if partners[..i].contains(id) {
                        return Err(GameError::InvalidGovernment);
                    }
                    let o = offers
                        .iter()
                        .find(|o| &o.party == id)
                        .ok_or(GameError::InvalidGovernment)?;
                    seats += o.seats;
                }
                if partners.is_empty() || seats < count.majority {
                    return Err(GameError::InvalidGovernment);
                }
                Ok(())
            }
        }
    }

    /// Pay one deal's price (`effects`, already scaled) and set its flags.
    /// Returns its outcome line.
    fn pay(
        &mut self,
        deal: &Deal,
        effects: &Effects,
        who: &str,
        report: &mut TurnReport,
    ) -> String {
        let turn = self.state.turn;
        let changes = self.apply(effects);
        for (k, v) in &changes {
            *report.changes.entry(k.clone()).or_default() += v;
            report.consequences.push(Consequence {
                meter: k.clone(),
                delta: *v,
                why: deal.why.get(k).cloned().unwrap_or_default(),
            });
        }
        for f in &deal.set_flags {
            self.state.flags.insert(f.clone());
        }
        let ask = deal.ask.trim();
        self.state.log.push(LogEntry {
            turn,
            text: if who == "minority" {
                format!("Minority government: {ask}")
            } else {
                format!("Coalition deal with {who}: {ask}")
            },
            changes,
            origin: None,
            proven_right: Vec::new(),
        });
        deal.text.trim().to_string()
    }
}

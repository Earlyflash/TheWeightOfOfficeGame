//! The decision map on the game-over screen: the road you took through the
//! decision tree, and a glimpse of the roads you didn't.
//!
//! - one [`NodeKind::Decision`] node per decision in
//!   [`GameState::history`](crate::game::GameState::history), in order;
//! - an edge from a decision to each later one that read a flag it set, or
//!   that it queued up as a followup;
//! - one [`NodeKind::Echo`] node per delayed consequence ("because of …"),
//!   joined to the decision that caused it;
//! - [`NodeKind::Unseen`] nodes for dilemmas another option would have led
//!   to and that never reached your desk.
//!
//! Pure and deterministic: built from the finished game and the content,
//! with no hashing and a fixed order throughout.

use crate::content::{Callback, Choice, Content, Dilemma, Effects, Requirements};
use crate::game::Game;
use std::collections::{BTreeMap, BTreeSet};

/// At most this many unseen dilemmas hang off one decision, so the map
/// stays readable.
pub const MAX_UNSEEN_PER_DECISION: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    /// A decision you took.
    Decision,
    /// A delayed consequence of one of your decisions.
    Echo,
    /// A dilemma you never saw, that another option would have led to.
    Unseen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub kind: NodeKind,
    /// The turn it happened (for an unseen node, the turn of the decision
    /// it hangs off).
    pub turn: u32,
    /// Dilemma id (empty for an echo).
    pub dilemma: String,
    /// Dilemma title, or for an echo the title of the decision behind it.
    pub title: String,
    /// The option you chose; for an echo, what happened; for an unseen
    /// node, the option that would have led there.
    pub detail: String,
    /// Meter changes (on the day for a decision, the echo's own for an
    /// echo, none for an unseen node).
    pub changes: Effects,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    /// The later dilemma read this flag, set by the earlier choice.
    Flag(String),
    /// The earlier choice queued the later dilemma.
    Followup,
    /// A delayed consequence of the decision.
    Because,
    /// Where another option would have led.
    Untaken,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub link: Link,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecisionGraph {
    /// Decisions first (index `i` is `history[i]`), then echoes, then
    /// unseen dilemmas.
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

fn req_flags(r: &Requirements, out: &mut BTreeSet<String>) {
    out.extend(r.flags.iter().cloned());
    out.extend(r.any_flags.iter().cloned());
}

fn callback_reads(cbs: &[Callback], out: &mut BTreeSet<String>) {
    for cb in cbs {
        req_flags(&cb.requires, out);
    }
}

/// Every flag a dilemma reads to decide whether it fires or what it says.
fn dilemma_reads(d: &Dilemma) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    req_flags(&d.requires, &mut out);
    callback_reads(&d.callbacks, &mut out);
    for o in &d.options {
        req_flags(&o.requires, &mut out);
        callback_reads(&o.callbacks, &mut out);
    }
    out
}

/// Every flag a choice can set, directly or through its callbacks, delayed
/// consequences and campaign promise.
fn choice_sets(d: &Dilemma, c: &Choice) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = c.set_flags.iter().cloned().collect();
    for cb in &c.callbacks {
        out.extend(cb.set_flags.iter().cloned());
        for d in &cb.delayed {
            out.extend(d.set_flags.iter().cloned());
        }
    }
    for d in &c.delayed {
        out.extend(d.set_flags.iter().cloned());
    }
    if let Some(p) = &c.promise {
        out.insert(p.flag.clone());
    }
    if d.burns_source(c) {
        out.insert(crate::classified::SOURCE_BURNED.into());
    }
    out
}

fn chosen<'a>(content: &'a Content, dilemma: &str, label: &str) -> Option<&'a Choice> {
    content
        .dilemma(dilemma)?
        .options
        .iter()
        .find(|o| o.label == label)
}

/// Builds the map of a game (normally a finished one).
pub fn decision_graph(game: &Game) -> DecisionGraph {
    let st = &game.state;
    let content = &*game.content;
    let mut g = DecisionGraph::default();

    // Decisions, with the changes logged on the day.
    for o in &st.history {
        let text = o.log_text();
        let changes = st
            .log
            .iter()
            .find(|e| e.turn == o.turn && e.origin.is_none() && e.text == text)
            .map(|e| e.changes.clone())
            .unwrap_or_default();
        g.nodes.push(Node {
            kind: NodeKind::Decision,
            turn: o.turn,
            dilemma: o.dilemma.clone(),
            title: o.title.clone(),
            detail: o.choice.clone(),
            changes,
        });
    }
    let decisions = st.history.len();
    let picks: Vec<Option<&Choice>> = st
        .history
        .iter()
        .map(|o| chosen(content, &o.dilemma, &o.choice))
        .collect();
    let sets: Vec<BTreeSet<String>> = (st.history.iter().zip(&picks))
        .map(|(o, c)| {
            let d = content.dilemma(&o.dilemma);
            d.zip(*c)
                .map(|(d, c)| choice_sets(d, c))
                .unwrap_or_default()
        })
        .collect();

    // Links between decisions: the latest earlier decision that set each
    // flag a dilemma reads, and the choice that queued it.
    let mut linked: BTreeSet<(usize, usize)> = BTreeSet::new();
    for (j, o) in st.history.iter().enumerate() {
        if let Some(i) = (0..j).rev().find(|&i| {
            picks[i].and_then(|c| c.followup.as_deref()) == Some(o.dilemma.as_str())
                && !st.history[i + 1..j].iter().any(|h| h.dilemma == o.dilemma)
        }) && linked.insert((i, j))
        {
            g.edges.push(Edge {
                from: i,
                to: j,
                link: Link::Followup,
            });
        }
        let Some(d) = content.dilemma(&o.dilemma) else {
            continue;
        };
        for flag in dilemma_reads(d) {
            if let Some(i) = (0..j).rev().find(|&i| sets[i].contains(&flag))
                && linked.insert((i, j))
            {
                g.edges.push(Edge {
                    from: i,
                    to: j,
                    link: Link::Flag(flag),
                });
            }
        }
    }

    // Delayed consequences.
    for e in &st.log {
        let Some(origin) = &e.origin else { continue };
        let Some(i) = st.history.iter().position(|h| h == origin) else {
            continue;
        };
        g.nodes.push(Node {
            kind: NodeKind::Echo,
            turn: e.turn,
            dilemma: String::new(),
            title: origin.title.clone(),
            detail: e.text.clone(),
            changes: e.changes.clone(),
        });
        g.edges.push(Edge {
            from: i,
            to: g.nodes.len() - 1,
            link: Link::Because,
        });
    }

    // Roads not taken: dilemmas you never saw that another option would
    // have queued, or that read a flag only another option sets.
    let mut readers: BTreeMap<&str, Vec<&Dilemma>> = BTreeMap::new();
    for d in &content.dilemmas {
        // Only flags that gate the dilemma: one that merely colours its
        // briefing would have come up anyway.
        let gates: BTreeSet<&str> = d
            .requires
            .flags
            .iter()
            .chain(&d.requires.any_flags)
            .map(String::as_str)
            .collect();
        for f in gates {
            readers.entry(f).or_default().push(d);
        }
    }
    let mut shown: BTreeSet<&str> = BTreeSet::new();
    for i in 0..decisions {
        let Some(d) = content.dilemma(&st.history[i].dilemma) else {
            continue;
        };
        let mut added = 0;
        for other in &d.options {
            // One your past kept from you was never a road at all.
            if Some(other.label.as_str()) == picks[i].map(|c| c.label.as_str())
                || !other.allows(st.background.as_deref())
            {
                continue;
            }
            let mut targets: Vec<&Dilemma> = Vec::new();
            if let Some(f) = other.followup.as_deref().and_then(|f| content.dilemma(f)) {
                targets.push(f);
            }
            for flag in choice_sets(d, other).difference(&sets[i]) {
                if let Some(rs) = readers.get(flag.as_str()) {
                    targets.extend(rs.iter().copied());
                }
            }
            for t in targets {
                if added >= MAX_UNSEEN_PER_DECISION {
                    break;
                }
                if st.seen.contains_key(&t.id) || game.skips(t) || !shown.insert(t.id.as_str()) {
                    continue;
                }
                g.nodes.push(Node {
                    kind: NodeKind::Unseen,
                    turn: st.history[i].turn,
                    dilemma: t.id.clone(),
                    title: t.title.clone(),
                    detail: other.label.clone(),
                    changes: Effects::new(),
                });
                g.edges.push(Edge {
                    from: i,
                    to: g.nodes.len() - 1,
                    link: Link::Untaken,
                });
                added += 1;
            }
        }
    }
    g
}

use alloc::collections::BTreeMap;

use crate::fading;
use crate::rules::FadeSettings;
use crate::types::{Activity, Credit, CreditTotal, Pair, Strength, Viscosity};
use crate::vitality::{Moved, Vitality};

/// Which things are associated, and how strongly.
///
/// The key type decides what can be associated. An engram keeps its own
/// associations by trace number, so none of them can lead outside it. A memory
/// keeps the ones between engrams by full trace ID.
#[derive(Debug, Clone, PartialEq)]
pub struct Associations<K> {
    links: BTreeMap<Pair<K>, Vitality>,
}

/// What joint credit did to a pair.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Joined {
    /// They weren't associated, and now they are.
    Formed(Moved),
    /// They were associated already.
    Strengthened(Moved),
}

impl<K: Ord + Clone> Associations<K> {
    pub const fn new() -> Self {
        Self {
            links: BTreeMap::new(),
        }
    }

    /// Associates a pair at the strength that the rules set.
    pub fn form(
        &mut self,
        pair: Pair<K>,
        viscosity: Viscosity,
        now: Activity,
        rules: &FadeSettings,
    ) {
        let link = Vitality::form(rules.formed, CreditTotal::NONE, viscosity, now, rules);
        self.links.insert(pair, link);
    }

    /// Strengthens a pair that was used together, or associates it if the
    /// credit is enough to lift it above the floor.
    pub fn join(
        &mut self,
        pair: Pair<K>,
        viscosity: Viscosity,
        now: Activity,
        credit: Credit,
        rules: &FadeSettings,
    ) -> Option<Joined> {
        if let Some(link) = self.links.get_mut(&pair) {
            return Some(Joined::Strengthened(link.strengthen(now, credit, rules)));
        }
        let before = Strength::NONE;
        let after = fading::strengthened(before, CreditTotal::NONE, credit, rules);
        if after <= rules.floor {
            return None;
        }
        let recent = CreditTotal::NONE.plus(credit);
        let link = Vitality::form(after, recent, viscosity, now, rules);
        let faint_at = link.faint_at();
        self.links.insert(pair, link);
        Some(Joined::Formed(Moved {
            before,
            after,
            faint_at,
        }))
    }

    pub fn remove(&mut self, pair: &Pair<K>) -> bool {
        self.links.remove(pair).is_some()
    }

    /// Removes every association that has an end that matches.
    pub fn remove_touching(&mut self, is_gone: impl Fn(&K) -> bool) {
        self.links
            .retain(|pair, _| !is_gone(pair.first()) && !is_gone(pair.second()));
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Pair<K>, &Vitality)> {
        self.links.iter()
    }

    /// Lists the pairs still associated at `now`, and how strongly.
    pub fn at(
        &self,
        now: Activity,
        rules: &FadeSettings,
    ) -> impl Iterator<Item = (&Pair<K>, Strength)> {
        self.links
            .iter()
            .filter(move |(_, link)| !link.is_faint(now))
            .map(move |(pair, link)| (pair, link.strength_at(now, rules)))
    }
}

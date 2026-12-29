use std::collections::{HashMap, HashSet};

const MOST_OWN: usize = 50;
const MOST_PLACED: usize = 2_000;
const MOST_HELD: usize = 10_000;
const LONGEST_NAME: usize = 40;
const LONGEST_TIP: usize = 200;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TabPaint {
    pub color: Option<u32>,
    pub frame: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabIcon {
    Image(String),
    Furni(String),
    Badge(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnTab {
    pub id: u32,
    pub name: String,
    pub tip: String,
    pub icon: Option<TabIcon>,
    pub number: Option<u32>,
    pub held: Vec<i32>,
    pub holds_the_rest: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Planned {
    Friend(i32),
    Rest,
    Own(OwnTab),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Friend(i32),
    Own(u32),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BarPlan {
    tabs: Vec<(Planned, TabPaint)>,
    placed: HashMap<i32, TabPaint>,
    held: HashMap<i32, u32>,
    rest: Option<TabPaint>,
    rest_holder: Option<u32>,
}

impl BarPlan {
    pub fn new(tabs: Vec<(Planned, TabPaint)>) -> Self {
        let mut plan = Self::default();
        let mut own = HashSet::new();
        for (tab, paint) in tabs {
            let tab = match tab {
                Planned::Friend(id) if plan.placed.len() < MOST_PLACED && !plan.placed.contains_key(&id) => {
                    plan.placed.insert(id, paint);
                    Planned::Friend(id)
                }
                Planned::Rest if plan.rest.is_none() => {
                    plan.rest = Some(paint);
                    Planned::Rest
                }
                Planned::Own(tab) if own.len() < MOST_OWN && own.insert(tab.id) => Planned::Own(plan.hold(tab)),
                _ => continue,
            };
            plan.tabs.push((tab, paint));
        }
        plan
    }

    fn hold(&mut self, mut tab: OwnTab) -> OwnTab {
        for friend in std::mem::take(&mut tab.held) {
            if self.held.len() < MOST_HELD {
                self.held.entry(friend).or_insert(tab.id);
            }
        }
        if tab.holds_the_rest {
            self.rest_holder.get_or_insert(tab.id);
        }
        tab.name = tab.name.chars().take(LONGEST_NAME).collect();
        tab.tip = tab.tip.chars().take(LONGEST_TIP).collect();
        tab
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn own(&self, id: u32) -> Option<(&OwnTab, TabPaint)> {
        self.tabs.iter().find_map(|(tab, paint)| match tab {
            Planned::Own(tab) if tab.id == id => Some((tab, *paint)),
            _ => None,
        })
    }

    pub fn paint(&self, entry: Entry) -> TabPaint {
        match entry {
            Entry::Friend(id) => self.placed.get(&id).copied().or(self.rest).unwrap_or_default(),
            Entry::Own(id) => self.own(id).map(|(_, paint)| paint).unwrap_or_default(),
        }
    }

    pub fn holder(&self, friend: i32) -> Option<u32> {
        let is_loose = !self.placed.contains_key(&friend);
        self.held.get(&friend).copied().or_else(|| self.rest_holder.filter(|_| is_loose))
    }

    pub fn holds_friends(&self, id: u32) -> bool {
        self.rest_holder == Some(id) || self.held.values().any(|holder| *holder == id)
    }

    fn is_rest(&self, friend: i32) -> bool {
        !self.placed.contains_key(&friend) && !self.held.contains_key(&friend)
    }

    pub fn is_shown(&self, friend: i32) -> bool {
        let is_kept = self.rest.is_none() && self.rest_holder.is_some();
        self.placed.contains_key(&friend) || (self.is_rest(friend) && !is_kept)
    }

    pub fn entries(&self, online: &[i32]) -> Vec<Entry> {
        let mut entries = Vec::with_capacity(online.len() + self.tabs.len());
        let known: HashSet<i32> = online.iter().copied().collect();
        let rest = || online.iter().copied().filter(|&friend| self.is_rest(friend)).map(Entry::Friend);
        for (tab, _) in &self.tabs {
            match tab {
                Planned::Friend(id) => entries.extend(known.contains(id).then_some(Entry::Friend(*id))),
                Planned::Rest => entries.extend(rest()),
                Planned::Own(tab) => entries.push(Entry::Own(tab.id)),
            }
        }
        if self.rest.is_none() && self.rest_holder.is_none() {
            entries.extend(rest());
        }
        entries
    }

    pub fn images(&self) -> impl Iterator<Item = &str> {
        self.tabs.iter().filter_map(|(tab, _)| match tab {
            Planned::Own(OwnTab { icon: Some(TabIcon::Image(image)), .. }) => Some(image.as_str()),
            _ => None,
        })
    }
}

#[derive(Debug, Default)]
pub struct FriendBarPlans {
    plans: Vec<(String, BarPlan)>,
    revision: u32,
}

impl FriendBarPlans {
    pub fn set(&mut self, plugin: &str, plan: BarPlan) {
        let at = self.plans.iter().position(|(owner, _)| owner == plugin);
        match at {
            _ if plan.is_empty() => return self.forget(plugin),
            Some(at) if self.plans[at].1 == plan => return,
            Some(at) => self.plans[at].1 = plan,
            None => self.plans.push((plugin.to_owned(), plan)),
        }
        self.revision += 1;
    }

    pub fn forget(&mut self, plugin: &str) {
        let before = self.plans.len();
        self.plans.retain(|(owner, _)| owner != plugin);
        self.revision += u32::from(self.plans.len() != before);
    }

    pub fn shown(&self) -> Option<(&str, &BarPlan)> {
        self.plans.last().map(|(owner, plan)| (owner.as_str(), plan))
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONLINE: [i32; 4] = [10, 11, 12, 13];

    fn plan(tabs: impl IntoIterator<Item = Planned>) -> BarPlan {
        BarPlan::new(tabs.into_iter().map(|tab| (tab, TabPaint::default())).collect())
    }

    fn own(id: u32, held: &[i32]) -> OwnTab {
        OwnTab { id, held: held.to_vec(), ..OwnTab::default() }
    }

    fn friends(entries: &[i32]) -> Vec<Entry> {
        entries.iter().copied().map(Entry::Friend).collect()
    }

    #[test]
    fn friends_go_where_they_are_placed_and_nobody_is_lost() {
        assert_eq!(plan([Planned::Friend(12), Planned::Friend(99), Planned::Friend(12)]).entries(&ONLINE), friends(&[12, 10, 11, 13]));
        assert_eq!(plan([Planned::Rest, Planned::Friend(10), Planned::Rest]).entries(&ONLINE), friends(&[11, 12, 13, 10]));
        assert_eq!(BarPlan::default().entries(&ONLINE), friends(&ONLINE));
    }

    #[test]
    fn a_tab_keeps_the_friends_it_holds_until_they_are_placed_too() {
        let closed = plan([Planned::Own(own(1, &[10, 11]))]);
        assert_eq!(closed.entries(&ONLINE), [vec![Entry::Own(1)], friends(&[12, 13])].concat());
        assert_eq!((closed.holder(10), closed.holder(12), closed.is_shown(10), closed.is_shown(12)), (Some(1), None, false, true));
        let open = plan([Planned::Own(own(1, &[10, 11])), Planned::Friend(10), Planned::Friend(11)]);
        assert_eq!(open.entries(&ONLINE), [vec![Entry::Own(1)], friends(&ONLINE)].concat());
        assert_eq!((open.holder(10), open.is_shown(10)), (Some(1), true));
    }

    #[test]
    fn a_tab_with_the_rest_holds_only_who_is_nowhere_else() {
        let rest = || Planned::Own(OwnTab { holds_the_rest: true, ..own(2, &[]) });
        let closed = plan([Planned::Friend(13), Planned::Own(own(1, &[10])), rest()]);
        assert_eq!(closed.entries(&ONLINE), [Entry::Friend(13), Entry::Own(1), Entry::Own(2)]);
        assert_eq!([10, 11, 13].map(|friend| closed.holder(friend)), [Some(1), Some(2), None]);
        assert!(closed.holds_friends(2) && !closed.is_shown(11));
        let open = plan([rest(), Planned::Rest]);
        assert_eq!(open.entries(&[10, 11]), [Entry::Own(2), Entry::Friend(10), Entry::Friend(11)]);
        assert!(open.is_shown(10) && open.holder(10) == Some(2));
    }

    #[test]
    fn too_many_tabs_a_repeated_number_and_a_long_name_are_cut() {
        let long = OwnTab { name: "ñ".repeat(60), ..own(0, &[]) };
        let many = plan([long, own(0, &[])].into_iter().chain((1..100).map(|id| own(id, &[]))).map(Planned::Own));
        assert_eq!(many.entries(&[]).len(), MOST_OWN);
        assert_eq!(many.own(0).map(|(tab, _)| tab.name.chars().count()), Some(LONGEST_NAME));
    }

    #[test]
    fn the_paint_of_the_rest_is_for_each_of_them() {
        let paint = |color| TabPaint { color: Some(color), frame: None };
        let plan = BarPlan::new(vec![(Planned::Friend(10), paint(1)), (Planned::Rest, paint(2)), (Planned::Own(own(5, &[])), paint(3))]);
        let color = |entry| plan.paint(entry).color;
        assert_eq!((color(Entry::Friend(10)), color(Entry::Friend(11)), color(Entry::Own(5))), (Some(1), Some(2), Some(3)));
    }

    #[test]
    fn the_last_plugin_that_arranges_it_is_seen_and_the_others_come_back() {
        let (mut plans, tab) = (FriendBarPlans::default(), |id| plan([Planned::Own(own(id, &[]))]));
        let shown = |plans: &FriendBarPlans| plans.shown().map(|(owner, _)| owner.to_owned());
        plans.set("a", tab(1));
        plans.set("b", tab(2));
        plans.set("a", tab(3));
        assert_eq!(shown(&plans).as_deref(), Some("b"), "one that was there before does not come over the other");
        let revision = plans.revision();
        plans.set("b", tab(2));
        plans.forget("c");
        assert_eq!(plans.revision(), revision, "nothing has changed");
        plans.set("b", BarPlan::default());
        assert_eq!((shown(&plans).as_deref(), plans.revision()), (Some("a"), revision + 1));
        plans.forget("a");
        assert_eq!(shown(&plans), None);
    }
}

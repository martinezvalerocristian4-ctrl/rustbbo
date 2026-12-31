use proto::messages::{RoomUnit, UnitKind};
use ui::animation::Fading;

use super::blocked::DisplayName;
use super::{name, tag};
use crate::host::{Frame, State};
use crate::wired::effects::{EffectTarget, WiredEffects};

#[derive(Default)]
pub struct FriendNames {
    tags: Vec<(String, name::NameTag)>,
}

fn hidden_by_wired(effects: &WiredEffects, index: i32) -> bool {
    effects.look(EffectTarget::Unit(index)).is_some_and(|look| look.alpha_multiplier == 0.0)
}

impl FriendNames {
    fn follow(&mut self, unit: &RoomUnit) {
        let is_theirs = |tag: &name::NameTag| unit.kind == UnitKind::User && tag.user_id == unit.web_id;
        self.tags.retain_mut(|(_, tag)| {
            if is_theirs(tag) {
                tag.index = unit.index;
            }
            tag.index != unit.index || is_theirs(tag)
        });
    }

    fn is_for(&self, state: &State, unit: &RoomUnit) -> bool {
        unit.kind == UnitKind::User
            && !state.social.is_blocked(unit.web_id)
            && state.friends.values().any(|friend| friend.name == unit.name)
            && !self.tags.iter().any(|(name, _)| *name == unit.name)
            && !hidden_by_wired(&state.wired_effects, unit.index)
    }

    pub fn arrived(&mut self, state: &mut State, units: &[RoomUnit], now_ms: f64) {
        for unit in units {
            self.follow(unit);
            if !self.is_for(state, unit) {
                continue;
            }
            let relationship = tag::relationship(state, UnitKind::User, unit.web_id);
            let shown =
                name::Shown { index: unit.index, user_id: unit.web_id, name: DisplayName::plain(&unit.name), kind: UnitKind::User, fading: Fading::Fades, relationship };
            if let Some(shown) = tag::build(state, shown, now_ms) {
                self.tags.push((unit.name.clone(), shown.friend()));
            }
        }
    }

    pub fn left(&mut self, index: i32) {
        if let Some(at) = self.tags.iter().position(|(_, t)| t.index == index) {
            self.tags.remove(at);
        }
    }

    pub fn menu_opened(&mut self, user_id: i32) {
        if let Some(at) = self.tags.iter().position(|(_, t)| t.user_id == user_id) {
            self.tags.remove(at);
        }
    }

    pub fn clear(&mut self) {
        self.tags.clear();
    }

    pub fn draw(&mut self, state: &mut State, frame: &mut Frame, now_ms: f64) {
        self.tags.retain_mut(|(_, t)| {
            if hidden_by_wired(&state.wired_effects, t.index) {
                return false;
            }
            if state.dressing.hides_friend_name(t.index) {
                return t.blend(now_ms) > 0.0;
            }
            tag::paint(t, state, frame, now_ms)
        });
    }

    #[cfg(test)]
    fn names(&self) -> Vec<&str> {
        self.tags.iter().map(|(n, _)| n.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use crate::host::Settings;
    use crate::modules::game_avatar::tests::standing_unit;
    use crate::scene::dressing::Visibility;
    use crate::wired::effects::Change;
    use proto::messages::{Friend, WiredTransparency};
    use ui::layout::Node;

    fn tag(index: i32, user_id: i32) -> name::NameTag {
        let shown = name::Shown { index, user_id, name: DisplayName::plain(""), kind: UnitKind::User, fading: Fading::Fades, relationship: 0 };
        name::NameTag::new(&Node::default(), shown, 0.0).friend()
    }

    fn names() -> FriendNames {
        FriendNames { tags: vec![("Ana".into(), tag(1, 10)), ("Leo".into(), tag(2, 20))] }
    }

    #[test]
    fn only_full_wired_transparency_removes_a_friend_name() {
        let mut engine = Engine::new(Settings::default(), |_| {});
        let state = &mut engine.state;
        let mut names = names();
        let mut frame = Frame::default();
        for index in [1, 2] {
            state.dressing.units.entry(index).or_default().friend_name = Visibility::Hidden;
        }
        for (transparency, expected) in [(99, &["Ana", "Leo"][..]), (100, &["Leo"][..]), (0, &["Leo"][..])] {
            let change = Change::Transparency(WiredTransparency { transparency, allow_click_through: false, easing: 0 });
            state.wired_effects.apply(EffectTarget::Unit(1), change, true, true, 0);
            names.draw(state, &mut frame, 0.0);
            assert_eq!(names.names(), expected);
        }
    }

    fn unit(index: i32, web_id: i32, kind: UnitKind) -> RoomUnit {
        let info = standing_unit().info;
        RoomUnit { index, web_id, kind, name: "Ana".into(), ..info }
    }

    #[test]
    fn a_name_follows_its_player_to_another_index() {
        let mut names = names();
        names.follow(&unit(5, 10, UnitKind::User));
        assert_eq!(names.tags[0].1.index, 5);
        names.left(1);
        assert_eq!(names.names(), ["Ana", "Leo"]);
        names.left(5);
        assert_eq!(names.names(), ["Leo"]);
    }

    #[test]
    fn a_name_is_never_left_over_somebody_else() {
        for newcomer in [unit(1, 99, UnitKind::User), unit(1, 10, UnitKind::Bot), unit(1, 10, UnitKind::Pet)] {
            let mut names = names();
            names.follow(&newcomer);
            assert_eq!(names.names(), ["Leo"], "{:?}", newcomer.kind);
        }
    }

    #[test]
    fn only_a_player_gets_the_name_of_a_friend() {
        let mut engine = Engine::new(Settings::default(), |_| {});
        engine.state.friends.insert(10, Friend { id: 10, name: "Ana".into(), ..Friend::default() });
        let gets_it = |names: &FriendNames, kind| names.is_for(&engine.state, &unit(4, 10, kind));
        let kinds = [UnitKind::User, UnitKind::Pet, UnitKind::Bot, UnitKind::RentableBot];
        assert_eq!(kinds.map(|kind| gets_it(&FriendNames::default(), kind)), [true, false, false, false]);
        assert!(!gets_it(&names(), UnitKind::User), "it has one already");
    }

    #[test]
    fn a_friend_leaving_takes_its_name_away() {
        let mut names = names();
        names.left(1);
        assert_eq!(names.names(), ["Leo"]);
    }

    #[test]
    fn opening_a_friends_menu_replaces_its_name() {
        let mut names = names();
        names.menu_opened(20);
        assert_eq!(names.names(), ["Ana"]);
    }
}

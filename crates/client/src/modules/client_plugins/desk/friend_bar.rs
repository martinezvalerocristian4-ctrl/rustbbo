use plugins::api::{BarTab, FriendBarHost};

use super::{Desk, Wish};

impl FriendBarHost for Desk<'_, '_> {
    fn set_tabs(&mut self, tabs: &[BarTab]) {
        self.wishes.push(Wish::FriendBar(tabs.to_vec()));
    }
}

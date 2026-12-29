use plugins::api::{FriendBarHost, FriendFolder};
use plugins::ui::Image;

use super::{Desk, Wish};
use crate::modules::client_plugins::friend_bar::FriendBarChange;

impl FriendBarHost for Desk<'_, '_> {
    fn set_folders(&mut self, folders: &[FriendFolder]) {
        self.wishes.push(Wish::FriendBar(FriendBarChange::Folders(folders.to_vec())));
    }

    fn set_folder_button(&mut self, icon: Option<Image>, tip: &str) {
        self.wishes.push(Wish::FriendBar(FriendBarChange::Button { icon, tip: tip.to_owned() }));
    }
}

use serde::{Deserialize, Serialize};

use crate::color::Color;
use crate::ui::Image;

/// A folder of the friend bar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FriendFolder {
    /// The number you give it. The events say it, and each folder has its own: a second one with the same number is left out.
    pub id: u32,
    /// Its name, up to 40 letters. About 10 fit in its tab.
    pub name: String,
    /// The colour of its tab.
    pub color: Color,
    /// A picture of the plugin, drawn at 24 by 24: `Some(image!("star.png"))`.
    pub icon: Option<Image>,
    /// The account numbers of the friends it holds. A friend that is in two goes in the first one.
    pub friends: Vec<i32>,
    /// Whether its friends are in the bar, next to it. A closed one shows the news of the first of its friends that has some.
    pub is_open: bool,
    /// Whether it also holds the friends that are in no other folder.
    pub has_the_rest: bool,
}

impl Default for FriendFolder {
    fn default() -> Self {
        Self { id: 0, name: String::new(), color: Color::GREY, icon: None, friends: Vec::new(), is_open: false, has_the_rest: false }
    }
}

/// The bar with your friends, at the bottom. Everything goes back to how it was when the plugin stops.
#[plugin_macros::calls(FriendBar)]
pub trait FriendBarHost {
    /// Puts the friends of the bar in folders, 12 at most. Call it again whenever one of them changes. With none, the bar is
    /// as always.
    ///
    /// The friends that are in no folder go after them. When two plugins have folders, the bar shows those of the plugin that
    /// added them last, and the others come back when it takes them away.
    #[needs(Friends)]
    fn set_folders(&mut self, folders: &[FriendFolder]);

    /// Adds a button to the card of each friend of the bar, with a picture of the plugin drawn at 25 by 25 and a tip. It opens the
    /// list of your folders, without the one that has the rest, and what the player chooses arrives at the event
    /// `friend_folder_chosen`. `None` takes it away.
    #[needs(Friends)]
    fn set_folder_button(&mut self, icon: Option<Image>, tip: &str);
}

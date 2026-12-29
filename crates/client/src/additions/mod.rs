mod friend_bar;
mod icons;
mod menu;
mod pictures;
mod stand;
mod views;

pub use self::friend_bar::{BarPlan, Entry, FriendBarPlans, OwnTab, Planned, TabIcon, TabPaint};
pub use self::icons::{ToolbarAddition, ToolbarAdditions};
pub use self::menu::{FriendMenu, MenuAdditions, MenuEntry, MenuOwner, WantedEntries, menu_label};
pub use self::pictures::{FITS_WHOLE, PLUGINS_BUTTON_ICON, PLUGINS_ICON, adopt_pictures, picture};
pub use self::stand::{ShownProfile, Stand, StandRoom};
pub use self::views::{AddedTab, AddedTabs, Bitmap, touched};

pub const PLUGINS_LINK: &str = "plugins/open";
pub const CATALOGUE_LINK: &str = "plugins/catalogue";

#[derive(Default)]
pub struct Additions {
    pub toolbar: ToolbarAdditions,
    pub menu: MenuAdditions,
    pub friend_menu: MenuAdditions,
    pub friend_card: MenuAdditions,
    pub friend_bar: FriendBarPlans,
    pub settings: AddedTabs,
    pub stand: StandRoom,
    pub profile: Option<ShownProfile>,
    pub bar: ui::window::Look,
    pub is_for_developers: bool,
    pub plugins_title: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AdditionUse {
    Icon(u32),
    MenuChanged(MenuOwner),
    MenuEntry(usize),
    FriendMenuAsked(FriendMenu),
    FriendEntry(usize),
    FriendCardAsked(i32),
    FriendCardEntry(usize),
    FriendBarClicked(u32),
    TabTurned,
    Pressed { name: String, at: ui::skin::Rect, x: i32 },
    Clicked { name: String, at: ui::skin::Rect },
}

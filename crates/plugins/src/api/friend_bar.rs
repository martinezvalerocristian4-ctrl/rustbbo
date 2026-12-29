use serde::{Deserialize, Serialize};

use crate::color::Color;
use crate::ui::Image;

/// How a tab of the friend bar is painted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabPaint {
    /// Its colour, or its own.
    pub color: Option<Color>,
    /// The colour of the frame round it. The tabs together with the same one share it.
    pub frame: Option<Color>,
}

/// A tab that a plugin adds to the friend bar.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnTab {
    /// The number you give it, which the event says.
    pub id: u32,
    /// What is written on it.
    pub name: String,
    /// What is read with the pointer over it, or its name.
    pub tip: String,
    /// Its picture.
    pub icon: Option<Image>,
    /// The number at its end.
    pub number: Option<u32>,
    /// The account numbers of the friends it holds.
    pub held: Vec<i32>,
    /// Whether it holds the friends that are nowhere else.
    pub holds_the_rest: bool,
}

/// A tab of the friend bar, in its place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BarTab {
    /// A friend, while they are online.
    Friend { id: i32, paint: TabPaint },
    /// The friends that are nowhere else, one after another.
    Rest { paint: TabPaint },
    /// One of the plugin.
    Own { tab: OwnTab, paint: TabPaint },
}

/// The friend bar while you arrange it: what comes first is more to the left.
#[derive(Debug, Default)]
pub struct BarPlan(Vec<BarTab>);

/// The tab of a friend, or those of the rest, just placed.
#[derive(Debug)]
pub struct PlacedTab<'p>(&'p mut BarTab);

/// A tab of yours, just added.
#[derive(Debug)]
pub struct AddedTab<'p>(&'p mut BarTab);

impl BarTab {
    fn paint(&mut self) -> &mut TabPaint {
        let (Self::Friend { paint, .. } | Self::Rest { paint } | Self::Own { paint, .. }) = self;
        paint
    }
}

impl BarPlan {
    fn put(&mut self, tab: BarTab) -> &mut BarTab {
        self.0.push(tab);
        let last = self.0.len() - 1;
        &mut self.0[last]
    }

    /// The tab of a friend, by their account number. It is only there while they are online.
    pub fn friend(&mut self, id: i32) -> PlacedTab<'_> {
        PlacedTab(self.put(BarTab::Friend { id, paint: TabPaint::default() }))
    }

    /// The friends that you place nowhere else and that no tab of yours holds. Without it, they go at the end.
    pub fn rest(&mut self) -> PlacedTab<'_> {
        PlacedTab(self.put(BarTab::Rest { paint: TabPaint::default() }))
    }

    /// A tab of yours with a name, about 10 letters. A click on it arrives at the event `friend_bar_clicked` with this number, and each
    /// tab has its own: a second one with the same is left out.
    pub fn tab(&mut self, id: u32, name: impl ToString) -> AddedTab<'_> {
        let tab = OwnTab { id, name: name.to_string(), ..OwnTab::default() };
        AddedTab(self.put(BarTab::Own { tab, paint: TabPaint::default() }))
    }
}

impl PlacedTab<'_> {
    /// Paints it with a colour.
    pub fn color(self, color: Color) -> Self {
        self.0.paint().color = Some(color);
        self
    }

    /// Puts a frame of a colour round it. The tabs together with the same one share it.
    pub fn frame(self, color: Color) -> Self {
        self.0.paint().frame = Some(color);
        self
    }
}

impl AddedTab<'_> {
    fn with(self, change: impl FnOnce(&mut OwnTab)) -> Self {
        if let BarTab::Own { tab, .. } = &mut *self.0 {
            change(tab);
        }
        self
    }

    /// Paints it with a colour.
    pub fn color(self, color: Color) -> Self {
        self.0.paint().color = Some(color);
        self
    }

    /// Puts a frame of a colour round it. The tabs together with the same one share it.
    pub fn frame(self, color: Color) -> Self {
        self.0.paint().frame = Some(color);
        self
    }

    /// A picture of the plugin, of 24 by 24 at most: `.icon(image!("star.png"))`. A larger one is shrunk.
    pub fn icon(self, icon: Image) -> Self {
        self.with(|tab| tab.icon = Some(icon))
    }

    /// A number at its end. A tab that holds friends says by itself how many of them are online.
    pub fn number(self, number: u32) -> Self {
        self.with(|tab| tab.number = Some(number))
    }

    /// What is read with the pointer over it, instead of its name.
    pub fn tip(self, tip: impl ToString) -> Self {
        self.with(|tab| tab.tip = tip.to_string())
    }

    /// The friends it holds, by their account numbers: they leave the bar, unless you place them too, and their news are seen on it.
    pub fn holding(self, friends: &[i32]) -> Self {
        self.with(|tab| tab.held = friends.to_vec())
    }

    /// It holds the friends that you place nowhere else and that no other tab holds.
    pub fn holding_the_rest(self) -> Self {
        self.with(|tab| tab.holds_the_rest = true)
    }
}

/// The bar with your friends, at the bottom. Everything goes back to how it was when the plugin stops.
#[plugin_macros::calls(FriendBar)]
pub trait FriendBarHost {
    /// What `FriendBar.arrange(…)` does, with the tabs already made.
    #[needs(Friends)]
    fn set_tabs(&mut self, tabs: &[BarTab]);
}

impl FriendBar {
    /// Decides which tabs the bar has and in which order: `FriendBar.arrange(|bar| { bar.friend(best); bar.rest(); });`.
    ///
    /// Call it again when something changes. With nothing inside, the bar is as always. No friend is lost: those you do not place and
    /// no tab holds go at the end. When two plugins arrange it, the one that did it last is seen, and the other one comes back when
    /// it stops.
    #[track_caller]
    pub fn arrange(&self, plan: impl FnOnce(&mut BarPlan)) {
        let mut bar = BarPlan::default();
        plan(&mut bar);
        self.set_tabs(&bar.0);
    }
}

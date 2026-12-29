use serde::{Deserialize, Serialize};

use super::Icon;
use super::widget::{Change, Image, Kind, SlotLook, SlotPicture, Widget};
use crate::belongings::Carried;
use crate::color::Color;
use crate::objects::Look;
use crate::room::FurniLook;

/// What the player did with a slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum SlotTouch {
    /// They clicked it.
    Clicked,
    /// They clicked it with the right button.
    ClickedRight,
    /// They left on it what went with the pointer: a furni, a bot or a pet.
    Dropped(Carried),
    /// They dragged to it another slot of the same view, with this number.
    Moved(u32),
    /// They dragged it out of the view and still hold the button. What you take with the pointer now, as with
    /// `Inventory.find("throne").place()`, is placed where they release it.
    PulledOut,
}

/// A square that has just been drawn: what it shows, and what the player did with it.
#[derive(Debug)]
pub struct Slot<'u> {
    widget: &'u mut Widget,
    touch: Option<SlotTouch>,
}

impl<'u> Slot<'u> {
    pub(super) fn new(widget: &'u mut Widget, change: Option<Change>) -> Self {
        let touch = if let Some(Change::Slot(touch)) = change { Some(touch) } else { None };
        Self { widget, touch }
    }

    fn with(self, change: impl FnOnce(&mut SlotLook)) -> Self {
        if let Kind::Slot(look) = &mut self.widget.kind {
            change(look);
        }
        self
    }

    /// Shows the icon of a furni, by its class.
    pub fn furni(self, class: impl ToString) -> Self {
        self.with(|look| look.picture = Some(SlotPicture::Furni(class.to_string())))
    }

    /// The colour of the furni it shows, for the blocks of the Builders Club.
    pub fn color(self, color: impl Into<Option<Color>>) -> Self {
        self.with(|look| look.color = color.into())
    }

    /// Shows a furni small, as it is in the room, turned, with a state and painted as its `FurniLook` says.
    pub fn furni_view(self, class: impl ToString, view: FurniLook) -> Self {
        self.with(|look| look.picture = Some(SlotPicture::FurniView(class.to_string(), view)))
    }

    /// Shows a picture of the plugin, of up to 34 by 34.
    pub fn image(self, image: Image) -> Self {
        self.with(|look| look.picture = Some(SlotPicture::Image(image)))
    }

    /// Shows an icon, or nothing, such as the one the player chose with `ui.icon`.
    pub fn icon(self, icon: impl Into<Option<Icon>>) -> Self {
        self.with(|look| look.picture = icon.into().map(SlotPicture::from))
    }

    /// Shows a badge, by its code.
    pub fn badge(self, code: impl ToString) -> Self {
        self.with(|look| look.picture = Some(SlotPicture::Badge(code.to_string())))
    }

    /// Shows the head of somebody.
    pub fn head(self, look: &Look) -> Self {
        self.with(|slot| slot.picture = Some(SlotPicture::Head(look.figure.clone())))
    }

    /// A very short text in the corner above, such as the key that uses it.
    pub fn label(self, text: impl ToString) -> Self {
        self.with(|look| look.label = text.to_string())
    }

    /// How many there are of it, in the corner below. With 0 it looks grey.
    pub fn count(self, count: u32) -> Self {
        self.with(|look| look.count = Some(count))
    }

    /// A small picture of the plugin in the corner below, in the place of how many there are.
    pub fn mark(self, image: Image) -> Self {
        self.with(|look| look.mark = Some(image))
    }

    /// Lights it up, for the one that is in use.
    pub fn active(self, is_active: bool) -> Self {
        self.with(|look| look.is_active = is_active)
    }

    /// Shows this text while the mouse is over it.
    pub fn tip(self, text: impl ToString) -> Self {
        self.widget.tip = text.to_string();
        self
    }

    /// What the player has just done with it.
    pub fn touched(self) -> Option<SlotTouch> {
        self.touch
    }
}

use serde::{Deserialize, Serialize};

use super::widget::{Kind, SlotPicture};
use super::{Image, Response, SlotTouch, Ui};

const IN_A_ROW: u32 = 5;

/// A small picture of something: an image of yours, a furni or a badge. A field with an `Option<Icon>` is saved as any other, and the
/// player chooses it with `ui.icon("Icon", &mut self.icon, &[image!("star.png")])`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Icon {
    /// An image of the plugin.
    Image(Image),
    /// The icon of a furni, by its code: `Icon::furni("throne")`.
    Furni(String),
    /// A badge, by its code: `Icon::badge("ACH_Login1")`.
    Badge(String),
}

impl Icon {
    /// The icon of a furni, by its code.
    pub fn furni(code: impl ToString) -> Self {
        Self::Furni(code.to_string())
    }

    /// A badge, by its code.
    pub fn badge(code: impl ToString) -> Self {
        Self::Badge(code.to_string())
    }
}

impl From<Image> for Icon {
    fn from(image: Image) -> Self {
        Self::Image(image)
    }
}

impl From<Image> for Option<Icon> {
    fn from(image: Image) -> Self {
        Some(Icon::Image(image))
    }
}

impl From<Icon> for SlotPicture {
    fn from(icon: Icon) -> Self {
        match icon {
            Icon::Image(image) => Self::Image(image),
            Icon::Furni(code) => Self::Furni(code),
            Icon::Badge(code) => Self::Badge(code),
        }
    }
}

impl Ui<'_> {
    /// An icon the player chooses, or none: `ui.icon("Icon", &mut self.icon, &[image!("star.png"), image!("heart.png")])`. The
    /// first square is for none, and for any furni that they drag to it.
    pub fn icon<T: Clone + Into<Icon>>(&mut self, label: impl ToString, value: &mut Option<Icon>, icons: &[T]) -> Response<'_> {
        let (id, _) = self.touched();
        let icons: Vec<Icon> = icons.iter().cloned().map(Into::into).collect();
        let before = value.clone();
        let of_the_player = before.clone().filter(|icon| !icons.contains(icon));
        let inside = self.inside(|ui| {
            ui.text(label);
            ui.grid(IN_A_ROW, |ui| {
                let is_first = before.is_none() || of_the_player.is_some();
                match ui.slot(0).icon(of_the_player).active(is_first).touched() {
                    Some(SlotTouch::Clicked) => *value = None,
                    Some(SlotTouch::Dropped(carried)) => *value = carried.class().map(|class| Icon::furni(&class.code)).or(value.take()),
                    _ => {}
                }
                for (number, icon) in (1..).zip(icons) {
                    let is_chosen = before.as_ref() == Some(&icon);
                    if ui.slot(number).icon(icon.clone()).active(is_chosen).touched() == Some(SlotTouch::Clicked) {
                        *value = Some(icon);
                    }
                }
            });
        });
        self.put(id, Kind::Column(inside), *value != before)
    }
}

use ui::layout::Node;
use ui::skin::{Rect, State};

use super::pictures::picture;
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::windows::text_within;

const ENTRY: &str = "addition_";
const BUTTON: &str = "button";
const LABEL: &str = "label";
const LABEL_STYLE: &str = "u_regular";
const LABEL_SIZE: &str = "11";
const LABEL_ROOM: i32 = 92;
const ICON: Rect = Rect { x: 5, y: 9, w: 16, h: 16 };
const ICON_ROOM: i32 = 18;
const ICONS: [&str; 2] = ["icon", "icon_vip"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuOwner {
    Unit(i32),
    Furni(i32),
    Friend(i32),
    FriendCard(i32),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuEntry {
    pub label: String,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WantedEntries {
    All,
    WithIcon,
    WithoutIcon,
}

impl WantedEntries {
    pub fn has(self, has_icon: bool) -> bool {
        match self {
            Self::All => true,
            Self::WithIcon => has_icon,
            Self::WithoutIcon => !has_icon,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FriendMenu {
    pub friend: i32,
    pub beside: Rect,
    pub entries: WantedEntries,
}

#[derive(Debug, Default)]
pub struct MenuAdditions {
    owner: Option<MenuOwner>,
    entries: Vec<MenuEntry>,
}

fn is_plain(item: &Node) -> bool {
    let button = item.children.iter().find(|child| &*child.name == BUTTON);
    button.is_some_and(|button| button.children.iter().any(|child| &*child.name == LABEL)) && !item.name.starts_with(ENTRY)
}

fn is_underlined(item: &Node) -> bool {
    item.find(LABEL).is_some_and(|label| label.var("underline") == Some("true"))
}

fn give_icon(button: &mut Node, icon: &str) {
    if let Some(label) = button.children.iter_mut().find(|part| &*part.name == LABEL) {
        (label.rect.x, label.rect.w) = (label.rect.x + ICON_ROOM, label.rect.w - ICON_ROOM);
    }
    button.children.push(picture(icon, ICON));
}

pub fn menu_label(ui: &UiContent, text: &mut TextCache, label: String) -> String {
    label_within(ui, text, label, LABEL_ROOM)
}

fn label_within(ui: &UiContent, text: &mut TextCache, label: String, room: i32) -> String {
    let mut node = Node { kind: "text".into(), caption: label, ..Node::default() };
    node.vars.insert("text_style".into(), LABEL_STYLE.into());
    node.vars.insert("font_size".into(), LABEL_SIZE.into());
    text_within(ui, text, &node, room)
}

impl MenuEntry {
    pub fn cut(self, ui: &UiContent, text: &mut TextCache) -> Self {
        let room = if self.icon.is_some() { LABEL_ROOM - ICON_ROOM } else { LABEL_ROOM };
        Self { label: label_within(ui, text, self.label, room), ..self }
    }
}

impl MenuAdditions {
    pub fn set(&mut self, owner: MenuOwner, entries: Vec<MenuEntry>) {
        (self.owner, self.entries) = (Some(owner), entries);
    }

    pub fn clear(&mut self) -> Option<MenuOwner> {
        std::mem::take(self).owner
    }

    pub fn entries(&self, owner: MenuOwner) -> &[MenuEntry] {
        if self.owner == Some(owner) { &self.entries } else { &[] }
    }

    pub fn write(&self, owner: MenuOwner, list: &mut Node) {
        Self::remove(list);
        let plain = || list.children.iter().filter(|item| is_plain(item));
        let Some(template) = plain().find(|item| !is_underlined(item)).or_else(|| plain().next()).cloned() else { return };
        for (index, entry) in self.entries(owner).iter().enumerate() {
            let mut item = template.clone();
            item.name = format!("{ENTRY}{index}").into();
            item.visible = true;
            if let Some(button) = item.children.iter_mut().find(|child| &*child.name == BUTTON) {
                button.state = State::Default;
                for part in &mut button.children {
                    if &*part.name == LABEL {
                        part.caption.clone_from(&entry.label);
                    } else if ICONS.contains(&&*part.name) {
                        part.visible = false;
                    }
                }
                if let Some(icon) = &entry.icon {
                    give_icon(button, icon);
                }
            }
            list.children.insert(index, item);
        }
    }

    pub fn remove(list: &mut Node) {
        list.children.retain(|item| !item.name.starts_with(ENTRY));
    }

    pub fn entry(button: &str) -> Option<usize> {
        button.strip_prefix(ENTRY)?.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str) -> Node {
        let label = Node { name: LABEL.into(), caption: "Trade".into(), ..Node::default() };
        let button = Node { name: BUTTON.into(), state: State::Disabled, children: vec![label], ..Node::default() };
        Node { name: name.into(), visible: false, children: vec![button], ..Node::default() }
    }

    #[test]
    fn entries_look_like_the_others_and_only_appear_in_their_menu() {
        let mut list = Node { children: vec![item("trade")], ..Node::default() };
        let mut additions = MenuAdditions::default();
        let entry = |label: &str, icon: Option<&str>| MenuEntry { label: label.into(), icon: icon.map(str::to_owned) };
        additions.set(MenuOwner::Unit(3), vec![entry("Copy the look", None), entry("Hide", Some("hide.png"))]);
        for _ in 0..2 {
            additions.write(MenuOwner::Unit(3), &mut list);
            assert_eq!(list.children.len(), 3);
        }
        let first = &list.children[0];
        assert_eq!((MenuAdditions::entry(&first.name), first.visible, first.children[0].state), (Some(0), true, State::Default));
        assert_eq!(first.children[0].children[0].caption, "Copy the look");
        let pictures =
            |item: &Node| item.children[0].children.iter().filter_map(|part| part.image().map(str::to_owned)).collect::<Vec<_>>();
        assert_eq!((pictures(first), pictures(&list.children[1])), (vec![], vec!["hide.png".to_owned()]));
        additions.write(MenuOwner::Unit(4), &mut list);
        assert_eq!((list.children.len(), MenuAdditions::entry("trade")), (1, None));
    }
}

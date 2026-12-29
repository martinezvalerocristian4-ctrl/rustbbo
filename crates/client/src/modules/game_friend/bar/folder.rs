use render::{DrawList, Quad, TexRect};
use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::param::{INPUT_PROCESSOR, PARENT_CONTEXT};
use ui::skin::Rect;
use ui::window::Window;

use super::strip::{BarFriend, TAB_HEIGHT, Tab};
use crate::additions::{FolderSet, FriendFolder};

pub const BUTTON: &str = "btn_folder";
const CHOICE: &str = "choice_";
const TICK: &str = "icon_checkmark_small";
const CHOICE_SIZE: (i32, i32) = (121, 25);
const GAP: i32 = 14;
const BUTTON_AT: (i32, i32) = (87, 4);
const BUTTON_SIDE: i32 = 25;
const MARK: Rect = Rect { x: 104, y: 7, w: 13, h: 11 };
const ICON: Rect = Rect { x: 13, y: 21, w: 24, h: 24 };
const NAME_WIDTH: i32 = 62;
const COUNT_END: i32 = 119;
const DIGIT: i32 = 7;
const FRAME: (f32, f32) = (2.0, 3.0);
const DARK: u32 = 40;
const LIGHT: u32 = 60;

fn mixed(color: u32, with: u32, percent: u32) -> u32 {
    let part = |shift: u32| ((color >> shift & 0xFF) * (100 - percent) + (with >> shift & 0xFF) * percent) / 100;
    part(16) << 16 | part(8) << 8 | part(0)
}

pub fn colors(folder: &FriendFolder) -> (u32, u32) {
    (folder.color, mixed(folder.color, 0xFF_FFFF, 30))
}

fn within<'a>(friends: &'a [BarFriend], folders: &'a FolderSet, id: Option<u32>) -> impl Iterator<Item = &'a BarFriend> {
    friends.iter().filter(move |friend| folders.holder(friend.id).map(|folder| folder.id) == id)
}

pub fn entries(friends: &[BarFriend], folders: &FolderSet) -> Vec<Tab> {
    let mut entries = Vec::new();
    for folder in folders.all() {
        entries.push(Tab::Folder(folder.id));
        if folder.is_open {
            entries.extend(within(friends, folders, Some(folder.id)).map(|friend| Tab::Friend(friend.id)));
        }
    }
    entries.extend(within(friends, folders, None).map(|friend| Tab::Friend(friend.id)));
    entries
}

pub fn tab(template: &Node, id: u32, friends: &[BarFriend], folders: &FolderSet) -> Node {
    let mut node = template.clone();
    let Some(folder) = folders.named(id) else { return node };
    node.name = Tab::Folder(id).node_name().into();
    (node.rect.x, node.rect.y) = (0, 0);
    node.color = Some(folder.color);
    for pointed in ["header", "region_profile"] {
        if let Some(part) = node.find_mut(pointed) {
            part.vars.insert(TOOL_TIP_CAPTION.into(), folder.name.as_str().into());
        }
    }
    if let Some(bubble) = node.find_mut("bubble") {
        bubble.visible = false;
    }
    if let Some(picture) = node.find_mut("canvas") {
        picture.name = "picture".into();
        picture.kind = "static_bitmap".into();
        picture.rect = ICON;
        picture.visible = folder.icon.is_some();
        picture.set_image(folder.icon.as_deref().unwrap_or_default());
    }
    let count = within(friends, folders, Some(id)).count().to_string();
    if let Some(header) = node.find_mut("header")
        && let Some(name) = header.children.iter_mut().find(|child| &*child.name == "name")
    {
        name.caption = folder.name.clone();
        let mut number = name.clone();
        name.rect.w = NAME_WIDTH;
        number.name = "count".into();
        number.rect.w = count.len() as i32 * DIGIT + 4;
        number.rect.x = COUNT_END - number.rect.w;
        number.caption = count;
        header.children.push(number);
    }
    let news = within(friends, folders, Some(id)).map(|friend| friend.activities.icons()).find(|icons| !icons.is_empty());
    if let Some(icons) = node.find_mut("icons") {
        icons.children = news.filter(|_| !folder.is_open).unwrap_or_default();
    }
    node
}

fn picture(asset: &str, rect: Rect) -> Node {
    let mut node = Node { kind: "static_bitmap".into(), rect, params: PARENT_CONTEXT, ..Node::default() };
    node.set_image(asset);
    node
}

pub fn picked(path: &[String]) -> Option<u32> {
    path.iter().find_map(|name| name.strip_prefix(CHOICE)?.parse().ok())
}

pub fn add_button(controls: &mut Node, folders: &FolderSet) {
    let Some(added) = folders.button() else { return };
    let rect = Rect::new(BUTTON_AT.0, 0, BUTTON_SIDE, BUTTON_SIDE);
    let icon = picture(&added.icon, Rect::new(0, 0, BUTTON_SIDE, BUTTON_SIDE));
    let params = INPUT_PROCESSOR | PARENT_CONTEXT;
    let mut button = Node { kind: "region".into(), name: BUTTON.into(), rect, params, children: vec![icon], ..Node::default() };
    button.vars.insert(TOOL_TIP_CAPTION.into(), added.tip.as_str().into());
    controls.children.push(button);
    (controls.rect.x, controls.rect.w) = (BUTTON_AT.1, BUTTON_AT.0 + BUTTON_SIDE);
}

pub fn add_choices(pieces: &mut Node, friend: i32, folders: &FolderSet) {
    let Some(label) = pieces.find("header").and_then(|header| header.find("name")).cloned() else { return };
    let holder = folders.holder(friend).map(|folder| folder.id);
    let mut rows: Vec<Node> = Vec::new();
    for folder in folders.choices() {
        let mut name = label.clone();
        name.caption = folder.name.clone();
        name.rect = Rect::new(29, 4, MARK.x - 31, 18);
        let mut children = vec![name];
        children.extend(folder.icon.as_deref().map(|icon| picture(icon, Rect::new(2, 0, 24, 24))));
        if holder == Some(folder.id) {
            children.push(picture(TICK, MARK));
        }
        let rect = Rect::new(0, 0, CHOICE_SIZE.0, CHOICE_SIZE.1);
        let back = Node { rect, params: PARENT_CONTEXT, background: true, color: Some(folder.color), children, ..Node::default() };
        let rect = Rect::new(0, 0, CHOICE_SIZE.0, CHOICE_SIZE.1 + 1);
        let (name, params) = (format!("{CHOICE}{}", folder.id).into(), INPUT_PROCESSOR | PARENT_CONTEXT);
        rows.push(Node { kind: "region".into(), name, rect, params, children: vec![back], ..Node::default() });
    }
    rows.push(Node { rect: Rect::new(0, 0, CHOICE_SIZE.0, GAP), params: PARENT_CONTEXT, ..Node::default() });
    pieces.children.splice(0..0, rows);
}

pub fn runs<'a>(tabs: &[Tab], folders: &'a FolderSet) -> Vec<(&'a FriendFolder, Tab, Tab)> {
    let mut runs: Vec<(&FriendFolder, Tab, Tab)> = Vec::new();
    for &tab in tabs {
        let holder = match tab {
            Tab::Folder(id) => folders.named(id),
            Tab::Friend(id) => folders.holder(id),
            Tab::Find(_) => None,
        };
        let Some(folder) = holder.filter(|folder| folder.is_open) else { continue };
        match runs.last_mut().filter(|(last, ..)| last.id == folder.id) {
            Some((.., end)) => *end = tab,
            None => runs.push((folder, tab, tab)),
        }
    }
    runs
}

pub fn frames(window: &Window, tabs: &[Tab], folders: &FolderSet, white: TexRect, out: &mut DrawList) {
    for (folder, first, last) in runs(tabs, folders) {
        let (Some(first), Some(last)) = (window.rect_of(&first.node_name()), window.rect_of(&last.node_name())) else { continue };
        let (x, y) = (first.x as f32 - FRAME.0, (first.y + first.h - TAB_HEIGHT) as f32 - FRAME.1);
        let (w, h) = ((last.x + last.w - first.x) as f32 + 2.0 * FRAME.0, TAB_HEIGHT as f32 + 2.0 * FRAME.1);
        let mut block = |x: f32, y: f32, w: f32, h: f32, color| out.push(Quad::sprite(white, x, y, false).scaled(w, h).tint(color, 255));
        let (edge, inside) = (mixed(folder.color, 0xFF_FFFF, LIGHT), mixed(folder.color, 0, DARK));
        block(x + 1.0, y, w - 2.0, h, edge);
        block(x, y + 1.0, w, h - 2.0, edge);
        block(x + 1.0, y + 1.0, w - 2.0, h - 2.0, inside);
    }
}

#[cfg(test)]
mod tests {
    use super::super::activity::Activities;
    use super::*;
    use crate::additions::{FolderButton, FolderChange};

    fn friend(id: i32) -> BarFriend {
        BarFriend {
            id,
            name: String::new(),
            real_name: String::new(),
            allow_follow: true,
            figure: Vec::new(),
            activities: Activities::default(),
        }
    }

    fn set_of(folders: Vec<FriendFolder>) -> FolderSet {
        let mut set = FolderSet::default();
        set.change(FolderChange::Folders(folders));
        set.change(FolderChange::Button(Some(FolderButton { icon: "put".into(), tip: "Put in a folder".into() })));
        set
    }

    fn made(has_the_rest: bool) -> Vec<FriendFolder> {
        let folder = |id, is_open, friends| FriendFolder { id, is_open, friends, color: 0x80_8080, ..FriendFolder::default() };
        vec![FriendFolder { has_the_rest, ..folder(1, false, vec![10, 11]) }, folder(2, true, vec![12, 99])]
    }

    fn folders() -> FolderSet {
        set_of(made(false))
    }

    #[test]
    fn a_closed_folder_hides_its_friends_and_an_open_one_holds_them() {
        let friends = [10, 11, 12, 13].map(friend);
        assert_eq!(entries(&friends, &folders()), [Tab::Folder(1), Tab::Folder(2), Tab::Friend(12), Tab::Friend(13)]);
        assert_eq!(entries(&friends, &set_of(made(true))), [Tab::Folder(1), Tab::Folder(2), Tab::Friend(12)]);
        assert_eq!(entries(&friends, &FolderSet::default()), [10, 11, 12, 13].map(Tab::Friend));
    }

    #[test]
    fn the_frame_goes_round_what_is_seen_of_an_open_folder() {
        let set = folders();
        let seen = |tabs: &[Tab]| runs(tabs, &set).into_iter().map(|(folder, first, last)| (folder.id, first, last)).collect::<Vec<_>>();
        assert_eq!(seen(&[Tab::Folder(1), Tab::Folder(2), Tab::Friend(12), Tab::Friend(13)]), [(2, Tab::Folder(2), Tab::Friend(12))]);
        assert_eq!(seen(&[Tab::Friend(12), Tab::Find(0)]), [(2, Tab::Friend(12), Tab::Friend(12))]);
        assert_eq!(seen(&[Tab::Folder(1), Tab::Friend(13)]), []);
    }

    #[test]
    fn a_folder_says_how_many_are_online() {
        let header = Node { name: "header".into(), children: vec![Node { name: "name".into(), ..Node::default() }], ..Node::default() };
        let node = tab(&Node { children: vec![header], ..Node::default() }, 1, &[10, 11, 12].map(friend), &folders());
        assert_eq!(node.find("count").map(|count| count.caption.as_str()), Some("2"));
        assert_eq!((mixed(0x00_FF00, 0, 50), mixed(0, 0xFF_FFFF, 100)), (0x00_7F00, 0xFF_FFFF));
    }

    #[test]
    fn the_choices_mark_where_the_friend_is_and_leave_the_rest_out() {
        let header = Node { name: "header".into(), children: vec![Node { name: "name".into(), ..Node::default() }], ..Node::default() };
        let rest = FriendFolder { id: 3, has_the_rest: true, ..FriendFolder::default() };
        let set = set_of(made(false).into_iter().chain([rest]).collect());
        let (mut pieces, mut controls) = (Node { children: vec![header], ..Node::default() }, Node::default());
        add_choices(&mut pieces, 12, &set);
        let marks = |id: u32| pieces.find(&format!("{CHOICE}{id}")).map(|row| row.children[0].children.len());
        assert_eq!((marks(1), marks(2), marks(3)), (Some(1), Some(2), None));
        assert_eq!((picked(&["x".into(), "choice_2".into()]), picked(&["name".into()])), (Some(2), None));
        add_button(&mut controls, &FolderSet::default());
        assert!(controls.find(BUTTON).is_none());
        add_button(&mut controls, &set);
        assert!(controls.find(BUTTON).is_some());
    }
}

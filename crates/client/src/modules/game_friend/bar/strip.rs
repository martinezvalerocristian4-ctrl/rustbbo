use assets::gamedata::Gamedata;
use avatar::figure::FigureEntry;
use render::{DrawList, TexRect};
use ui::layout::Node;
use ui::window::{Frame, Window};

use super::activity::{self, Activities};
use super::added;
use crate::additions::{BarPlan, Entry, MenuAdditions, MenuEntry, MenuOwner};
use crate::windows::lazy_list;

pub const TOOLS_WIDTH: i32 = 150;
const TAB_WIDTH: i32 = 127;
pub const TAB_HEIGHT: i32 = 36;
const TAB_SLACK: i32 = 16;
const MIN_TABS: usize = 3;
const BOTTOM_OFFSET: i32 = 1;
const FRIEND_COLOR: u32 = 0x9DBF5A;
const FRIEND_EXPOSED: u32 = 0xD3F794;
const FIND_COLOR: u32 = 0x7FC8DE;
const FIND_EXPOSED: u32 = 0x91E1F9;
const FIND_ICON: &str = "find_friends_icon_png";
const FIND_HIDDEN: [&str; 3] = ["text", "spacer", "button"];
const FIND_EXPANDED_HEIGHT: i32 = 164;
const CONTROLS_X: i32 = 30;
const NOTIFICATION_GAP: i32 = 3;
const FACEBOOK_ICON: &str = "fb_icon_small_png";
const LEFT_PAGE: &str = "button_left_page";
const RIGHT_PAGE: &str = "button_right_page";
const ROOT_ORDER: [&str; 5] = ["friendtools", LEFT_PAGE, "list", RIGHT_PAGE, "collapse_right"];

#[derive(Debug, Clone)]
pub struct BarFriend {
    pub id: i32,
    pub name: String,
    pub real_name: String,
    pub allow_follow: bool,
    pub figure: Vec<FigureEntry>,
    pub activities: Activities,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Friend(i32),
    Find(usize),
    Own(u32),
}

impl Tab {
    pub fn node_name(self) -> String {
        match self {
            Tab::Friend(id) => format!("friend_{id}"),
            Tab::Find(i) => format!("find_{i}"),
            Tab::Own(id) => format!("own_{id}"),
        }
    }

    pub fn face_slot(id: i32) -> String {
        format!("face_{id}")
    }

    pub fn entry(self) -> Option<Entry> {
        match self {
            Tab::Friend(id) => Some(Entry::Friend(id)),
            Tab::Own(id) => Some(Entry::Own(id)),
            Tab::Find(_) => None,
        }
    }

    fn colors(self, plan: &BarPlan) -> (u32, u32) {
        let color = self.entry().and_then(|entry| plan.paint(entry).color);
        match (self, color) {
            (_, Some(color)) => (color, added::lit(color)),
            (Tab::Friend(_) | Tab::Own(_), None) => (FRIEND_COLOR, FRIEND_EXPOSED),
            (Tab::Find(_), None) => (FIND_COLOR, FIND_EXPOSED),
        }
    }
}

impl From<Entry> for Tab {
    fn from(entry: Entry) -> Self {
        match entry {
            Entry::Friend(id) => Self::Friend(id),
            Entry::Own(id) => Self::Own(id),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Before,
    After,
}

pub struct Templates {
    pub bar: Node,
    pub friend: Node,
    pub find: Node,
    pub controls: Node,
    pub facebook: Node,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MessengerIcon {
    pub visible: bool,
    pub blink: Option<bool>,
}

pub struct FriendBar {
    pub window: Window,
    pub messenger: MessengerIcon,
    pub collapsed: bool,
    start: usize,
    page: usize,
    pub tabs: Vec<Tab>,
    pub selected: Option<Tab>,
    plan: BarPlan,
    buttons: Vec<MenuEntry>,
    templates: Templates,
    hovered: Option<Tab>,
}

fn friend_tab(template: &Node, friend: &BarFriend) -> Node {
    let mut node = template.clone();
    node.name = Tab::Friend(friend.id).node_name().into();
    node.rect.x = 0;
    node.rect.y = 0;
    node.color = Some(FRIEND_COLOR);
    if let Some(n) = node.find_mut("name") {
        n.caption = friend.name.clone();
    }
    if let Some(n) = node.find_mut("canvas") {
        n.name = Tab::face_slot(friend.id).into();
    }
    if let Some(n) = node.find_mut("bubble") {
        n.visible = false;
    }
    if let Some(icons) = node.find_mut("icons") {
        icons.children = friend.activities.icons();
    }
    node
}

fn find_tab(template: &Node, index: usize) -> Node {
    let mut node = template.clone();
    node.name = Tab::Find(index).node_name().into();
    node.rect = ui::skin::Rect::new(0, 0, TAB_WIDTH, TAB_HEIGHT);
    node.color = Some(FIND_COLOR);
    for name in FIND_HIDDEN {
        if let Some(n) = node.find_mut(name) {
            n.visible = false;
        }
    }
    if let Some(icon) = node.find_mut("icon") {
        icon.set_image(FIND_ICON);
    }
    node
}

impl FriendBar {
    pub fn new(templates: Templates) -> Self {
        Self {
            window: Window::new(templates.bar.clone()),
            messenger: MessengerIcon::default(),
            collapsed: false,
            start: 0,
            page: 0,
            tabs: Vec::new(),
            selected: None,
            plan: BarPlan::default(),
            buttons: Vec::new(),
            templates,
            hovered: None,
        }
    }

    pub fn max_tabs(width: i32) -> usize {
        ((width - TOOLS_WIDTH - TAB_SLACK) / (TAB_WIDTH + 3)).max(0) as usize
    }

    pub fn follow(&mut self, plan: Option<&BarPlan>, card: &MenuAdditions) {
        self.plan = plan.cloned().unwrap_or_default();
        self.buttons = match self.selected {
            Some(Tab::Friend(id)) => card.entries(MenuOwner::FriendCard(id)).to_vec(),
            _ => Vec::new(),
        };
    }

    pub fn rebuild(&mut self, friends: &[BarFriend], width: i32, gamedata: &Gamedata, message: &Node) {
        let max = Self::max_tabs(width);
        let online: Vec<i32> = friends.iter().map(|friend| friend.id).collect();
        let entries = self.plan.entries(&online);
        let total = entries.len() + 1;
        let shown = max.min(total);
        self.page = max;
        self.start = self.start.min(total - shown);
        self.tabs = entries.into_iter().skip(self.start).take(max).map(Tab::from).collect();
        let finds = if self.tabs.len() >= max { 0 } else { (max - self.tabs.len()).min(MIN_TABS.saturating_sub(self.tabs.len()).max(1)) };
        self.tabs.extend((0..finds).map(Tab::Find));
        let mut root = self.templates.bar.clone();
        if let Some(list) = root.find_mut("list") {
            list.children = self
                .tabs
                .iter()
                .map(|&tab| match tab {
                    Tab::Own(id) => {
                        self.plan.own(id).map(|(own, _)| added::tab(&self.templates.friend, own, friends, &self.plan)).unwrap_or_default()
                    }
                    Tab::Friend(id) => friend_tab(&self.templates.friend, friends.iter().find(|f| f.id == id).expect("listed friend")),
                    Tab::Find(i) => find_tab(&self.templates.find, i),
                })
                .collect();
            for (node, &tab) in list.children.iter_mut().zip(&self.tabs) {
                node.color = Some(tab.colors(&self.plan).0);
            }
        }
        self.window = Window::new(root);
        let paged = self.tabs.len() < total;
        self.window.show(LEFT_PAGE, paged && !self.collapsed);
        self.window.show(RIGHT_PAGE, paged && !self.collapsed);
        self.window.enable(LEFT_PAGE, self.start > 0);
        self.window.enable(RIGHT_PAGE, self.start + shown < total);
        for name in ["list", "collapse_right"] {
            self.window.show(name, !self.collapsed);
        }
        self.window.show("collapse_left", self.collapsed);
        self.window.show("line", !self.collapsed);
        self.apply_messenger();
        self.window.arrange();
        self.fit_finds(None);
        self.pack();
        self.hovered = None;
        if let Some(tab) = self.selected.filter(|t| self.tabs.contains(t)) {
            let friend = match tab {
                Tab::Friend(id) => friends.iter().find(|f| f.id == id),
                Tab::Find(_) | Tab::Own(_) => None,
            };
            self.expand(tab, friend, gamedata, message);
        } else {
            self.selected = None;
        }
    }

    pub fn turn(&mut self, page: Page) {
        self.start = match page {
            Page::Before => self.start.saturating_sub(self.page),
            Page::After => self.start + self.page,
        };
        self.selected = None;
    }

    pub fn page_at(&self, x: i32, y: i32) -> Option<Page> {
        let path = self.window.hit(x, y).filter(|_| !self.window.is_disabled_at(x, y))?;
        path.iter().find_map(|name| match name.as_str() {
            LEFT_PAGE => Some(Page::Before),
            RIGHT_PAGE => Some(Page::After),
            _ => None,
        })
    }

    pub fn apply_messenger(&mut self) {
        let MessengerIcon { visible, blink } = self.messenger;
        self.window.show("icon_messenger", visible);
        self.window.show("icon", blink.is_none());
        self.window.show("icon_1", blink == Some(false));
        self.window.show("icon_2", blink == Some(true));
    }

    fn expand(&mut self, tab: Tab, friend: Option<&BarFriend>, gamedata: &Gamedata, message: &Node) {
        let (controls, facebook) = (&self.templates.controls, &self.templates.facebook);
        let Some(node) = self.window.root.find_mut(&tab.node_name()) else { return };
        match (tab, friend) {
            (Tab::Friend(_), Some(friend)) => {
                let Some(pieces) = node.find_mut("pieces") else { return };
                if !friend.real_name.is_empty() {
                    let mut piece = facebook.clone();
                    piece.name = "facebook".into();
                    if let Some(n) = piece.find_mut("name") {
                        n.caption = friend.real_name.clone();
                    }
                    if let Some(n) = piece.find_mut("icon") {
                        n.set_image(FACEBOOK_ICON);
                    }
                    pieces.children.push(piece);
                }
                let start = pieces.children.len();
                pieces.children.extend(friend.activities.iter().map(|activity| activity::piece(message, activity, gamedata)));
                if pieces.children.len() > start {
                    pieces.children.push(lazy_list::gap(NOTIFICATION_GAP));
                }
                let mut piece = controls.clone();
                piece.name = "controls".into();
                if let Some(n) = piece.find_mut("btn_visit") {
                    n.visible = friend.allow_follow && friend.activities.game().is_none();
                }
                piece.rect.x = CONTROLS_X;
                added::add_buttons(&mut piece, &self.buttons);
                pieces.children.push(piece);
            }
            (Tab::Find(_), _) => {
                for name in FIND_HIDDEN {
                    if let Some(n) = node.find_mut(name) {
                        n.visible = true;
                    }
                }
            }
            (Tab::Friend(_), None) | (Tab::Own(_), _) => {}
        }
        self.window.arrange();
        self.fit_finds(Some(tab));
    }

    pub fn fit_friend(&mut self) {
        if let Some(tab @ Tab::Friend(_)) = self.selected
            && let Some(node) = self.window.node_mut(&tab.node_name())
            && let Some(pieces) = node.find("pieces")
        {
            node.rect.h = pieces.rect.h;
            node.rect.y = TAB_HEIGHT - node.rect.h;
        }
    }

    fn fit_finds(&mut self, expanded: Option<Tab>) {
        for &tab in self.tabs.iter().filter(|tab| matches!(tab, Tab::Find(_))) {
            if let Some(node) = self.window.root.find_mut(&tab.node_name()) {
                node.rect.h = if expanded == Some(tab) { FIND_EXPANDED_HEIGHT } else { TAB_HEIGHT };
                node.rect.y = TAB_HEIGHT - node.rect.h;
            }
        }
    }

    fn pack(&mut self) {
        let mut x = 0;
        for name in ROOT_ORDER {
            if let Some(n) = self.window.root.children.iter_mut().find(|c| &*c.name == name && c.visible) {
                n.rect.x = x;
                x += n.rect.w;
            }
        }
        self.window.root.rect.w = x;
    }

    pub fn drop_icon(&mut self, friend: &BarFriend, now_ms: f64) {
        let Some(icon) = friend.activities.dropping() else { return };
        let Some(tab) = self.window.root.find_mut(&Tab::Friend(friend.id).node_name()) else { return };
        if let Some(picture) = tab.find_mut("icons").and_then(|icons| icons.find_mut(icon)) {
            picture.rect.y = friend.activities.offset(now_ms);
        }
    }

    pub fn reserved(&self) -> i32 {
        if self.collapsed { TOOLS_WIDTH } else { self.window.root.rect.w }
    }

    pub fn place(&mut self, width: i32, height: i32) {
        let root = self.window.root.rect;
        self.window.origin = (width - self.reserved() - root.x, height - (root.h + BOTTOM_OFFSET) - root.y);
    }

    pub fn claim_expansion(&self, frame: &mut Frame) {
        let Some(mut area) = self.selected.and_then(|tab| self.window.rect_of(&tab.node_name())) else { return };
        area.h = self.window.bounds().y - area.y;
        if !self.collapsed && !area.is_empty() {
            frame.claim_window(self.window.id(), self.window.context, area, None, 0..0);
        }
    }

    pub fn paint_frames(&self, white: TexRect, out: &mut DrawList) {
        if !self.collapsed && !self.plan.is_empty() {
            added::paint_frames(&self.window, &self.tabs, &self.plan, white, out);
        }
    }

    pub fn tab_at(&self, frame: &Frame, x: i32, y: i32) -> Option<Tab> {
        if !frame.topmost(self.window.id(), x, y) {
            return None;
        }
        self.tabs.iter().copied().find(|t| self.window.rect_of(&t.node_name()).is_some_and(|r| r.contains(x, y)))
    }

    pub fn hover(&mut self, frame: &Frame, x: i32, y: i32) {
        let hovered = self.tab_at(frame, x, y).filter(|t| Some(*t) != self.selected);
        if hovered == self.hovered {
            return;
        }
        for (tab, exposed) in [(self.hovered, false), (hovered, true)] {
            let Some(tab) = tab else { continue };
            let Some(node) = self.window.root.find_mut(&tab.node_name()) else { continue };
            let (color, highlight) = tab.colors(&self.plan);
            node.color = Some(if exposed { highlight } else { color });
            for label in ["name", "title"] {
                if let Some(text) = node.find_mut(label) {
                    text.vars.insert("underline".into(), if exposed { "true" } else { "false" }.into());
                }
            }
        }
        self.hovered = hovered;
    }
}

#[cfg(test)]
mod tests {
    use assets::gamedata::{Furnidata, Variables};
    use ui::param::REFLECT_V;
    use ui::skin::Rect;

    use super::*;

    fn named(name: &str, kind: &str, height: i32, children: Vec<Node>) -> Node {
        Node { name: name.into(), kind: kind.into(), rect: Rect::new(0, 0, 100, height), children, ..Node::default() }
    }

    fn templates() -> Templates {
        let items = vec![named("header", "region", 31, vec![]), named("text", "text", 62, vec![])];
        let content = Node { params: REFLECT_V, ..named("tab_content", "itemlist", 140, items) };
        Templates {
            bar: named("bar", "container", 36, vec![named("list", "itemlist_horizontal", 36, vec![])]),
            friend: Node::default(),
            find: named("frame", "border", 164, vec![content]),
            controls: Node::default(),
            facebook: Node::default(),
        }
    }

    fn gamedata() -> Gamedata {
        Gamedata {
            variables: Variables::default(),
            texts: Variables::default(),
            furnidata: Furnidata::default(),
            resources: ahash::AHashMap::default(),
            pets: Default::default(),
        }
    }

    #[test]
    fn the_expanded_tab_takes_the_click_over_chat_until_it_closes() {
        let mut bar = FriendBar::new(templates());
        let tab = Tab::Find(0);
        let mut frame = Frame::default();
        let mut chat = Window::new(named("chat", "container", 40, vec![]));
        chat.origin = (0, 100);
        frame.begin();
        chat.claim(&mut frame, 0..1);
        frame.end();

        for selected in [Some(tab), None] {
            bar.selected = selected;
            bar.rebuild(&[], 1000, &gamedata(), &Node::default());
            bar.window.origin = (0, 150);
            frame.begin();
            bar.window.claim(&mut frame, 0..1);
            bar.claim_expansion(&mut frame);
            chat.claim(&mut frame, 1..2);
            frame.end();

            let mut paint = vec!["bar", "chat"];
            frame.restack(&mut paint, &mut Vec::new());
            assert_eq!(paint, ["chat", "bar"]);
            assert_eq!(bar.tab_at(&frame, 30, 120), selected);
            assert_eq!(chat.accepts(&frame, 30, 120), selected.is_none());
            assert!(!frame.covers(150, 120));
        }
    }

    #[test]
    fn the_find_tabs_keep_their_height_when_their_text_hides() {
        let mut bar = FriendBar::new(templates());
        let height = |bar: &FriendBar, at: usize| bar.window.root.find(&Tab::Find(at).node_name()).map(|tab| (tab.rect.y, tab.rect.h));
        bar.rebuild(&[], 1000, &gamedata(), &Node::default());
        assert_eq!(bar.tabs, [Tab::Find(0), Tab::Find(1), Tab::Find(2)]);
        assert_eq!(height(&bar, 0), Some((0, TAB_HEIGHT)));
        bar.selected = Some(Tab::Find(1));
        bar.rebuild(&[], 1000, &gamedata(), &Node::default());
        assert_eq!(height(&bar, 1), Some((TAB_HEIGHT - FIND_EXPANDED_HEIGHT, FIND_EXPANDED_HEIGHT)));
        assert_eq!(height(&bar, 2), Some((0, TAB_HEIGHT)));
    }

    fn friend(id: i32) -> BarFriend {
        BarFriend {
            id,
            name: String::new(),
            real_name: String::new(),
            allow_follow: false,
            figure: Vec::new(),
            activities: Activities::default(),
        }
    }

    #[test]
    fn the_actions_stay_in_place_when_a_notification_wraps() {
        use proto::messages::{FriendActivity, FriendNotification};

        let mut views = templates();
        let pieces = named("pieces", "itemlist", 35, vec![named("header", "region", 35, vec![])]);
        views.friend = named("frame", "border", TAB_HEIGHT, vec![pieces]);
        views.controls = named("controls", "container", 35, vec![]);
        let mut bar = FriendBar::new(views);
        let mut online = friend(1);
        online.activities.add(FriendNotification { friend_id: 1, activity: FriendActivity::Quest, message: "x".into() }, 0.0);
        bar.selected = Some(Tab::Friend(1));
        bar.rebuild(&[online], 1000, &gamedata(), &named("message", "container", 37, vec![]));

        for height in [37, 50, 37] {
            bar.window.node_mut("message").unwrap().rect.h = height;
            bar.window.arrange();
            bar.fit_friend();
            let card = bar.window.rect_of("friend_1").unwrap();
            assert_eq!(card.h, 35 + height + 3 + 35);
            assert_eq!(card.y + card.h, TAB_HEIGHT);
            let message = bar.window.rect_of("message").unwrap();
            let actions = bar.window.rect_of("controls").unwrap();
            assert_eq!(actions.y - (message.y + message.h), 3);
            assert_eq!(actions.y, TAB_HEIGHT - 35);
        }
    }

    #[test]
    fn the_arrows_turn_a_whole_page_and_the_last_one_is_full() {
        let friends: Vec<BarFriend> = (1..=9).map(friend).collect();
        let mut bar = FriendBar::new(templates());
        let mut shown = |page: Option<Page>| {
            page.into_iter().for_each(|page| bar.turn(page));
            bar.rebuild(&friends, 150 + 16 + 4 * 130, &gamedata(), &Node::default());
            bar.tabs.clone()
        };
        let tabs = |ids: std::ops::RangeInclusive<i32>| ids.map(Tab::Friend).collect::<Vec<_>>();
        let last = [tabs(7..=9), vec![Tab::Find(0)]].concat();
        assert_eq!(shown(None), tabs(1..=4));
        assert_eq!(shown(Some(Page::After)), tabs(5..=8));
        assert_eq!(shown(Some(Page::After)), last, "it goes no further than the last tab");
        assert_eq!(shown(Some(Page::After)), last);
        assert_eq!(shown(Some(Page::Before)), tabs(3..=6));
        assert_eq!(shown(Some(Page::Before)), tabs(1..=4));
    }

    #[test]
    fn tabs_fill_the_space_with_find_friends_padding() {
        assert_eq!(FriendBar::max_tabs(150 + 16 + 3 * 130), 3);
        assert_eq!(FriendBar::max_tabs(100), 0);
    }
}

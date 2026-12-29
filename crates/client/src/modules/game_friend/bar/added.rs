use assets::gamedata::color_index;
use render::{Clip, DrawList, Quad, TexRect};
use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::skin::Rect;
use ui::window::Window;

use super::strip::{BarFriend, TAB_HEIGHT, Tab};
use crate::additions::{BarPlan, FITS_WHOLE, MenuEntry, OwnTab, TabIcon};
use crate::engine::assets::AssetStore;
use crate::host::Boot;
use crate::imaging::badge_display::badge_url;
use crate::imaging::furni_image::FurniImages;
use crate::imaging::product_icon::centred_image;

const ICON: Rect = Rect { x: 9, y: 19, w: 32, h: 32 };
const BUTTON: &str = "added_";
const USUAL_BUTTON: &str = "btn_chat";
const USUAL_BUTTONS: usize = 3;
const BUTTONS_IN_A_ROW: usize = 4;
const BUTTON_STEP: i32 = 29;
const FULL_ROW_X: i32 = 6;
const NAME_WIDTH: i32 = 62;
const NUMBER_END: i32 = 119;
const DIGIT: i32 = 7;
const FRAME: (f32, f32) = (2.0, 3.0);
const WHITE: u32 = 0xFF_FFFF;
const LIT: u32 = 30;
const DARK: u32 = 40;
const LIGHT: u32 = 60;

fn mixed(color: u32, with: u32, percent: u32) -> u32 {
    let part = |shift: u32| ((color >> shift & 0xFF) * (100 - percent) + (with >> shift & 0xFF) * percent) / 100;
    part(16) << 16 | part(8) << 8 | part(0)
}

pub fn lit(color: u32) -> u32 {
    mixed(color, WHITE, LIT)
}

pub fn icon_slot(id: u32) -> String {
    format!("icon_{id}")
}

fn centred(image: TexRect) -> Quad {
    let (w, h) = (i32::from(image.w), i32::from(image.h));
    let middle = [(ICON.w / 2) as f32, (ICON.h / 2) as f32];
    match w > ICON.w || h > ICON.h {
        true => Quad::halved(image, -w / 2, -h / 2, false).translated(middle[0], middle[1]),
        false => centred_image(image, middle),
    }
}

pub fn draw_icon(icon: &TabIcon, furni: &mut FurniImages, boot: &Boot, assets: &mut AssetStore, out: &mut Vec<Quad>) -> bool {
    out.clear();
    match icon {
        TabIcon::Image(key) => out.extend(assets.peek_image(key).map(centred)),
        TabIcon::Badge(code) => {
            let badge = badge_url(code);
            out.extend(assets.image(&badge, || boot.content.ui.url(&badge)).map(centred));
        }
        TabIcon::Furni(class) => {
            let middle = [(ICON.w / 2) as f32, (ICON.h / 2) as f32];
            furni.icon(assets, &boot.gamedata, class, color_index(class), middle, out);
        }
    }
    let inside = Clip::Rect { x: 0.0, y: 0.0, w: ICON.w as f32, h: ICON.h as f32 };
    out.iter_mut().for_each(|quad| *quad = quad.clip(inside));
    !out.is_empty()
}

fn held<'a>(friends: &'a [BarFriend], plan: &'a BarPlan, id: u32) -> impl Iterator<Item = &'a BarFriend> {
    friends.iter().filter(move |friend| plan.holder(friend.id) == Some(id))
}

fn number(own: &OwnTab, friends: &[BarFriend], plan: &BarPlan) -> Option<String> {
    let online = || plan.holds_friends(own.id).then(|| held(friends, plan, own.id).count() as u32);
    own.number.or_else(online).map(|number| number.to_string())
}

pub fn tab(template: &Node, own: &OwnTab, friends: &[BarFriend], plan: &BarPlan) -> Node {
    let mut node = template.clone();
    node.name = Tab::Own(own.id).node_name().into();
    (node.rect.x, node.rect.y) = (0, 0);
    let tip = if own.tip.is_empty() { &own.name } else { &own.tip };
    for pointed in ["header", "region_profile"] {
        if let Some(part) = node.find_mut(pointed) {
            part.vars.insert(TOOL_TIP_CAPTION.into(), tip.as_str().into());
        }
    }
    if let Some(bubble) = node.find_mut("bubble") {
        bubble.visible = false;
    }
    if let Some(picture) = node.find_mut("canvas") {
        (picture.name, picture.rect, picture.visible) = (icon_slot(own.id).into(), ICON, own.icon.is_some());
    }
    if let Some(header) = node.find_mut("header")
        && let Some(name) = header.children.iter_mut().find(|child| &*child.name == "name")
    {
        name.caption.clone_from(&own.name);
        if let Some(written) = number(own, friends, plan) {
            let mut last = name.clone();
            name.rect.w = NAME_WIDTH;
            last.name = "number".into();
            last.rect.w = written.len() as i32 * DIGIT + 4;
            last.rect.x = NUMBER_END - last.rect.w;
            last.caption = written;
            header.children.push(last);
        }
    }
    let hidden = held(friends, plan, own.id).filter(|friend| !plan.is_shown(friend.id));
    let news = hidden.map(|friend| friend.activities.icons()).find(|icons| !icons.is_empty());
    if let Some(icons) = node.find_mut("icons") {
        icons.children = news.unwrap_or_default();
    }
    node
}

pub fn add_buttons(controls: &mut Node, buttons: &[MenuEntry]) {
    let Some(usual) = controls.find(USUAL_BUTTON).cloned().filter(|_| !buttons.is_empty()) else { return };
    for (index, added) in buttons.iter().enumerate() {
        let place = USUAL_BUTTONS + index;
        let (row, column) = ((place / BUTTONS_IN_A_ROW) as i32, (place % BUTTONS_IN_A_ROW) as i32);
        let mut button = usual.clone();
        button.name = format!("{BUTTON}{index}").into();
        (button.rect.x, button.rect.y) = (column * BUTTON_STEP, row * BUTTON_STEP);
        button.vars.insert(TOOL_TIP_CAPTION.into(), added.label.as_str().into());
        for picture in &mut button.children {
            (picture.rect.w, picture.rect.h) = (button.rect.w, button.rect.h);
            picture.vars.insert(FITS_WHOLE.into(), "true".into());
            picture.set_image(added.icon.as_deref().unwrap_or_default());
        }
        controls.children.push(button);
    }
    let rows = (USUAL_BUTTONS + buttons.len()).div_ceil(BUTTONS_IN_A_ROW) as i32;
    controls.rect.x = FULL_ROW_X;
    controls.rect.w = BUTTONS_IN_A_ROW as i32 * BUTTON_STEP;
    controls.rect.h += (rows - 1) * BUTTON_STEP;
}

pub fn button_at(name: &str) -> Option<usize> {
    name.strip_prefix(BUTTON)?.parse().ok()
}

fn framed(tabs: &[Tab], frame_of: impl Fn(Tab) -> Option<u32>) -> Vec<(u32, Tab, Tab)> {
    let mut runs: Vec<(u32, Tab, Tab)> = Vec::new();
    let mut before = None;
    for &tab in tabs {
        let frame = frame_of(tab);
        match (frame, runs.last_mut()) {
            (Some(color), Some((_, _, last))) if before == Some(color) => *last = tab,
            (Some(color), _) => runs.push((color, tab, tab)),
            (None, _) => {}
        }
        before = frame;
    }
    runs
}

pub fn paint_frames(window: &Window, tabs: &[Tab], plan: &BarPlan, white: TexRect, out: &mut DrawList) {
    for (color, first, last) in framed(tabs, |tab| plan.paint(tab.entry()?).frame) {
        let (Some(first), Some(last)) = (window.rect_of(&first.node_name()), window.rect_of(&last.node_name())) else { continue };
        let (x, y) = (first.x as f32 - FRAME.0, (first.y + first.h - TAB_HEIGHT) as f32 - FRAME.1);
        let (w, h) = ((last.x + last.w - first.x) as f32 + 2.0 * FRAME.0, TAB_HEIGHT as f32 + 2.0 * FRAME.1);
        let mut block = |x: f32, y: f32, w: f32, h: f32, color| out.push(Quad::sprite(white, x, y, false).scaled(w, h).tint(color, 255));
        let (edge, inside) = (mixed(color, WHITE, LIGHT), mixed(color, 0, DARK));
        block(x + 1.0, y, w - 2.0, h, edge);
        block(x, y + 1.0, w, h - 2.0, edge);
        block(x + 1.0, y + 1.0, w - 2.0, h - 2.0, inside);
    }
}

#[cfg(test)]
mod tests {
    use super::super::activity::Activities;
    use super::*;
    use crate::additions::{Planned, TabPaint};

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

    fn own(id: u32, held: &[i32]) -> OwnTab {
        OwnTab { id, name: format!("Tab {id}"), held: held.to_vec(), ..OwnTab::default() }
    }

    fn drawn(tab_of: OwnTab) -> Node {
        let name = Node { name: "name".into(), ..Node::default() };
        let header = Node { name: "header".into(), children: vec![name], ..Node::default() };
        let plan = BarPlan::new(vec![(Planned::Own(tab_of.clone()), TabPaint::default())]);
        tab(&Node { children: vec![header], ..Node::default() }, &tab_of, &[10, 11, 12].map(friend), &plan)
    }

    #[test]
    fn a_tab_says_its_number_or_how_many_of_its_friends_are_online() {
        let number = |tab: OwnTab| drawn(tab).find("number").map(|number| number.caption.clone());
        assert_eq!(number(own(1, &[10, 11, 99])).as_deref(), Some("2"));
        assert_eq!(number(OwnTab { number: Some(7), ..own(1, &[10]) }).as_deref(), Some("7"));
        assert_eq!(number(OwnTab { holds_the_rest: true, ..own(1, &[]) }).as_deref(), Some("3"));
        assert_eq!(number(own(1, &[])), None, "one that holds nobody has none");
    }

    #[test]
    fn its_tip_is_its_name_until_it_has_another() {
        let tip = |tab: OwnTab| drawn(tab).find("header").and_then(|header| header.var(TOOL_TIP_CAPTION).map(str::to_owned));
        assert_eq!(tip(own(4, &[])).as_deref(), Some("Tab 4"));
        assert_eq!(tip(OwnTab { tip: "All of them".into(), ..own(4, &[]) }).as_deref(), Some("All of them"));
    }

    #[test]
    fn a_frame_goes_round_the_tabs_together_with_its_colour() {
        let tabs = [Tab::Own(1), Tab::Friend(10), Tab::Friend(11), Tab::Friend(12), Tab::Find(0)];
        let frame = |tab| match tab {
            Tab::Own(1) | Tab::Friend(10) => Some(5),
            Tab::Friend(12) => Some(5),
            _ => None,
        };
        assert_eq!(framed(&tabs, frame), [(5, Tab::Own(1), Tab::Friend(10)), (5, Tab::Friend(12), Tab::Friend(12))]);
        assert_eq!(framed(&tabs, |tab| if let Tab::Friend(id) = tab { Some(id as u32) } else { None }).len(), 3);
    }

    #[test]
    fn what_a_plugin_adds_to_the_card_goes_after_the_usual_buttons_and_down_when_the_row_is_full() {
        let picture = Node { rect: Rect::new(0, 0, 30, 30), ..Node::default() };
        let chat = Node { name: USUAL_BUTTON.into(), rect: Rect::new(0, 0, 25, 25), children: vec![picture], ..Node::default() };
        let mut controls = Node { rect: Rect::new(30, 0, 85, 35), children: vec![chat], ..Node::default() };
        add_buttons(&mut controls, &[]);
        assert_eq!((controls.children.len(), controls.rect), (1, Rect::new(30, 0, 85, 35)), "with nothing added it is as always");
        let added = |label: &str| MenuEntry { label: label.into(), icon: Some(format!("{label}.png")) };
        add_buttons(&mut controls, &["put", "note"].map(added));
        let at =
            |name: &str| controls.find(name).map(|button| (button.rect.x, button.rect.y, button.children[0].image().map(str::to_owned)));
        assert_eq!(at("added_0"), Some((87, 0, Some("put.png".to_owned()))));
        assert_eq!(at("added_1"), Some((0, 29, Some("note.png".to_owned()))));
        assert_eq!((controls.rect.h, button_at("added_1"), button_at("btn_chat")), (64, Some(1), None));
    }

    #[test]
    fn a_colour_is_mixed_by_its_parts() {
        assert_eq!((mixed(0x00_FF00, 0, 50), mixed(0, WHITE, 100), lit(0)), (0x00_7F00, WHITE, 0x4C_4C4C));
    }
}

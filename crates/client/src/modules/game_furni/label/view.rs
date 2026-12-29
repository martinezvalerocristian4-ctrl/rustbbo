use proto::messages::FurnitureLabel;
use render::DrawList;
use room::furni::Layer;
use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;
use ui::window::{Caret, Context, Frame as UiFrame, Window};

use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::text::TextCache;
use crate::windows::WindowPainter;
use crate::windows::magnify::scale_quads;

const PREVIEW_BLEND: f32 = 0.7;
const LABEL_MARGIN_TOP: f64 = 4.0;
const TEXT_FIELD_PADDING: i32 = 4;
const INPUT: &str = "input";
const SCROLLBAR: &str = "scrollbar";
const PLACEHOLDER: &str = "placeholder";
const LIST: &str = "itemlist_vertical";

pub fn rows(layers: &[Layer]) -> Option<(i32, i32)> {
    layers.iter().map(|l| (l.y, l.y + i32::from(l.frame.h))).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

pub const MAX_CHARS: usize = 1000;

pub struct LabelView {
    data: FurnitureLabel,
    can_modify: bool,
    open: bool,
    hovered: bool,
    input: String,
    last_submitted: Option<String>,
    focused: bool,
    overflows: bool,
    window: Option<Window>,
    position: Option<(i32, i32)>,
    scale: i32,
    scroll: i32,
    caret: Option<usize>,
}

impl LabelView {
    pub fn new(data: FurnitureLabel, can_modify: bool) -> Self {
        let input = data.text.clone();
        Self {
            data,
            can_modify,
            open: false,
            hovered: false,
            input,
            last_submitted: None,
            focused: false,
            overflows: false,
            window: None,
            position: None,
            scale: 1,
            scroll: 0,
            caret: None,
        }
    }

    pub fn editable(&self) -> bool {
        self.interactive() && self.can_modify
    }

    pub fn input(&self) -> &str {
        &self.input
    }

    fn outdate(&mut self) {
        if let Some(window) = self.window.take() {
            self.scroll = window.root.find(INPUT).map_or(0, |input| input.scroll);
        }
    }

    pub fn set_focused(&mut self, focused: bool) {
        if self.focused != focused {
            (self.focused, self.caret) = (focused, None);
            self.outdate();
        }
    }

    pub fn type_text(&mut self, text: &str) {
        let text: String = text.chars().take(MAX_CHARS).collect();
        if self.input != text {
            self.input = text;
            self.outdate();
        }
    }

    pub fn save_if_changed(&mut self) -> Option<String> {
        if !self.can_modify {
            if self.input != self.data.text {
                self.input.clone_from(&self.data.text);
                self.outdate();
            }
            return None;
        }
        if self.input == self.data.text || self.last_submitted.as_deref() == Some(self.input.as_str()) {
            return None;
        }
        self.last_submitted = Some(self.input.clone());
        Some(self.input.clone())
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn needs_position(&self) -> bool {
        self.open || self.hovered || self.data.always_open
    }

    fn shown(&self) -> bool {
        self.open || self.data.always_open
    }

    pub fn interactive(&self) -> bool {
        self.open || (self.data.always_open && (self.can_modify || self.overflows))
    }

    pub fn set_open(&mut self, open: bool) -> Option<String> {
        if self.open == open {
            return None;
        }
        let saved = if open { None } else { self.save_if_changed() };
        self.open = open;
        self.outdate();
        self.scroll = 0;
        saved
    }

    pub fn set_hovered(&mut self, hovered: bool) {
        if self.hovered != hovered {
            self.hovered = hovered;
            self.outdate();
        }
    }

    pub fn apply(&mut self, data: FurnitureLabel, can_modify: bool) {
        if self.data == data && self.can_modify == can_modify {
            return;
        }
        let keep = self.focused && self.input != self.data.text && self.last_submitted.as_deref() != Some(self.input.as_str());
        self.data = data;
        self.can_modify = can_modify;
        self.last_submitted = None;
        if !keep || !self.can_modify {
            self.input.clone_from(&self.data.text);
        }
        self.outdate();
    }

    pub fn input_hit(&self, x: i32, y: i32) -> bool {
        let (Some(window), Some((ox, oy))) = (self.window.as_ref(), self.position) else { return false };
        let s = self.scale.max(1);
        let local = (window.origin.0 + (x - ox) / s, window.origin.1 + (y - oy) / s);
        window.rect_of(INPUT).is_some_and(|r| r.contains(local.0, local.1))
    }


    pub fn clear_position(&mut self) {
        self.position = None;
    }

    pub fn layout(&mut self, ui: &UiContent, text: &mut TextCache) {
        if self.window.is_some() {
            return;
        }
        let mut root = ui.furniture_label.root.clone();
        root.colorize(self.data.bubble_color as u32 & 0xFF_FFFF);
        root.blend = if self.shown() { 1.0 } else { PREVIEW_BLEND };
        let placeholder = self.shown() && self.can_modify && self.input.is_empty();
        if let Some(n) = root.find_mut(PLACEHOLDER) {
            n.visible = placeholder;
        }
        let mut window = Window::new(root).in_context(Context::Room);
        window.anchored = true;
        window.arrange();
        let height = self.size_input(&mut window, ui, text);
        self.overflows = window.root.find(INPUT).is_some_and(|input| height > input.rect.h);
        window.show(SCROLLBAR, self.overflows);
        if self.overflows {
            scrolled(&mut window, height, self.scroll);
        }
        self.window = Some(window);
    }

    fn size_input(&self, window: &mut Window, ui: &UiContent, text: &mut TextCache) -> i32 {
        let Some(input) = window.node_mut(INPUT) else { return 0 };
        input.caption.clone_from(&self.input);
        input.vars.insert("word_wrap".into(), "false".into());
        input.set_caret(Caret::when(self.focused));
        let (min_w, max_w) = input.width_limits;
        let (min_h, max_h) = input.height_limits;
        let [left, top, right, bottom] = ui::spec::text_margins(input);
        let wanted_w = crate::windows::widest_line(ui, text, input).ceil() as i32 + left + right + TEXT_FIELD_PADDING;
        let width = wanted_w.min(max_w).max(min_w);
        if wanted_w > max_w {
            input.vars.insert("word_wrap".into(), "true".into());
        }
        let before = (input.rect.w, input.rect.h);
        input.rect.w = width;
        let wanted_h = crate::windows::text_height(ui, text, input) + top + bottom + TEXT_FIELD_PADDING;
        let height = wanted_h.min(max_h).max(min_h);
        input.rect.w = before.0;
        let (dw, dh) = (width - before.0, height - before.1);
        let root: &mut Node = &mut window.root;
        root.resize(root.rect.w + dw, root.rect.h + dh);
        wanted_h
    }

    pub fn place(&mut self, location: (f64, f64), top: Option<f64>, scale: i32) {
        let (Some(window), Some(top)) = (self.window.as_ref(), top) else {
            self.position = None;
            return;
        };
        self.scale = scale;
        let s = f64::from(scale);
        let (w, h) = (f64::from(window.root.rect.w) * s, f64::from(window.root.rect.h) * s);
        let x = (location.0 - w / 2.0 + 0.5).floor() as i32;
        let y = (top - h - LABEL_MARGIN_TOP * s + 0.5).floor() as i32;
        self.position = Some((x, y));
    }

    pub fn paint(&mut self, ui: &UiContent, assets: &mut AssetStore, text: &mut TextCache, frame: &mut UiFrame, out: &mut DrawList) {
        let visible = self.position.is_some() && (self.shown() || self.hovered);
        let interactive = self.interactive();
        let (Some(window), Some((x, y))) = (self.window.as_mut(), self.position) else { return };
        if !visible {
            return;
        }
        let r = window.root.rect;
        (window.origin, window.magnified) = ((x - r.x, y - r.y), self.scale);
        if interactive {
            WindowPainter::new(ui, assets, text, out).window(window, frame);
            self.follow_caret(text);
            return;
        }
        let start = out.quads.len();
        WindowPainter::new(ui, assets, text, out).paint_tree(&window.root, window.origin);
        scale_quads(&mut out.quads[start..], (x as f32, y as f32), self.scale);
    }

    fn follow_caret(&mut self, text: &TextCache) {
        let caret = text.field.selection.caret;
        if !self.focused || self.caret.replace(caret) == Some(caret) {
            return;
        }
        let Some(window) = self.window.as_mut() else { return };
        let (Some(seen), line) = (window.rect_of(INPUT), text.field.layout.caret_rect(caret)) else { return };
        let (above, below) = (seen.y - line.y as i32, (line.y + line.height).ceil() as i32 - (seen.y + seen.h));
        if let Some(input) = window.node_mut(INPUT).filter(|input| input.scrolled && (above > 0 || below > 0)) {
            input.scroll += if above > 0 { -above } else { below };
            window.arrange();
        }
    }
}

fn scrolled(window: &mut Window, height: i32, scroll: i32) {
    let Some(input) = window.node_mut(INPUT) else { return };
    let mut text = input.clone();
    (text.name, text.params) = (Default::default(), PARENT_CONTEXT);
    (text.rect, text.height_limits) = (Rect::new(0, 0, input.rect.w, height), (0, 0));
    let (name, rect, params) = (input.name.clone(), input.rect, input.params);
    *input =
        Node { kind: LIST.into(), name, rect, params, clipping: true, scrolled: true, scroll, children: vec![text], ..Node::default() };
    window.arrange();
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::{LABEL_DEFAULT_COLOR, LABEL_VISIBILITY_EVERYONE};

    #[test]
    fn a_long_text_scrolls_with_its_bar() {
        let mut window = Window::new(crate::views::fixture(include_str!("views/furniture_label.html")));
        let lift = Node { name: "slider_bar".into(), rect: Rect::new(0, 0, 9, 9), ..Node::default() };
        let track = Node { name: "slider_track".into(), rect: Rect::new(0, 0, 9, 200), children: vec![lift], ..Node::default() };
        window.node_mut(SCROLLBAR).unwrap().children = vec![track];
        window.root.resize(200, 280);
        let seen = window.root.find(INPUT).map(|input| input.rect).unwrap();
        scrolled(&mut window, seen.h * 2, 0);
        let shown = &window.root.find(INPUT).unwrap().children[0];
        assert_eq!((shown.rect.h, shown.params & PARENT_CONTEXT), (seen.h * 2, PARENT_CONTEXT), "the field cuts the whole text");
        let lift = |window: &Window| window.root.find("slider_bar").map(|lift| lift.rect).unwrap();
        assert_eq!((lift(&window).y, lift(&window).h), (0, 100), "half of the text is seen");
        window.node_mut(INPUT).unwrap().scroll = i32::MAX / 2;
        window.arrange();
        assert_eq!(window.root.find(INPUT).unwrap().scroll, seen.h);
        assert_eq!(lift(&window).y, 100, "it is at the end");
    }

    fn label(text: &str) -> FurnitureLabel {
        FurnitureLabel {
            furniture_id: 3,
            text: text.into(),
            bubble_color: LABEL_DEFAULT_COLOR,
            visibility: LABEL_VISIBILITY_EVERYONE,
            always_open: false,
        }
    }

    #[test]
    fn edits_are_sent_once_and_only_when_changed() {
        let mut v = LabelView::new(label("a"), true);
        v.set_open(true);
        assert_eq!(v.save_if_changed(), None);
        v.type_text("ab");
        assert_eq!(v.save_if_changed(), Some("ab".into()));
        assert_eq!(v.save_if_changed(), None);
    }

    #[test]
    fn closing_saves_and_readers_get_the_confirmed_text_back() {
        let mut v = LabelView::new(label("a"), true);
        v.set_open(true);
        v.type_text("b");
        assert_eq!(v.set_open(false), Some("b".into()));
        let mut reader = LabelView::new(label("a"), false);
        reader.type_text("x");
        assert_eq!(reader.save_if_changed(), None);
        assert_eq!(reader.input(), "a");
    }

    #[test]
    fn readers_only_reach_labels_that_are_open_or_too_long() {
        let mut v = LabelView::new(FurnitureLabel { always_open: true, ..label("a") }, false);
        assert!(!v.interactive());
        v.overflows = true;
        assert!(v.interactive() && !v.editable());
        let mut closed = LabelView::new(label("a"), false);
        closed.set_open(true);
        assert!(closed.interactive() && !closed.editable());
    }

    #[test]
    fn updates_keep_unsent_typing_while_focused() {
        let mut v = LabelView::new(label("a"), true);
        v.set_focused(true);
        v.type_text("typing");
        v.apply(label("server"), true);
        assert_eq!(v.input(), "typing");
        v.set_focused(false);
        v.apply(label("again"), true);
        assert_eq!(v.input(), "again");
    }
}

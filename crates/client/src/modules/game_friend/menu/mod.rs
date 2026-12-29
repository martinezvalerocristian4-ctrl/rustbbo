use framework::{Manifest, Module, ModuleDef};
use ui::layout::Node;
use ui::skin::Rect;
use ui::tag;
use ui::window::Window;

use crate::additions::{AdditionUse, FriendMenu, MenuAdditions, MenuOwner, menu_label};
use crate::host::{Client, Ctx, Event, Frame};
use crate::widgets::context_menu::buttons::{self, BUTTONS, MINIMIZE};
use crate::windows::{WindowPainter, autosize};

const NAME: &str = "game_friend_menu";
const TITLE: &str = "furni_name";
const USE: &str = "use";
const BORDER: &str = "border";

#[derive(Default)]
pub struct FriendMenus {
    asked: Option<FriendMenu>,
    open: Option<Window>,
}

impl ModuleDef<Client> for FriendMenus {
    const MANIFEST: Manifest = Manifest::new(NAME).describe("Menu of a friend with what was added to it").autoload(37).layer(118);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Above,
    Below,
}

fn place(beside: Rect, (width, height): (i32, i32), (screen_width, screen_height): (i32, i32)) -> (Side, (i32, i32)) {
    let below = beside.y + beside.h;
    let (side, y) = if below + height <= screen_height { (Side::Below, below) } else { (Side::Above, beside.y - height) };
    (side, (beside.x.min(screen_width - width).max(0), y.max(0)))
}

fn arrows(window: &mut Window) -> impl Iterator<Item = &mut Node> {
    window.root.children.iter_mut().filter(|part| part.has_tag(tag::POINTER))
}

fn cut_minimize(window: &mut Window) {
    let height = window.root.find(MINIMIZE).map_or(0, |minimize| minimize.rect.h);
    window.root.rect.h -= height;
    arrows(window).for_each(|arrow| arrow.rect.y -= height);
    if let Some(border) = window.node_mut(BORDER) {
        border.rect.h -= height;
    }
}

impl FriendMenus {
    fn show(&mut self, ctx: &mut Ctx, id: i32) {
        self.open = None;
        let Some(asked) = self.asked.take_if(|asked| asked.friend == id) else { return };
        let owner = MenuOwner::Friend(id);
        let (Some(boot), Some(friend)) = (ctx.state.boot.clone(), ctx.state.friends.get(&id)) else { return };
        if ctx.state.additions.friend_menu.entries(owner).is_empty() {
            return;
        }
        let (ui, name) = (&boot.content.ui, friend.name.clone());
        let mut window = Window::new(ui.usable_menu.root.clone());
        window.caption(TITLE, menu_label(ui, &mut ctx.state.text, name));
        window.show(USE, false);
        window.show(MINIMIZE, false);
        if let Some(list) = window.node_mut(BUTTONS) {
            ctx.state.additions.friend_menu.write(owner, list);
        }
        window.arrange();
        autosize(&mut window, ui, &mut ctx.state.text);
        cut_minimize(&mut window);
        buttons::paint_items(&mut window, BUTTONS);
        let bounds = window.root.rect;
        let (side, (x, y)) = place(asked.beside, (bounds.w, bounds.h), ctx.state.screen.size());
        if side == Side::Below {
            arrows(&mut window).for_each(|arrow| arrow.visible = false);
        }
        window.origin = (x - bounds.x, y - bounds.y);
        ctx.state.ui.activate(window.id());
        self.open = Some(window);
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(window) = self.open.as_ref().filter(|window| window.accepts(&ctx.state.ui, x, y)) else { return };
        let path = window.hit(x, y).unwrap_or_default();
        if let Some(entry) = buttons::clicked_button(&path).and_then(MenuAdditions::entry) {
            self.open = None;
            ctx.emit(Event::Addition(AdditionUse::FriendEntry(entry)));
        }
    }
}

impl Module<Client> for FriendMenus {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Addition(AdditionUse::FriendMenuAsked(asked)) => (self.asked, self.open) = (Some(asked), None),
            Event::Addition(AdditionUse::MenuChanged(MenuOwner::Friend(id))) => self.show(ctx, id),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Press { x, y } => {
                self.open.take_if(|window| !window.contains(x as i32, y as i32));
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(window) = &mut self.open else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let state = &mut *ctx.state;
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .dressed_when_lit(|window| buttons::paint_items(window, BUTTONS))
            .window(window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrow_goes_up_with_the_edge_of_the_menu() {
        let part = |name: &str, y, h, tags: &[&str]| Node {
            name: name.into(),
            rect: Rect::new(0, y, 10, h),
            tags: tags.iter().map(|&tag| tag.into()).collect(),
            ..Node::default()
        };
        let border = Node { children: vec![part(MINIMIZE, 55, 18, &[])], ..part(BORDER, 0, 76, &[]) };
        let children = vec![border, part("arrow", 74, 10, &[tag::POINTER])];
        let mut window = Window::new(Node { children, ..part("menu", 0, 86, &[]) });
        cut_minimize(&mut window);
        assert_eq!((window.root.rect.h, arrows(&mut window).next().map(|arrow| arrow.rect.y)), (68, Some(56)));
    }

    #[test]
    fn a_menu_stays_inside_the_screen() {
        let screen = (800, 600);
        assert_eq!(place(Rect::new(100, 90, 0, 0), (110, 60), screen), (Side::Below, (100, 90)));
        assert_eq!(place(Rect::new(760, 500, 127, 100), (110, 60), screen), (Side::Above, (690, 440)));
        assert_eq!(place(Rect::new(5, 30, 10, 580), (110, 60), screen), (Side::Above, (5, 0)));
    }
}

use plugins::prelude::*;
use plugins::testing::Client;

const GAMES: u32 = 1;

#[plugin]
struct Folder {
    friends: Vec<i32>,
    is_open: bool,
}

#[events]
impl Events for Folder {
    fn settings_changed(&mut self) {
        FriendBar.arrange(|bar| folder(bar, &self.friends, self.is_open));
    }

    fn friend_bar_clicked(&mut self, click: &FriendBarClick) {
        self.is_open ^= click.tab == GAMES;
    }
}

#[actions]
impl Folder {
    #[menu(Menu::Friend, "Put in the folder")]
    fn put(&mut self, friend: Friend) {
        self.friends.push(friend.id);
    }
}

fn folder(bar: &mut BarPlan, friends: &[i32], is_open: bool) {
    bar.tab(GAMES, "Games").color(Color::BLUE).holding(friends).open(is_open);
}

#[test]
fn a_folder_is_a_tab_that_holds_friends_and_opens_with_a_click() {
    let mut client = Client::with(Folder { friends: vec![7], is_open: false });
    assert!(client.did(|| FriendBar.arrange(|bar| folder(bar, &[7], false))));
    client.happens(FriendBarClick { tab: GAMES });
    assert!(client.did(|| FriendBar.arrange(|bar| folder(bar, &[7], true))));
    client.forget();
    client.happens(FriendBarClick { tab: 9 });
    assert!(!client.did(|| FriendBar.arrange(|bar| folder(bar, &[7], false))), "another tab does nothing");
}

#[test]
fn the_menu_of_a_friend_changes_the_bar() {
    let mut client = Client::with(Folder::default());
    let alma = client.has_friend("Alma");
    client.choose("Put in the folder", &alma);
    assert!(client.did(|| FriendBar.arrange(|bar| folder(bar, &[alma.id], false))));
}

#[test]
fn an_open_tab_has_its_friends_beside_it_in_its_frame() {
    let client = {
        let mut client = Client::with(Folder { friends: vec![7, 8], is_open: true });
        client.happens(FriendBarClick { tab: 9 });
        client.happens(FriendBarClick { tab: GAMES });
        client.happens(FriendBarClick { tab: GAMES });
        client
    };
    let beside = TabPaint { color: None, frame: Some(Color::BLUE) };
    let games = OwnTab { id: GAMES, name: "Games".into(), held: vec![7, 8], ..OwnTab::default() };
    let tabs = [
        BarTab::Own { tab: games, paint: TabPaint { color: Some(Color::BLUE), ..beside } },
        BarTab::Friend { id: 7, paint: beside },
        BarTab::Friend { id: 8, paint: beside },
    ];
    assert!(client.did(|| FriendBar.set_tabs(&tabs)));
}

#[plugin]
struct Badges {
    icon: Option<Icon>,
    seen: Vec<i32>,
}

#[actions]
impl Badges {
    #[menu(Menu::Friend, "Choose an icon")]
    #[window("Icons")]
    fn chooser(&mut self, ui: &mut Ui, friend: Friend) {
        ui.text(&friend.name);
        if ui.icon("Icon", &mut self.icon, &[Icon::furni("throne"), Icon::badge("ACH_Login1")]).changed() {
            self.seen.push(friend.id);
        }
    }
}

#[test]
fn a_window_of_a_menu_is_told_who_it_was_opened_on() {
    let mut client = Client::with(Badges::default());
    let (alma, nico) = (client.has_friend("Alma"), client.has_friend("Nico"));
    client.choose("Choose an icon", &alma);
    assert!(client.open(Badges::CHOOSER).shows("Alma"));
    client.choose("Choose an icon", &nico);
    assert!(client.open(Badges::CHOOSER).shows("Nico"), "on somebody else it goes on open");
    client.choose("Choose an icon", &nico);
    assert!(!client.is_open(Badges::CHOOSER), "on the same one it closes");
}

#[test]
fn the_player_chooses_an_icon_or_none_or_brings_a_furni() {
    let mut client = Client::with(Badges::default());
    let alma = client.has_friend("Alma");
    client.choose("Choose an icon", &alma);
    client.open(Badges::CHOOSER).click_slot(2);
    assert_eq!(client.plugin().icon, Some(Icon::badge("ACH_Login1")));
    client.open(Badges::CHOOSER).click_slot(0);
    assert_eq!((client.plugin().icon.clone(), client.plugin().seen.len()), (None, 2));
    let lamp = FurniClass { code: "lamp".into(), ..FurniClass::default() };
    client.open(Badges::CHOOSER).drop_on_slot(0, Carried::Furni(lamp));
    assert_eq!(client.plugin().icon, Some(Icon::furni("lamp")));
}

#[test]
fn what_is_said_of_a_tab_arrives_as_it_was_said() {
    #[plugin]
    struct Painter;

    #[actions]
    impl Painter {
        /// Arranges the bar.
        #[command("paint")]
        fn paint(&mut self) {
            FriendBar.arrange(|bar| {
                bar.friend(3).color(Color::RED);
                bar.rest().frame(Color::PINK);
                bar.tab(4, "Notes").number(12).tip("Read them").holding_the_rest();
            });
        }
    }

    let mut client = Client::with(Painter);
    client.command("paint");
    let paint = |color, frame| TabPaint { color, frame };
    let notes =
        OwnTab { id: 4, name: "Notes".into(), tip: "Read them".into(), number: Some(12), holds_the_rest: true, ..OwnTab::default() };
    let tabs = [
        BarTab::Friend { id: 3, paint: paint(Some(Color::RED), None) },
        BarTab::Rest { paint: paint(None, Some(Color::PINK)) },
        BarTab::Own { tab: notes, paint: TabPaint::default() },
    ];
    assert!(client.did(|| FriendBar.set_tabs(&tabs)));
}

#[test]
fn a_timer_arranges_the_bar_without_being_allowed_to_act_by_itself() {
    #[plugin]
    struct Turning;

    #[actions]
    impl Turning {
        #[every(Duration::from_secs(5))]
        fn turn(&mut self) {
            FriendBar.arrange(|bar| _ = bar.rest());
        }
    }

    let mut client = Client::with(Turning);
    client.wait(Duration::from_secs(5));
    assert!(client.did(|| FriendBar.arrange(|bar| _ = bar.rest())));
}

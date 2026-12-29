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
    bar.tab(GAMES, "Games").color(Color::BLUE).frame(Color::BLUE).holding(friends);
    for friend in friends.iter().filter(|_| is_open) {
        bar.friend(*friend).frame(Color::BLUE);
    }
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

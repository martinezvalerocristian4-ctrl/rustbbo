# Places

A place is where a method of your plugin appears. Write it over the method, inside `#[actions]`:

```rust
#[plugin]
struct Waver;

#[actions]
impl Waver {
    /// Waves to everybody.
    #[key(Key::F6)]
    #[command("wave")]
    #[menu(Menu::Me, "Wave")]
    #[toolbar("icon.png", "Wave")]
    fn wave(&mut self) {
        Expression::Wave.show();
    }
}
```

One method, four ways to run it. Mix them as you want.

## A key

```rust
#[key(Key::F6)]
#[key(Modifier::Ctrl, Key::B)]
fn go_home(&mut self) {
    Room.go_home();
}
```

A key goes alone or with one of Ctrl, Alt and Shift. A letter needs Ctrl or Alt: alone it is written in the chat, so it
does not compile. The player can change the key in the page of your plugin.

A key only runs one plugin. The one whose key the player chose goes first, then the client, and then the plugin that was
installed first. The player reads it in the page of the one that is left without the key. A key with a condition,
`#[key(Key::F6, if self.is_on)]`, is free for the others while the condition is not met.

## A command

```rust
/// Copies the look of somebody.
#[command("clone")]
fn copy_look(&mut self, user: User) {
    user.copy_look();
}
```

`:clone Pip` runs it. The name is one lower case word, without the colon. The line with `///` is shown when the
commands are listed.

What the method receives decides what has to be written behind it:

| It receives | What is written |
|---|---|
| `User` | the name of a user of the room. Nothing means the one that is selected |
| `Friend` | the name of a friend |
| `Bot`, `Pet` | the name of one of the room |
| `Furni` | the name, the code or the number of one of the room. Nothing means the one that is selected |
| `FurniClass` | the name or the code of any furni of the hotel |
| `Tile` | two numbers |
| `Color` | its name in English, such as `red`, or its code: `#ff8000` |
| `i32`, `u32`, `u64`, `usize`, `u8`, `f32` | a number |
| `String` | everything that is left |
| `Option<…>` | the same, or nothing |

You can ask for several. This one takes `:remind 5 The oven`:

```rust
/// Reminds you of something after some minutes.
#[command("remind")]
fn remind(&mut self, minutes: u64, what: String) {
    Clock.after(Duration::from_mins(minutes), move |_: &mut Self| Notifications.show(what));
}
```

The `String` goes last, because it takes the rest of the line. So do a `Bot`, a `Pet` and a `Furni`, whose names can have
several words.

When what is written does not fit, the method does not run and the player reads how it is written: `:remind <minutes> <what>`.
Those are the names of what your method receives, so choose words a player understands, and
[translate them](assets.md#languages) too.

If the client already has a command with that name, yours takes its place. Leave `:dev` and `:try` alone: they are
the ones of [Developer mode](trying.md).

## A menu

```rust
#[menu(Menu::User, "Copy the look")]
fn copy_look(&mut self, user: User) {
    user.copy_look();
}
```

The menus are `User`, `Me`, `Bot`, `Pet` and `Furni`. The method receives the one it was opened on. A `String` receives
its name, so the same method can be in all of them.

## An icon in the bottom bar

```rust
#[toolbar("icon.png", "Say hello")]
fn hello(&mut self) {
    Chat.say("Hello");
}
```

The picture is a file of `images/`. The text is shown while the pointer is over it.

`active = …` lights the icon while something is on:

```rust
#[plugin]
struct Statue {
    is_still: bool,
}

#[events]
impl Events for Statue {
    fn walk(&mut self, step: &mut Walk) {
        if self.is_still {
            step.cancel();
        }
    }
}

#[actions]
impl Statue {
    #[toolbar("icon.png", "Stand still", active = self.is_still)]
    fn toggle(&mut self) {
        self.is_still = !self.is_still;
    }
}
```

`count = …` writes a number on the icon, and nothing when it is 0:

```rust
#[plugin]
struct Mentions {
    #[skip]
    unread: u32,
}

#[events]
impl Events for Mentions {
    fn chat(&mut self, line: &mut Line) {
        if Me.about().is_some_and(|me| line.contains(&me.name)) {
            self.unread += 1;
        }
    }
}

#[actions]
impl Mentions {
    #[toolbar("icon.png", "Your mentions", count = self.unread)]
    fn read(&mut self) {
        self.unread = 0;
        Page::ChatHistory.open();
    }
}
```

## The friend bar

The friends of the bar at the bottom can go in folders. This one keeps them all in one, which opens and closes with a click:

```rust
#[plugin]
struct Tidy {
    is_open: bool,
}

#[events]
impl Events for Tidy {
    fn settings_changed(&mut self) {
        let friends = FriendFolder {
            id: 1,
            name: "Friends".into(),
            color: Color::BLUE,
            is_open: self.is_open,
            has_the_rest: true,
            ..FriendFolder::default()
        };
        FriendBar.set_folders(&[friends]);
    }

    fn friend_folder_clicked(&mut self) {
        self.is_open = !self.is_open;
    }
}
```

A folder is a tab of the bar with its name, its colour, its icon and how many of its friends are online. While it is open,
its friends are next to it, inside a frame of its colour. While it is closed, it shows their news, such as a game or an
achievement.

`friends` has the account numbers of those it holds. The friends that are in no folder go after the folders, or in the one
with `has_the_rest`.

`FriendBar.set_folder_button(Some(image!("icon.png")), "Put in a folder")` adds a button to the card of each friend. It
opens the list of folders, without the one with `has_the_rest`, and `friend_folder_chosen` says which one was chosen.

Nothing changes by itself after a click or a choice: call `set_folders` again with the folders as they are now. With an
empty list, or when the plugin stops, the bar goes back to normal. There can be 12 at most. If two plugins have folders,
the bar shows those of the plugin that added them last.

It needs the permission `friends`. [Put your friends in folders](recipes.md#put-your-friends-in-folders) is a whole plugin
that does it.

## A window

```rust
#[window("Tiles", width = 260)]
#[command("tiles")]
fn tiles(&mut self, ui: &mut Ui) {
    ui.text(format!("{} tiles in this room", Room.tiles().len()));
}
```

The method draws it. Its other places, such as the command here, open and close it. From the code, use the name of the
method in capitals: `Self::TILES.open()` and `Self::TILES.close()`.

A window that has no other place, because another method opens it, is not in the page of your plugin: a player would open it
with nothing to show.

The window is as high as what it has. `height = 400` gives it a fixed height and `resizable = true` lets the player
change its size. The client remembers where the player left it.

[Windows](windows.md) tells what can go inside.

## Panels

A panel is a part of the information of who or what is selected, or of a window of the client:

```rust
#[panel(Panel::User, "Points")]
fn points(&mut self, ui: &mut Ui, user: User) {
    ui.text(format!("{} has {} points", user.name, user.achievement_points));
}
```

| | |
|---|---|
| `Panel::User` | inside the information of a user, while they are selected. It can receive the `User` |
| `Panel::Pet`, `Panel::Bot` | the same for a pet or a bot. It can receive the `Pet` or the `Bot` |
| `Panel::Furni` | inside the information of a furni of the floor, while it is selected. It can receive the `Furni` |
| `Panel::Side` | always, in the column on the right |
| `Panel::Bottom` | always, in a strip over the chat box that the player can move, fold to a small tab and turn to have it vertical. A `ui.title` is written above it, a `ui.separator` is a line, a `ui.grid` of slots has its rows as columns when it is vertical, and a `ui.group` goes in a tab joined to it. With several tabs, the open one is a `ui.group` and the others are `ui.tab_behind("…")`. `ui.frame(color)` paints it |
| `Page::Friends`, or any other `Page` | at the end of that window of the client, while it is open. In `Page::Profile` it can receive the `User` |

The window grows to make room for it. When the screen has no more room, what you draw scrolls. The information of who is
selected leaves you 170 pixels, so keep it short there.

```rust
#[panel(Page::FloorEditor, "Measures")]
fn measures(&mut self, ui: &mut Ui) {
    if let Some(room) = Room.info() {
        ui.text(format!("{} by {}", room.width, room.length));
    }
}
```

A panel is added to a window. It cannot change, cover or take away what the client has there. The camera and the two books,
`Page::SafetyBook` and `Page::RuleBook`, have no room for one, and in `Page::Settings` it is a page of its own.

## Settings

```rust
#[settings]
fn options(&mut self, ui: &mut Ui) {
    ui.text("Nothing to choose yet");
}
```

What it draws appears in the page of your plugin, in the window of the plugins. `#[tab(Page::Settings, "Night light")]`
puts it in the settings of the client instead.

## Over the room

`#[overlay]` draws over the room. It is explained in [The room](room.md#drawing-over-the-room).

## Every so often

```rust
#[every(Duration::from_secs(60))]
fn look_at_the_clock(&mut self) {
    if Clock.now().minute == 0 {
        Sound::CuckooClock.play();
    }
}
```

It runs once when the plugin starts and then each time that much passes. The shortest time is a tenth of a second. For
something that starts and stops, or that acts [in the name of the player](asking.md#in-the-name-of-the-player), use
[a timer](asking.md#timers).

## Only sometimes

`if` at the end of a place takes it away while it makes no sense:

```rust
#[plugin]
struct Friendly {
    is_on: bool,
}

#[actions]
impl Friendly {
    #[menu(Menu::User, "Ask to be friends", if self.is_on && !user.is_friend)]
    fn ask(&mut self, user: User) {
        user.ask_as_friend();
    }
}
```

The condition can use `self` and what the method receives. `#[overlay(if self.is_on)]` does not even run while it is
false. A window, `#[settings]` and `#[every]` take no condition: use an `if` inside the method.

## Asking the player first

```rust
/// Leaves the room.
#[command("bye")]
#[confirm("Do you want to leave?")]
fn leave(&mut self) {
    Room.leave();
}
```

`#[confirm("…")]` runs the method only after a yes. `#[ask("…")]` opens a field to write what the method receives, when
it was not given:

```rust
/// Changes your motto.
#[command("motto")]
#[ask("What should your motto say?")]
fn motto(&mut self, words: String) {
    Me.change_motto(&words);
}
```

When the method receives several things, it asks for the last one. Here a menu gives the user, `:tell Pip` too, and the text
is asked for. `:tell Pip see you later` does not ask anything:

```rust
/// Whispers something to somebody.
#[menu(Menu::User, "Tell something")]
#[command("tell")]
#[ask("What do you want to tell?")]
fn tell(&mut self, user: User, text: String) {
    user.whisper(&text);
}
```

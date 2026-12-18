//! Picks the message to reply to from the keyboard, like Equicord's QuickReply: Ctrl+Up replies
//! to the newest message in the open channel and each press after that to the one above it,
//! Ctrl+Down goes back down, and past the newest message it cancels the reply.
//!
//! The message being replied to gets a blurple tint. Editing with Ctrl+Shift+Up/Down needs
//! Discord's message editor, which plugins can't open.

mod update;

use std::cell::{
   Cell,
   RefCell,
};

use exports::sunbird::plugin::ui_handler::Event;
use sunbird::plugin::{
   discord_write,
   host::{
      current_user,
      defer,
      sleep,
   },
   json::{
      Kind,
      Value,
   },
   log::{
      Level,
      write,
   },
   types::Place,
   ui::{
      Decorator,
      Mounted,
      Rendered,
      Shortcut,
      add_shortcut,
      current_place,
      decorate,
      toast,
   },
};
use sunbird_sdk::Decoration;

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "ping",
      title = "Ping by default",
      description = "Whether a reply picked with the keyboard mentions its author, which you can still \
                     change in the reply bar. Never for your own messages.",
      default = true
   )]
   ping: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, sunbird_sdk::Tag)]
enum Hook {
   Older,
   Newer,
   Marker,
   Update,
}

/// Discord's blurple.
const TINT: u32 = 0xFF58_65F2;
/// How often a reply picked here is checked, to drop its tint once it's sent or cancelled.
const WATCH_MS: u32 = 1000;

thread_local! {
   /// The shortcuts, held for as long as the plugin runs.
   static SHORTCUTS: RefCell<Vec<Mounted>> = const { RefCell::new(Vec::new()) };
   static MARKER: RefCell<Option<Decorator>> = const { RefCell::new(None) };
   /// The message the tint is on.
   static MARKED: Cell<Option<u64>> = const { Cell::new(None) };
   /// Bumped for each pick, so only the newest one's watch keeps running.
   static PICK: Cell<u64> = const { Cell::new(0) };
   /// Set once Discord refuses a command, which it does for all of them from 2.0.101321.
   static REFUSED: Cell<bool> = const { Cell::new(false) };
}

/// Moves the tint to `id`.
fn mark(id: Option<u64>) {
   let old = MARKED.replace(id);
   if old == id {
      return;
   }
   MARKER.with_borrow(|marker| {
      if let Some(marker) = marker {
         for changed in [old, id].into_iter().flatten() {
            marker.invalidate(Some(changed));
         }
      }
   });
}

/// Follows the reply bar until the reply is sent, cancelled or replaced, and moves the tint with
/// it.
async fn watch(channel: u64, pick: u64) {
   loop {
      sleep(WATCH_MS).await;
      if PICK.get() != pick {
         return;
      }
      let current = replying_to(channel).await;
      if PICK.get() != pick {
         return;
      }
      mark(current);
      if current.is_none() {
         return;
      }
   }
}

/// A message that can be replied to: sent, so it has its real id.
struct Message {
   id:     u64,
   author: u64,
}

fn id(value: &Value, key: &str) -> Option<u64> {
   value.get(key).and_then(|found| found.unsigned())
}

async fn command(name: &str, args: String) -> Option<Value> {
   if REFUSED.get() {
      return None;
   }
   match discord_write::command(name.to_owned(), args).await {
      Ok(reply) => Value::parse(&reply),
      Err(err) => {
         refused(name, &err);
         None
      },
   }
}

/// Turns the shortcuts off the first time Discord refuses a command, rather than failing on
/// every press. Discord 2.0.101321 dropped the commands this plugin reads and sets replies
/// through.
fn refused(name: &str, err: &str) {
   if REFUSED.replace(true) {
      return;
   }
   write(Level::Warn, &format!("{name}: {err}, turning the shortcuts off"));
   SHORTCUTS.with_borrow_mut(Vec::clear);
   PICK.set(PICK.get() + 1);
   mark(None);
   toast("Quick Reply doesn't work on this Discord build yet, so its shortcuts are off.");
}

/// The channel's loaded messages that can be replied to, oldest first.
async fn messages(channel: u64) -> Vec<Message> {
   let Some(listed) = command("get_messages", format!(r#"{{"channel_id":"{channel}"}}"#)).await
   else {
      return Vec::new();
   };
   if listed.kind() != Kind::Array {
      return Vec::new();
   }
   let mut messages = listed
      .items()
      .iter()
      .filter(|message| {
         message.get("state").and_then(|state| state.text()).as_deref() == Some("Sent")
      })
      .filter_map(|message| {
         Some(Message {
            id:     id(message, "id")?,
            author: id(message, "author_id")?,
         })
      })
      .collect::<Vec<_>>();
   messages.sort_by_key(|message| message.id);
   messages
}

/// The message the channel's reply bar replies to, if it shows one.
async fn replying_to(channel: u64) -> Option<u64> {
   let pending = command(
      "get_pending_reply",
      format!(r#"{{"channel_id":"{channel}"}}"#),
   )
   .await?;
   id(&pending, "message_id")
}

/// Where a press moves the reply in `count` messages, from `at`, the index of the one replied to.
/// `None` cancels the reply.
fn next(at: Option<usize>, count: usize, older: bool) -> Option<usize> {
   match (at, older) {
      // Starting, or the reply is to a message that isn't loaded any more.
      (None, true) => count.checked_sub(1),
      (None, false) => None,
      (Some(at), true) => Some(at.saturating_sub(1)),
      (Some(at), false) => (at + 1 < count).then_some(at + 1),
   }
}

async fn step(older: bool, place: Place) {
   if REFUSED.get() {
      return;
   }
   let Some(channel) = place.channel.or_else(|| current_place().channel) else {
      return;
   };
   let messages = messages(channel).await;
   let current = replying_to(channel).await;
   let at = current.and_then(|current| messages.iter().position(|message| message.id == current));
   if current.is_none() && !older {
      return;
   }
   let target = next(at, messages.len(), older).map(|at| &messages[at]);
   let pick = PICK.get() + 1;
   PICK.set(pick);
   mark(target.map(|message| message.id));
   let reply = match target {
      Some(message) => {
         let own = current_user() == Some(message.author);
         format!(
            r#"{{"message_id":"{}","author_id":"{}","should_mention":{},"show_mention_toggle":{},"swiped":false}}"#,
            message.id,
            message.author,
            !own && Options::load().ping,
            !own,
         )
      },
      None => "null".to_owned(),
   };
   command(
      "set_pending_reply",
      format!(r#"{{"channel_id":"{channel}","reply":{reply}}}"#),
   )
   .await;
   if target.is_some() {
      watch(channel, pick).await;
   }
}

fn hold(hook: Hook, key: &str) -> bool {
   let shortcut = Shortcut {
      key:   key.to_owned(),
      ctrl:  true,
      shift: false,
      alt:   false,
   };
   match add_shortcut(hook.into(), &shortcut) {
      Ok(held) => {
         SHORTCUTS.with_borrow_mut(|held_all| held_all.push(held));
         true
      },
      Err(err) => {
         write(Level::Warn, &format!("Ctrl+{key}: {}", err.name()));
         false
      },
   }
}

struct QuickReply;

#[sunbird_sdk::plugin(
   platform: "desktop",
   tags: Hook,
   settings: Options,
   grants: [discord_write, http],
   description: "Reply to messages from the keyboard with Ctrl+Up and Ctrl+Down, like QuickReply",
   version: "0.2.2",
   author: "verstummter",
   // 0.7.0, the first Sunbird that takes arrow keys as shortcuts and draws the reply bar
   // straight after a plugin sets it.
   min_sunbird: "2026.12.06.0103",
)]
impl Plugin for QuickReply {
   async fn init() -> Result<(), String> {
      let held = hold(Hook::Older, "up") & hold(Hook::Newer, "down");
      match decorate(Hook::Marker.into(), Decoration::MessageContent.name(), 0) {
         Ok(marker) => MARKER.set(Some(marker)),
         Err(err) => write(Level::Warn, &format!("tint: {}", err.name())),
      }
      if !held {
         // Without Sunbird's GPUI key hook, which Discord updates can take away, shortcuts are
         // letters and digits only.
         toast("Quick Reply needs a newer Sunbird for its Ctrl+Up and Ctrl+Down shortcuts.");
      }
      defer(Hook::Update.into(), 0);
      Ok(())
   }

   async fn deferred(_tag: Hook, _id: u64) {
      update::check("quick-reply", "Quick Reply").await;
   }

   async fn setting_changed(_key: OptionsKey, _options: Options) {}

   async fn ui_event(tag: Hook, event: Event, place: Place) {
      if matches!(event, Event::Press) && matches!(tag, Hook::Older | Hook::Newer) {
         step(tag == Hook::Older, place).await;
      }
   }

   fn render(_tag: Hook, id: u64) -> Option<Rendered> {
      (MARKED.get() == Some(id)).then(|| {
         Rendered {
            pieces: Vec::new(),
            tint:   Some(TINT),
         }
      })
   }
}


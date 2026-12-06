//! Picks the message to reply to from the keyboard, like Equicord's QuickReply: Ctrl+Up replies
//! to the newest message in the open channel and each press after that to the one above it,
//! Ctrl+Down goes back down, and past the newest message it cancels the reply.
//!
//! Desktop Discord only takes replies here. Editing with Ctrl+Shift+Up/Down, and scrolling to the
//! message, need the chat pane, which Sunbird doesn't reach from a shortcut yet.

use std::cell::RefCell;

use exports::sunbird::plugin::ui_handler::Event;
use sunbird::plugin::{
   discord_write,
   host::current_user,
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
      Mounted,
      Shortcut,
      add_shortcut,
      current_place,
      toast,
   },
};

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
}

thread_local! {
   /// The shortcuts, held for as long as the plugin runs.
   static SHORTCUTS: RefCell<Vec<Mounted>> = const { RefCell::new(Vec::new()) };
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
   match discord_write::command(name.to_owned(), args).await {
      Ok(reply) => Value::parse(&reply),
      Err(err) => {
         write(Level::Warn, &format!("{name}: {err}"));
         None
      },
   }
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
   let Some(channel) = place.channel.or_else(|| current_place().channel) else {
      return;
   };
   let messages = messages(channel).await;
   let current = replying_to(channel).await;
   let at = current.and_then(|current| messages.iter().position(|message| message.id == current));
   if current.is_none() && !older {
      return;
   }
   let reply = match next(at, messages.len(), older).map(|at| &messages[at]) {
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
   grants: [discord_write],
   description: "Reply to messages from the keyboard with Ctrl+Up and Ctrl+Down, like QuickReply",
   version: "0.1.1",
   author: "verstummter",
   // 0.7.0, the first Sunbird that takes arrow keys as shortcuts and draws the reply bar
   // straight after a plugin sets it.
   min_sunbird: "2026.12.06.0103",
)]
impl Plugin for QuickReply {
   async fn init() -> Result<(), String> {
      let held = hold(Hook::Older, "up") & hold(Hook::Newer, "down");
      if !held {
         // Without Sunbird's GPUI key hook, which Discord updates can take away, shortcuts are
         // letters and digits only.
         toast("Quick Reply needs a newer Sunbird for its Ctrl+Up and Ctrl+Down shortcuts.");
      }
      Ok(())
   }

   async fn setting_changed(_key: OptionsKey, _options: Options) {}

   async fn ui_event(tag: Hook, event: Event, place: Place) {
      if matches!(event, Event::Press) {
         step(tag == Hook::Older, place).await;
      }
   }
}


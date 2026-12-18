# quick-reply

A [Sunbird](https://github.com/sunbird-tools/sunbird) plugin to pick the message you're replying to from the keyboard. Ported from Equicord's QuickReply.

- **Ctrl+↑** replies to the newest message in the open channel, and each press after that moves the reply one message up
- **Ctrl+↓** moves it back down, and on the newest message it cancels the reply
- if you started a reply yourself, the shortcuts carry on from that message
- the message you're replying to gets a blurple tint, straight away on each press (Discord's own highlight often shows late or not at all)
- pings the author by default (never on your own messages), and the toggle in the reply bar still works

## Discord 2.0.101321 and newer

Discord 2.0.101321 removed the commands this plugin uses to read messages and set the reply bar. On those builds it shows a toast and turns its shortcuts off. Older Discord builds work as before.

## Not possible yet

These need things Sunbird doesn't give plugins yet:

- editing your messages with Ctrl+Shift+↑/↓
- scrolling to the message you're replying to when it's off screen
- going further up than the messages Discord has loaded for the channel

## Install

Needs Sunbird 0.7.0 or newer, on desktop (Windows, Linux or macOS). Older builds refuse to load it. Sunbird 0.8.2 refuses it too, so update to 0.8.3 or newer.

On Sunbird 0.7.2 or newer, go to Settings → Sunbird in Discord, choose Add Repository and enter `verstummter/sunbird-plugins`, then install Quick Reply from it. Sunbird then offers its updates.

Or install it from a URL and paste:

```
https://raw.githubusercontent.com/verstummter/quick-reply/main/quick-reply.wasm
```

## Settings

Ping by default.

## Permissions

- `discord-write`: runs Discord's own `get_messages`, `get_pending_reply` and `set_pending_reply` commands on your client, to read the open channel's messages and set the reply bar. Sunbird only hands its client commands to plugins with this permission. The plugin never sends requests to Discord's API.
- `http`: reads the version list in [verstummter/sunbird-plugins](https://github.com/verstummter/sunbird-plugins) once per start, to tell you when a newer version is out

## Building

Needs the nightly in `rust-toolchain.toml`, binaryen's `wasm-opt`, and Sunbird's `plugin-pack`:

```
plugin-pack quick-reply --out .   # writes quick-reply.wasm
```

## License

GPL-3.0, see [LICENSE](LICENSE).

# quick-reply

A [Sunbird](https://github.com/sunbird-tools/sunbird) plugin to pick the message you're replying to from the keyboard. Ported from Equicord's QuickReply.

- **Ctrl+↑** replies to the newest message in the open channel, and each press after that moves the reply one message up
- **Ctrl+↓** moves it back down, and on the newest message it cancels the reply
- if you started a reply yourself, the shortcuts carry on from that message
- pings the author by default (never on your own messages), and the toggle in the reply bar still works

## Not possible yet

These need things Sunbird doesn't give plugins yet:

- editing your messages with Ctrl+Shift+↑/↓
- highlighting the message you're replying to, and scrolling to it when it's off screen
- going further up than the messages Discord has loaded for the channel

## Install

Desktop only (Windows, Linux or macOS). It needs a Sunbird that lets plugins use the arrow keys as shortcuts, which isn't released yet ([sunbird#499](https://github.com/sunbird-tools/sunbird/pull/499)). On older builds it loads but tells you the shortcuts aren't available.

In Discord go to Settings → Sunbird, choose to install a plugin from a URL and paste:

```
https://raw.githubusercontent.com/verstummter/quick-reply/main/quick-reply.wasm
```

## Settings

Ping by default.

## Permissions

- `discord-write`: runs Discord's own `get_messages`, `get_pending_reply` and `set_pending_reply` commands on your client, to read the open channel's messages and set the reply bar. Sunbird only hands its client commands to plugins with this permission. The plugin never sends requests to Discord's API.

## Building

Needs the nightly in `rust-toolchain.toml`, binaryen's `wasm-opt`, and Sunbird's `plugin-pack`:

```
plugin-pack quick-reply --out .   # writes quick-reply.wasm
```

## License

GPL-3.0, see [LICENSE](LICENSE).

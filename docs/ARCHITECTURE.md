# Architecture

## Desktop application

React renders the localized Dashboard in the Tauri WebView. Vite builds the frontend. Tailwind CSS and shadcn/ui components provide the interface primitives. Rust owns application state, commands and desktop events. The initial Rust state lives in memory and resets when the process restarts. SQLite is planned for durable settings and module data.

The main window subscribes to desktop events using Tauri capabilities for event subscriptions. The only frontend commands at this stage read the application snapshot and change the session language. Development uses a Vite server bound to the loopback interface.

## Application state events

`get_snapshot`, `set_locale` and the `acc://app/snapshot` event use the same structure:

```json
{ "schemaVersion": 1, "revision": 0, "locale": "en" }
```

Rust serializes state updates under a mutex and increments the revision for each actual change. Revisions are scoped to one process session. The frontend subscribes before requesting a snapshot and applies only strictly newer revisions, so a delayed reply, duplicate event or reordered delivery cannot revert its view.

Future modules can add state and versioned event contracts as consumers appear. Platform-specific monitoring and desktop controls will sit behind Rust interfaces so Linux and macOS can add their own implementations.

## AI Connect

AI Connect is a required module. Its planned flow uses QR pairing on the local network, agent/resource/quota monitoring, notifications and eventually explicitly authorized remote actions. A future adapter can publish an allowlisted snapshot to a paired phone over a protected transport. A reconnect should begin with a fresh snapshot and session identity, since desktop revisions reset at restart.

Pairing should use short-lived, single-use credentials. Keep secrets and device credentials out of snapshots and logs. A phone may receive only the state and actions authorized for its pairing. The foundation has no mobile listener, pairing endpoint or remote commands.

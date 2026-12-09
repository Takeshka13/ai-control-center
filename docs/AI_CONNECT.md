# AI Connect

AI Connect shows Windows and observed AI activity in a phone browser. It is read-only and off at every desktop launch.

## Connect an Android phone

1. Connect the PC and phone to the same trusted Wi-Fi. Open **AI Connect** on the PC and select its Wi-Fi IPv4 interface. The loopback option is for testing on the same PC.
2. Read the HTTP warning, confirm the experimental LAN mode and start the server. The default port is 45827. If it is busy, choose another port or enter 0 and use the address the app displays.
3. Choose **Pair device** and scan the QR code with the Android camera. Open the link in the browser and choose **Continue and request pairing**. If the camera cannot scan the code, use **Copy link** and open the short-lived link directly on the phone.
4. Compare the six-digit number on both devices, then approve on the PC. The phone opens Overview after approval. Use the expand button for the full-screen display and Connection to change language or theme.
5. Use **Revoke access** for one device or confirm **Revoke access for all devices** to revoke sessions and remove their device records. **Stop server** closes the listener and invalidates sessions. Revoked devices and clients returning after a server restart need a new pairing. A fresh pairing link also works in a browser tab already open to AI Connect.

Use the exact displayed HTTP address. If it cannot be reached, verify that the phone is on the same subnet, the router permits peer traffic and Windows Firewall allows the application on the intended network. AI Connect does not modify firewall rules, enable UPnP or forward ports. A Wi-Fi address change requires restarting the server on the new interface.

## Transport and authorization

- The experimental listener uses HTTP/1.1 on one selected private, link-local or loopback IPv4 address. It only accepts peers from the selected subnet. HTTP has no confidentiality, integrity or server authentication. Anyone able to intercept traffic can read the monitoring data, alter the page or steal the session. Use a trusted network. Exact Host and Origin checks protect against browser-origin confusion and DNS rebinding, while the same-origin request header requirement and SameSite cookie protect against cross-site requests.
- The invitation is a random 256-bit value valid for 90 seconds. It appears in a URL fragment so normal HTTP requests omit it. The mobile app removes the fragment on load and sends the invitation only in a POST body after consent. Pairing attempts are bounded per invitation, IP and server. An accepted invitation is consumed and replaced with another random, single-use claim valid for two minutes. Desktop confirmation is required before that claim can create a session. The six-digit code is a check for the human operator.
- An approved client gets a random session cookie scoped to `/api`, marked HttpOnly and SameSite=Strict. The server expires access after eight hours. The cookie travels over plain HTTP in this mode. Cookies are scoped by host and path across ports, so avoid running untrusted endpoints on the same IP. The server stores only digests in memory and checks every protected request and live stream. Revocation and shutdown close streams. No query-string credentials or credential logging are used.
- Static assets and API responses include a restrictive Content Security Policy, no-referrer, nosniff and no-store headers. The mobile React UI renders values as text. The server bounds connections (24), streams (8, one per device), pending approvals (4), request bodies (1.024 KB), header and handler deadlines (5 seconds), and encoded frames (49.152 KB).
- `ai-connect.sqlite3` stores the preferred IPv4 address and port, opaque device IDs, and pairing and last activity timestamps. Revocation deletes device records and terminates the corresponding streams. The schema migration removes older revoked records. Temporary disconnects keep the device record. Normal shutdown updates only existing device records. Credentials and telemetry are excluded from SQLite.

## Data and live updates

The optional AI Doctor summary appears after a full desktop diagnostic in the current app session. It contains overall status, warning count, error count, last-check time and attention flag. Local MCP targets, protocol data, credentials, model metadata, raw logs, reports and diagnostic controls stay off the mobile feed.

`GET /api/events` sends the latest schema-1 snapshot immediately and streams subsequent SSE updates. The frame includes a server-run ID, monotonic revision, server timestamp, interval and the existing schema-1 system and provider projections. A single Tokio watch channel holds the latest frame. A ring contains up to 32 observed events for the current run. Heartbeats run every five seconds. The mobile client detects a missing heartbeat, marks cached values as stale and retries with delays from one to twelve seconds. Staleness uses the measurement timestamp, independently of connection state.

The system projection includes CPU usage, RAM and anonymous GPU/VRAM usage where available. The AI projection includes tool states, counts of observed and active sessions, aggregate resources, recorded token and quota information and anonymous Codex agent relationships where supported. Public model names are allowlisted. Quota observations carry source timestamps and are not recalculated from token counts. Events reflect supported Codex task and MCP outcomes, observed tool status changes and the phone's own connection loss. Unavailable observations remain unavailable.

The projections omit host/user names, prompts, responses, local paths, command arguments, process identifiers, project names, API keys and raw journal content. There is no remote terminal, process control, file access or agent task API.

The optional scheduler field contains only mode and aggregate counts of queued, running, completed and failed or interrupted tasks. It carries no task identifiers or execution details.

### Passport summary

The overview receives an optional read-only summary with the number of unarchived passports, current entries, entries awaiting review and the last update time. Rust computes these four fields from local SQLite after startup and relevant changes, then publishes them over the existing feed. Memory text, secrets, project names, paths, prompts, versions and editing commands stay off the mobile transport.

## PWA and next steps

A web app manifest, icons and a secure-context-only service worker are included. The service worker does not cache telemetry or provide offline monitoring. Regular HTTP on a LAN IP is generally not a secure context on Android. Use the browser or full-screen mode for this stage. Trusted HTTPS and validation of installed PWA behavior on physical devices remain future work.

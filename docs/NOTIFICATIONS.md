# Notifications

Open the bell in the desktop toolbar to read the local history. Filter by category and severity, toggle read status, delete a single item, clear history or open the associated module. Scheduler events can link to their task without putting its title or prompt in the notice. The Dashboard shows the latest items.

The application keeps at most 250 history records in SQLite and remembers up to 2,048 recent deduplication keys independently of read status and deletion. It records scheduler lifecycle, quota, TimeMachine checkpoints, paired or revoked devices and selected provider and system events. Repeated observations of the same provider event or reset window are deduplicated.

Windows notifications are opt-in per group, with global Do Not Disturb and local quiet hours. Quiet hours can cross midnight. These settings affect Windows delivery and keep local history intact. Payloads contain only fixed, localized labels suitable for the lock screen. Windows controls toast presentation and any system-managed sound. App-specific sound and notification actions are outside this implementation.

Windows notification history confirmed task completion delivery with both the main window visible and hidden. Quiet hours and Do Not Disturb retained local history without adding matching Windows notices in the synthetic check. That check lacked a positive Windows delivery control. Popup presentation, sound and independent confirmation of Windows-level suppression remain manual checks.

AI Connect exposes a bounded set of generic task, quota and checkpoint notices in Events. It excludes local identifiers other than anonymous event IDs, project names, paths, prompts, output, secrets and device authorization details. Desktop read state is local. AI Connect continues to use unencrypted local HTTP and its existing authenticated stream.

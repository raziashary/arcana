# Images

Screenshots used by the top-level [README](../../README.md). All were captured from the real release build of the app (Windows, a scratch profile, every role on `claude-cli/claude-haiku-5-5`), not from a mock. Most are frames from the demo recording of 2026-12-07/08, so a small demo cursor shows in some of them.

| File | Shows |
|---|---|
| `demo.gif` | The README loop: a chat edit, the fleet and Graph City |
| `chat-fast-dev.jpg` | Chat in Fast Development on the demo project `C:\demo\tally`, with the Allow prompt |
| `chat-delegate.jpg` | Chat in Delegate mode after it filed tasks #7 and #8 |
| `arcana-panel.jpg` | Arcana tab: worker roster and live monitor while a worker holds #7 |
| `task-board.jpg` | Arcana tab: the task board after QC (#7 in Needs Info, #8 in Done Today) |
| `ide.jpg` | IDE tab with `tally`'s `src/lib.rs` open |
| `recipes.jpg` | Recipes tab |
| `dashboard.jpg` | Dashboard after the fleet run |
| `logs.jpg` | Logs tab (earlier capture) |
| `settings.jpg` | Settings: workspace and egress consent |
| `docs.jpg` | Docs tab (earlier capture) |
| `graph-view.jpg` | Graph tab over this repository (6,820 nodes) |
| `graph-city.jpg` | Graph City over the same graph |
| `diagrams/*.svg` | Hand-written SVG diagrams for the README sections |

The full 3-minute walkthrough that `demo.gif` is cut from is about 55 MB at 1080p, so it is not in the repository: a local render lives in `docs/media/`, which `.gitignore` excludes.

Recapture them when a tab's layout changes. They were taken over a DevTools connection to the app's WebView (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`) and saved as JPEG; no capture script is kept in the repository. Keep commit author lines and real user paths out of every frame.

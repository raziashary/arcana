# Images

Screenshots used by the top-level [README](../../README.md). All were captured from the real release build of the app (Windows, a scratch profile, the repository's own `src/` as the workspace), not from a mock.

| File | Shows |
|---|---|
| `graph-city.jpg` | Graph tab, City view, over the 430-node graph of `src/` |
| `worker-roster.jpg` | Arcana tab: worker roster and live monitor |
| `ide.jpg` | IDE tab with `App.tsx` open |
| `recipes.jpg` | Recipes tab |
| `dashboard.jpg` | Dashboard with no spend yet |
| `logs.jpg` | Logs tab |
| `settings.jpg` | Settings tab |
| `docs.jpg` | Docs tab |

Recapture them when a tab's layout changes. They were taken over a DevTools connection to the app's WebView (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`) and saved as JPEG at quality 85; no capture script is kept in the repository.

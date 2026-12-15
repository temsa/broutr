# broutr on Linux

[Back to broutr](../README.md)

## Try it on Linux

Requires Rust 1.89+ and Cargo to build and the GTK4 runtime for the chooser (on Manjaro: `gtk4`).

```sh
cargo run --locked -- --list
cargo run --locked -- --ask 'https://example.org/'
```

The second command opens the [profile picker](profile-picker.png). **Tap or
click a profile once to open the link.** If you want a private window, set the
checkbox **before** tapping; the suggested profile and checkbox may already be
set from your history. Rows marked **Normal only** cannot open in private mode.
Each row shows the browser’s local system icon beside the profile name, with
its keyboard shortcut at the right. You can scroll without opening anything.

| Keyboard | Action |
| --- | --- |
| `Enter` | Open the focused profile (the top profile has focus initially). |
| `↑` / `↓` | Move between profiles without opening them. |
| `1`–`9` | Open the profile with that number directly, including via the numeric keypad. |
| `P` | Toggle private mode without opening a link. |
| `Tab` / `Shift+Tab` | Move focus between controls. |
| `Esc` | Cancel without opening or recording a choice. |

The picker shows only the scheme, host, and optional port, not the path, query,
fragment, or URL credentials. The original URL is passed as one browser argument.

## Use it for desktop links

```sh
./install.sh
```

This installs the release binary under `~/.local/bin`, a user desktop entry
under `${XDG_DATA_HOME:-$HOME/.local/share}/applications`, and the broutr icon
in the user’s `hicolor` icon theme. It does **not** change defaults. Record
your current handlers first:

```sh
gio mime x-scheme-handler/http
gio mime x-scheme-handler/https
```

On GNOME/Wayland, enable just the two web schemes:

```sh
xdg-mime default broutr.desktop x-scheme-handler/http x-scheme-handler/https
gio mime x-scheme-handler/https
xdg-open 'https://example.org/'
```

Desktop APIs such as GIO and tools such as `xdg-open` normally consult these
URL-scheme associations. They are desktop settings, not Wayland or X11
settings. Apps that call a specific browser binary, honor a custom `$BROWSER`,
or open links in their own embedded browser can bypass them. The chooser does
not change the handler for local HTML files.

To undo, restore each recorded ID with
`xdg-mime default PREVIOUS_ID x-scheme-handler/http` (and separately for
`https`). Then you can delete the installed binary, desktop entry, and icon
(`icons/hicolor/scalable/apps/broutr.svg` under your XDG data directory). Config
and choice records are separate and can be deleted independently.

## Profiles and rules

Run `~/.local/bin/broutr --list` to see your target IDs. Discovery uses
Firefox's `profiles.ini` and each profile's compatibility metadata to identify
Firefox vs. Nightly. When `sqlite3` is on `PATH`, the chooser also reads the
names and paths of profiles created through Firefox’s newer profile picker.
These are read-only queries and work while Firefox is running; if a profile
group cannot be read, the chooser still lists the legacy profiles. On Manjaro,
`sqlite3` is provided by the `sqlite` package. Discovery includes a local
Nightly under `~/.local/opt/firefox-nightly`. Chromium, Chrome, and Brave profiles are read
from their `Local State` metadata when the corresponding binary is on `PATH`.
It does not read browser history or cookies. For profiles with ambiguous
Firefox installation metadata, portable browser layouts, or other browsers,
add a custom target instead of relying on discovery.

Optional config: `${XDG_CONFIG_HOME:-$HOME/.config}/broutr/config.json`.
Replace the sample target IDs and paths with yours:

```json
{
  "record_choices": false,
  "targets": [
    {
      "id": "work",
      "label": "Firefox · Work",
      "command": ["firefox", "--profile", "/absolute/path/to/work-profile", "--new-tab"],
      "private_command": ["firefox", "--profile", "/absolute/path/to/work-profile", "--private-window"]
    }
  ],
  "rules": [
    {"host": "docs.example.org", "path_regex": "^/team/", "target": "work", "mode": "auto"},
    {"host_regex": "(^|\\.)example\\.org$", "target": "work", "mode": "suggest"}
  ]
}
```

- Custom commands receive the URL as the last argument. There is no shell
  expansion: use an absolute profile path, not `~` or `$HOME`. Custom IDs can
  replace discovered IDs. Set `"discover": false` to use only custom targets.
  An optional `icon` overrides the row icon with a system theme name (e.g.
  `firefox`) or an absolute local icon file path. Unknown browsers use a generic
  browser icon; artwork is never fetched from the link being opened.
  Give custom targets a `private_command` to enable private mode. If it is
  missing, a checked private option cannot open that profile. broutr never
  substitutes the normal command for a private request.
- Rules are evaluated in order. All supplied match fields must match. `host`
  matches the hostname (not its subdomains); `host_regex` and `path_regex` use
  Rust regex syntax. The path is percent-encoded and excludes query/fragment.
  `source` matches a caller-supplied ID from `--from APP`; desktop invocations
  usually do not supply a reliable original app ID.
- The first match wins. `suggest` (the default) puts a marked suggestion at the top but still
  asks; `auto` skips the dialog. No match or an unavailable target means ask.
  Use `--ask` to require confirmation on any direct invocation, or `--preview`
  to see the action and optional target without opening the URL.

## Suggestions from your choices

With choice recording enabled, broutr uses confirmed choices to preselect a
**profile and private-window setting together**. The dialog explains the match
and lets you change either setting. History never opens a link automatically.
Explicit rules take priority; an unavailable rule target still means ask.
`broutr --preview URL` shows the suggestion and its reason without recording
anything. Set `"history_suggestions": false` to keep logging without using
history or recording path/owner fingerprints.

- On ordinary sites, a matching first path segment takes priority over an
  exact-site default (same scheme, hostname, and port).
- On shared hosts such as GitHub, GitLab, Bitbucket, Slack, and Azure DevOps,
  broutr separates workspace paths. Seeing one organization's links does not
  teach a default for other organizations on that provider. On services such
  as Google Docs, a document ID is not a reliable ownership signal, so broutr
  abstains unless you declare an owner scope. It never fetches a page or
  guesses that two domains belong to the same company by name alone.
- To link known sites or paths across domains, add `owner_scopes` to your
  config. Hosts match exactly. Path prefixes match whole segments; the longest
  match wins. These mappings identify a context, **not** a fixed browser:

  ```json
  "owner_scopes": [
    {"owner": "work", "host": "docs.example.org"},
    {"owner": "work", "host": "github.com", "path_prefix": "/example-team"}
  ]
  ```

  After you confirm choices in a mapped context, broutr can suggest that pair
  on another matching site. A more specific correction takes precedence.
- broutr considers up to eight recent confirmations per scope in the last
  1 MiB of the local choice log. It requires at least two agreeing choices,
  at least 80% agreement, and agreement with the latest choice. Otherwise it
  leaves the picker at its ordinary default. It never substitutes a normal
  launch for a learned private choice if the profile cannot launch privately.

### Reopening a link after a mistake

With recording and history suggestions enabled, broutr checks the last confirmed handoff of the **exact same link**, including its query and fragment. Opening a different URL on the same host is not a correction. Neither cancellation, preview, nor an automatic rule creates training evidence.

- Change profile, browser, or private mode within 60 seconds: the earlier vote is ignored. The new one counts once, not twice. Switching repeatedly follows the chain. Choosing the same destination again is an ordinary confirmation.
- From 60 to 300 seconds the earlier vote's weight increases linearly from zero to one. At three minutes it counts half. At five minutes and beyond, both picks count fully. The two-confirmation minimum and 80% weighted agreement still apply.
- Both rows remain in `choices.jsonl`. New learning rows include a random `event_id`. A likely correction links back via `correction_of` and `retry_seconds`. For offline training, apply `clamp((retry_seconds - 60) / 240, 0, 1)` to that **earlier** event. Older rows without these fields retain full weight.
- A separate private `recent.json` beside the log holds up to 64 keyed exact-link fingerprints, target IDs, modes, random event IDs and timestamps. Expired entries cannot match and are pruned on the next learning write, not by a background timer. No raw URL is stored. To erase local learning data, remove `choices.jsonl`, `history.key`, and `recent.json` together.

## Collect examples for a decision model

Enable `"record_choices": true` only if you want to collect training examples.
Confirmed picks are appended after the browser command starts to
`${XDG_STATE_HOME:-$HOME/.local/state}/broutr/choices.jsonl`:

```json
{"version":1,"scheme":"https","host":"docs.example.org","source":"org.example.App","target":"work","private":true,"suggested":"work"}
```

`target` is the profile chosen. `private` records whether the user checked
**Open in a private window**; treat it as `false` if absent in older records.
Logging still applies to private choices when enabled. `suggested` is
present when a rule or history recommended a profile. `suggestion_source` and
`suggested_private` distinguish that recommendation from the actual choice.
Non-default ports are recorded as `port`. New rows can include `path_key` and
`owner_key`: keyed HMAC-SHA256 fingerprints, not raw paths or organization
names. Earlier records still contribute site-level evidence where appropriate;
there is no attempt to reconstruct their paths. The key is generated locally
in `history.key`, next to `choices.jsonl`, on a confirmed launch that needs
one. Keep it private; do not share it with a dataset export. Fingerprints
still reveal which rows share a context. The log contains no full URL, raw
path, query, fragment, URL credentials, page content, or browser history. It can still reveal private hostnames and local target IDs.
It is local, with private file permissions and no automatic retention; disable
recording or delete the file whenever needed. Cancels, previews, and automatic
opens are not training examples. The log is ready for offline analysis or
training; no LLM is wired into the live chooser.

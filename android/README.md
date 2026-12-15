# broutr for Android

A small native Android companion to the Linux picker. It handles `ACTION_VIEW` for HTTP and HTTPS and `ACTION_SEND` for a single web URL in `EXTRA_TEXT` (`text/plain`). Tap a browser's system icon/name to forward the original URL to that specific app. Back or Cancel dismisses the picker without opening anything.

## Install the release

Download the release-signed APK from https://github.com/temsa/broutr/releases. If you installed the earlier LAN **debug** build, Android will not install the public build over it: uninstall the debug app first. This deletes its local choices and settings; the public and debug signing keys deliberately differ. Subsequent public releases use the same release signer.

## Build and install

Requires Android 7.0 (API 24) or later on the device. Build with JDK 17+ and Android SDK Platform 35 and Build Tools 36.0.0, or import this directory into Android Studio. Set `ANDROID_HOME` or configure `local.properties` with `sdk.dir`. From this directory:

```sh
./gradlew testDebugUnitTest assembleDebug
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

This produces a locally signed **debug** build, not a Play Store release. The wrapper verifies the Gradle distribution checksum. The app uses Java and Android framework widgets, with no third-party runtime libraries, daemon, network permission, or requirement for Rust/GTK on the device. Linux installation is independent.

## Use it

- **Default handler:** open broutr from the launcher and tap **Choose default browser**. Confirm in Android's system prompt (Android 10+), or select it under **Settings → Apps → Default apps → Browser app**. Choose your previous browser in the same settings to undo.
- **Without changing defaults:** share a single HTTP(S) URL as plain text and select **broutr**. Free-form messages containing a link, file shares, arbitrary `intent://` payloads and custom schemes are not supported.
- **From another app:** send an `ACTION_VIEW` with the URL as the intent data. Verified App Links, embedded WebViews, Custom Tabs and intents explicitly targeting another app can bypass the default-browser picker.

For smoke testing without changing the current default (run from an attached device's development machine):

```sh
adb shell am start -a android.intent.action.VIEW -c android.intent.category.BROWSABLE -d https://example.org/path -p app.broutr.android
adb shell am start -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT https://example.org/shared -p app.broutr.android
```

## Platform boundaries

The chooser displays only the origin. It discovers general web handlers visible in the current Android user/work profile, not domain-specific apps or broutr itself. It sends a fresh, explicit `ACTION_VIEW` with the original URL and does not forward the caller's extras or URI grants. If there are no eligible browsers, or the chosen browser disappears, it does not open a different one automatically.

### Private sessions

Check **Open in a private tab** before tapping a row. broutr checks whether the selected browser advertises AndroidX **Ephemeral Custom Tabs** and rechecks at launch. A supporting browser handles the URL in an isolated Custom Tab, not necessarily its full incognito UI. Browsers without that capability are **Normal only**; there is no fallback to a regular tab. Capability depends on the installed version, not the browser name. A normal handoff leaves private-by-default browser behavior untouched. Android does not expose a portable internal profile selector. Device policy controls work-profile boundaries.

Protocol: https://developer.chrome.com/docs/android/custom-tabs/guide-ephemeral-tab

### Local learning and controls

Open **Settings** from the picker or launcher. **Record confirmed choices** is off by default. Enable it and **Suggest browser and private mode** to preselect a pair after consistent choices. Pausing recording also pauses suggestions; pausing only suggestions still records choices. **Clear choice history** permanently deletes the recent choices and their local random key, not your settings.

Up to 512 successful intent handoffs (including private requests) are kept in app-private storage, excluded from backup. Choices contain the package, requested mode, keyed site/path fingerprints and optional correction metadata: no full URL, raw hostname, credentials, query, or raw path. Matching mirrors desktop: look at up to eight confirmations for a path or exact site; require two agreeing examples, at least 80% agreement, and agreement with the latest choice. Common shared services isolate workspaces. There is no cross-device sync, desktop rule/owner import, or automatic launch. Cancel does not contribute a choice.

Tap a row once or use arrows and Enter on a keyboard. **1–9** open a numbered row; **P** toggles private mode; **Esc** cancels. Suggestions appear first with a reason; the native Android system supplies browser artwork and honors device theme and font scaling.

### Quick corrections

With both learning switches on, reopen the exact same URL and choose a different browser or private setting within one minute to replace the earlier vote. The earlier vote gradually recovers weight for switches made between one and five minutes. After five minutes they are independent choices. The two-confirmation minimum still applies. Different paths, queries and fragments are not treated as identical links.

The dataset retains both confirmations, linked by random IDs and elapsed seconds. A separate local index holds up to 64 keyed link fingerprints with IDs, times, browser and mode; expired entries are ignored and pruned on the next learning write. **Clear choice history** removes the index, choices and local key. See the [weighting example](../docs/linux.md#reopening-a-link-after-a-mistake).

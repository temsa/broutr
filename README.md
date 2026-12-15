<p align="center">
  <img src="assets/broutr-lockup.svg" width="360" alt="broutr — a cow peeking out of a browser tab">
</p>

<h1 align="center">Your links, the right profile.</h1>

A coworker sends you a GitHub issue. You tap it, and GitHub asks you to sign in. You *are* signed in — just in your work profile, not the personal one that opened the link.

**broutr** puts that choice where you need it: between tapping a link and opening a browser. On Linux, pick a browser **and profile**. On Android, pick a **browser app**. One tap opens it. No daemon, account, or cloud service.

<p align="center">
  <a href="https://github.com/temsa/broutr/releases/download/v0.2.0/broutr-0.2.0-linux-x86_64.tar.gz"><strong>Download for Linux · x86-64</strong></a> &nbsp;·&nbsp;
  <a href="https://github.com/temsa/broutr/releases/download/v0.2.0/broutr-0.2.0-android.apk"><strong>Download for Android · APK</strong></a>
</p>

<p align="center">
  <img src="docs/profile-picker.png" width="440" alt="Linux picker showing browser icons, Work and Personal profile rows, a suggested choice, and a private-window checkbox">
</p>

## One link, one decision

- **Know where it’s going.** The picker shows the site and each browser’s own icon. Tap a row, press its number, or use the arrow keys and Enter. `P` toggles private mode; `Esc` cancels.
- **Remember work without mixing in home.** Opt in to learning, then pick your work browser twice for `github.com/acme`. The next Acme link can suggest that browser and mode; your personal GitHub namespace doesn’t inherit the choice. History suggests, never opens on its own.
- **Picked the wrong browser?** Open the same link again and choose another profile, browser, or private setting. With learning on, a switch within a minute replaces the earlier vote. Later switches count less as corrections, and after five minutes both choices count normally.
- **Ask for private before you open.** Tick the box first. Browsers that can’t honor it are disabled, not silently opened in normal mode. Linux uses private windows; Android uses an isolated Custom Tab when the browser advertises support.

## Try it without changing your defaults

| | Linux | Android |
| --- | --- | --- |
| **Install** | Extract the archive and run `./install.sh` inside. No root or Cargo needed. The prebuilt binary requires GTK4 and glibc 2.39+. | Install the signed APK on Android 7.0 or later. If upgrading from the early LAN **debug** build, [read the signing note](android/README.md#install-the-release) first. |
| **Try a link** | Run `~/.local/bin/broutr --ask 'https://example.org/'`. | In your current browser, **Share → broutr**. |
| **Make it your default** | [Register broutr for HTTP and HTTPS](docs/linux.md#use-it-for-desktop-links). | Open **broutr → Settings → Choose default browser**. |
| **Turn on learning** | Set `"record_choices": true` in [the local config](docs/linux.md#collect-examples-for-a-decision-model). | In **Settings**, enable **Record confirmed choices** and **Suggest browser and private mode**. |

Recording is off by default. When enabled, private choices count too. Neither platform records full URLs or raw paths. Linux records hostnames in a local JSONL dataset; Android keeps up to 512 choices with keyed site/path fingerprints. There’s no cross-device sync.

Need an explicit rule instead of a suggestion? The [Linux guide](docs/linux.md#profiles-and-rules) covers hostname and path rules, custom profiles, and automatic opens. The [Android guide](android/README.md) covers intents, private-tab support, and building from source. Checksums, the SBOM, and upstream notices are on the [release page](https://github.com/temsa/broutr/releases/tag/v0.2.0).

## Why the cow?

*Browser* + *router* makes **broutr**. Say it in French and it sounds like *brouteur*: a grazer. That’s who’s looking out of the tab. The [brand guide](docs/brand-guide.md) has the cow mark, wordmark, and palette.

Original code, docs, and artwork: [MIT](LICENSE). Dependencies and browser logos retain their [respective licenses and trademarks](third-party/README.md).

[Dependency checks and maintenance](docs/maintenance.md)

//! Resolve local icon artwork without depending on the profile's display name.
use std::path::Path;

#[derive(Debug, PartialEq)]
pub(crate) enum Icon {
    Theme(String),
    File(String),
}

fn aliases(executable: &Path) -> &'static [&'static str] {
    match executable.file_name().and_then(|n| n.to_str()) {
        Some("firefox-nightly") => &["firefox-nightly", "org.mozilla.FirefoxNightly"],
        Some("firefox" | "firefox-bin")
            if executable.ancestors().skip(1).any(|p| {
                p.file_name()
                    .is_some_and(|s| s == "firefox-nightly" || s == "nightly")
            }) =>
        {
            &["firefox-nightly", "org.mozilla.FirefoxNightly"]
        }
        Some("firefox" | "firefox-bin") => &["firefox", "org.mozilla.firefox"],
        Some("chromium" | "chromium-browser") => {
            &["chromium", "chromium-browser", "org.chromium.Chromium"]
        }
        Some("google-chrome" | "google-chrome-stable") => {
            &["google-chrome", "google-chrome-stable", "com.google.Chrome"]
        }
        Some("brave" | "brave-browser" | "brave-browser-stable") => {
            &["brave-browser", "brave", "com.brave.Browser"]
        }
        _ => &[],
    }
}

pub(crate) fn resolve(
    executable: &Path,
    configured: Option<&str>,
    desktop_icon: impl Fn(&str) -> Option<String>,
    has_theme_icon: impl Fn(&str) -> bool,
) -> Icon {
    let candidate = |value: &str| {
        if Path::new(value).is_absolute() && Path::new(value).is_file() {
            Some(Icon::File(value.into()))
        } else if !value.is_empty()
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
            && has_theme_icon(value)
        {
            Some(Icon::Theme(value.into()))
        } else {
            None
        }
    };
    if let Some(icon) = configured.and_then(candidate) {
        return icon;
    }
    let names = aliases(executable);
    for &name in names {
        if let Some(icon) = desktop_icon(&format!("{name}.desktop"))
            .as_deref()
            .and_then(candidate)
        {
            return icon;
        }
    }
    for &name in names {
        if let Some(icon) = candidate(name) {
            return icon;
        }
    }
    if names.first() == Some(&"firefox-nightly") {
        if let Some(icon) = executable
            .parent()
            .map(|dir| dir.join("browser/chrome/icons/default/default64.png"))
            .as_deref()
            .and_then(Path::to_str)
            .and_then(candidate)
        {
            return icon;
        }
    }
    candidate("web-browser").unwrap_or_else(|| Icon::Theme("applications-internet-symbolic".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_icon_can_be_a_file_and_nightly_is_not_stable() {
        let local = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/broutr.svg");
        let lookup = |id: &str| {
            (id == "firefox-nightly.desktop").then(|| local.to_str().unwrap().to_owned())
        };
        assert_eq!(
            resolve(
                Path::new("/opt/firefox-nightly/firefox-bin"),
                None,
                lookup,
                |_| true
            ),
            Icon::File(local.to_str().unwrap().into())
        );
        assert_eq!(
            resolve(Path::new("firefox"), None, lookup, |_| true),
            Icon::Theme("firefox".into())
        );
    }

    #[test]
    fn custom_icons_and_fallbacks_do_not_depend_on_the_profile_name() {
        let lookup = |_: &str| Some("desktop-icon".into());
        let run =
            |command: &str, icon| resolve(Path::new(command), icon, lookup, |s| s != "missing");
        assert_eq!(
            run("chromium", Some("custom")),
            Icon::Theme("custom".into())
        );
        assert_eq!(
            run("google-chrome-stable", Some("missing")),
            Icon::Theme("desktop-icon".into())
        );
        assert_eq!(
            run("wrapper", Some("https://example.org/logo.svg")),
            Icon::Theme("web-browser".into())
        );
        assert_eq!(
            resolve(Path::new("brave"), None, |_| None, |s| s == "brave"),
            Icon::Theme("brave".into())
        );
    }
}

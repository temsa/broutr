use std::{
    collections::BTreeMap,
    env, fs, io,
    os::unix::fs::PermissionsExt,
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
};

use crate::Target;

type Ini = BTreeMap<String, BTreeMap<String, String>>;

fn parse_ini(text: &str) -> Ini {
    let mut groups = Ini::new();
    let mut section = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with([';', '#']) {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = Some(groups.entry(name.to_owned()).or_default());
        } else if let (Some(group), Some((key, value))) = (&mut section, line.split_once('=')) {
            group.insert(key.trim().to_owned(), value.trim().to_owned());
        }
    }
    groups
}

fn executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

fn on_path(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|path| executable(path))
}

fn discovered(
    id: String,
    label: String,
    binary: &Path,
    args: Vec<String>,
    normal: Option<&str>,
    private: &str,
) -> Option<Target> {
    let mut command = vec![binary.to_str()?.to_owned()];
    command.extend(args);
    let mut private_command = command.clone();
    private_command.push(private.into());
    command.extend(normal.map(str::to_owned));
    Some(Target {
        id,
        label,
        icon: None,
        command,
        private_command: Some(private_command),
    })
}

struct Firefox {
    id: &'static str,
    label: &'static str,
    binary: PathBuf,
    app_dirs: Vec<PathBuf>,
}

impl Firefox {
    fn new(id: &'static str, label: &'static str, binary: PathBuf, dirs: &[&str]) -> Self {
        let resolved = binary.canonicalize().unwrap_or_else(|_| binary.clone());
        let mut app_dirs: Vec<_> = dirs.iter().map(PathBuf::from).collect();
        if let Some(dir) = resolved.parent() {
            // A distro launcher in a shared bin directory isn't a Firefox installation.
            if !matches!(dir.to_str(), Some("/usr/bin" | "/bin" | "/usr/local/bin")) {
                app_dirs.push(dir.to_owned());
            }
        }
        Self {
            id,
            label,
            binary,
            app_dirs,
        }
    }
}

fn compatibility_dirs(path: &Path) -> Vec<PathBuf> {
    fs::read_to_string(path.join("compatibility.ini"))
        .ok()
        .and_then(|text| parse_ini(&text).remove("Compatibility"))
        .into_iter()
        .flat_map(|group| {
            ["LastPlatformDir", "LastAppDir"].map(|key| group.get(key).map(PathBuf::from))
        })
        .flatten()
        .collect()
}

fn firefox_edition<'a>(editions: &'a [Firefox], dirs: &[PathBuf]) -> Option<&'a Firefox> {
    let mut matched = editions.iter().filter(|app| {
        app.app_dirs
            .iter()
            .any(|root| dirs.iter().any(|dir| dir.starts_with(root)))
    });
    match (matched.next(), matched.next()) {
        (Some(app), None) => Some(app),
        _ => None,
    }
}

#[derive(serde::Deserialize)]
struct GroupMember {
    name: String,
    path: PathBuf,
}

fn firefox_group(sqlite: &Path, root: &Path, store: &str) -> Vec<GroupMember> {
    if store.is_empty()
        || !store
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return vec![];
    }
    let db = root.join("Profile Groups").join(format!("{store}.sqlite"));
    if !db.is_file() {
        return vec![];
    }
    // Use SQLite's normal WAL reader, not immutable mode (which can miss changes).
    Command::new(sqlite)
        .args([
            "-batch",
            "-bail",
            "-readonly",
            "-safe",
            "-init",
            "/dev/null",
            "-cmd",
            ".timeout 50",
            "-json",
        ])
        .arg(db)
        .arg("SELECT name, path FROM Profiles ORDER BY id;")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| serde_json::from_slice(&out.stdout).ok())
        .unwrap_or_default()
}

fn group_member_path(root: &Path, relative: &Path) -> Option<PathBuf> {
    // Firefox resolves `..` lexically before touching the filesystem. Do the
    // same so registrations still work when ~/.mozilla/firefox is a symlink.
    let mut path = root.to_owned();
    for component in relative.components() {
        match component {
            Component::Normal(name) => path.push(name),
            Component::CurDir => (),
            Component::ParentDir if path.pop() => (),
            _ => return None,
        }
    }
    Some(path)
}

fn firefox_profiles(root: &Path, editions: &[Firefox]) -> Vec<Target> {
    if editions.is_empty() {
        return vec![];
    }
    let ini = match fs::read_to_string(root.join("profiles.ini")) {
        Ok(text) => parse_ini(&text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return editions
                .iter()
                .filter_map(|app| {
                    discovered(
                        format!("{}:default", app.id),
                        format!("{} · Default", app.label),
                        &app.binary,
                        vec![],
                        Some("--new-tab"),
                        "--private-window",
                    )
                })
                .collect();
        }
        Err(_) => return vec![],
    };
    let sqlite = on_path("sqlite3");
    let mut profiles = BTreeMap::new();
    for (section, group) in ini {
        if !section
            .strip_prefix("Profile")
            .is_some_and(|id| id.parse::<usize>().is_ok())
        {
            continue;
        }
        let (Some(name), Some(path)) = (group.get("Name"), group.get("Path")) else {
            continue;
        };
        let path = match group.get("IsRelative").map(String::as_str) {
            Some("1") if Path::new(path).is_relative() => root.join(path),
            Some("0") if Path::new(path).is_absolute() => PathBuf::from(path),
            _ => continue,
        };
        if !path.is_dir() {
            continue;
        }
        let Ok(profile_dir) = path.canonicalize() else {
            continue;
        };
        let Some(app) = firefox_edition(editions, &compatibility_dirs(&path)) else {
            continue; // Don't guess which edition should open this data directory.
        };
        profiles.entry((app.id, profile_dir.clone())).or_insert((
            0,
            app,
            path.clone(),
            name.clone(),
        ));
        if let (Some(sqlite), Some(store)) = (&sqlite, group.get("StoreID")) {
            for GroupMember { name, path: member } in firefox_group(sqlite, root, store) {
                let Some(member_path) = group_member_path(root, &member) else {
                    continue;
                };
                if !member_path.is_dir() || member_path == root || !crate::clean(&name) {
                    continue;
                }
                let Ok(member_dir) = member_path.canonicalize() else {
                    continue;
                };
                if member_dir != profile_dir {
                    // A not-yet-opened group member may lack compatibility.ini.
                    // When present, it must agree with the known group edition.
                    let dirs = compatibility_dirs(&member_path);
                    if !dirs.is_empty()
                        && firefox_edition(editions, &dirs).is_none_or(|other| other.id != app.id)
                    {
                        continue;
                    }
                }
                // Prefer the browser's display name, favoring a row that
                // matches the toolkit profile path exactly over a symlink alias.
                let rank = if member_path == path { 2 } else { 1 };
                let launch_path = if member_dir == profile_dir {
                    path.clone()
                } else {
                    member_path
                };
                let entry = profiles
                    .entry((app.id, member_dir))
                    .or_insert_with(|| (0, app, launch_path.clone(), String::new()));
                if entry.0 < rank {
                    *entry = (rank, app, launch_path, name);
                }
            }
        }
    }
    profiles
        .into_values()
        .filter_map(|(_, app, path, name)| {
            let dir_name = path.file_name()?.to_str()?;
            discovered(
                format!("{}:{dir_name}", app.id),
                format!("{} · {name}", app.label),
                &app.binary,
                vec!["--profile".into(), path.to_str()?.into()],
                Some("--new-tab"),
                "--private-window",
            )
        })
        .collect()
}

fn chromium_profiles(root: &Path, id: &str, label: &str, binary: &Path) -> Vec<Target> {
    let target = |key: &str, name: &str| {
        discovered(
            format!("{id}:{key}"),
            format!("{label} · {name}"),
            binary,
            vec![
                format!("--user-data-dir={}", root.to_str()?),
                format!("--profile-directory={key}"),
            ],
            None,
            "--incognito",
        )
    };
    let state: serde_json::Value = match fs::read(root.join("Local State")) {
        Ok(data) => match serde_json::from_slice(&data) {
            Ok(value) => value,
            Err(_) => return vec![],
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return target("Default", "Default").into_iter().collect();
        }
        Err(_) => return vec![],
    };
    state["profile"]["info_cache"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| {
            // A profile-directory argument must be a direct child of the user data directory.
            !key.contains('/')
                && !matches!(key.as_str(), "" | "." | "..")
                && root.join(key).is_dir()
        })
        .filter_map(|(key, entry)| target(key, entry["name"].as_str().unwrap_or(key)))
        .collect()
}

pub(crate) fn discover(home: &Path, config_home: &Path) -> Vec<Target> {
    let mut editions = Vec::new();
    if let Some(binary) = on_path("firefox") {
        editions.push(Firefox::new(
            "firefox",
            "Firefox",
            binary,
            &["/usr/lib/firefox", "/usr/lib64/firefox"],
        ));
    }
    let local_nightly = home.join(".local/opt/firefox-nightly/firefox-bin");
    if let Some(binary) =
        on_path("firefox-nightly").or_else(|| executable(&local_nightly).then_some(local_nightly))
    {
        editions.push(Firefox::new(
            "firefox-nightly",
            "Firefox Nightly",
            binary,
            &["/usr/lib/firefox-nightly"],
        ));
    }
    let mut targets = firefox_profiles(&home.join(".mozilla/firefox"), &editions);
    for (id, label, folder, executables) in [
        (
            "chromium",
            "Chromium",
            "chromium",
            &["chromium", "chromium-browser"][..],
        ),
        (
            "chrome",
            "Google Chrome",
            "google-chrome",
            &["google-chrome-stable", "google-chrome"],
        ),
        (
            "brave",
            "Brave",
            "BraveSoftware/Brave-Browser",
            &["brave-browser", "brave"],
        ),
    ] {
        if let Some(binary) = executables.iter().find_map(|name| on_path(name)) {
            let root = env::var_os("CHROME_CONFIG_HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| config_home.to_owned());
            targets.extend(chromium_profiles(&root.join(folder), id, label, &binary));
        }
    }
    targets
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firefox_private_replaces_new_tab_without_changing_the_profile() {
        let t = discovered(
            "firefox:work".into(),
            "Work".into(),
            Path::new("/usr/bin/firefox"),
            vec!["--profile".into(), "/profiles/work folder".into()],
            Some("--new-tab"),
            "--private-window",
        )
        .unwrap();
        assert_eq!(
            t.command[1..],
            ["--profile", "/profiles/work folder", "--new-tab"]
        );
        assert_eq!(
            t.private_command.unwrap()[1..],
            ["--profile", "/profiles/work folder", "--private-window"]
        );
    }

    #[test]
    fn chromium_private_retains_the_user_data_and_profile_flags() {
        let mut targets = chromium_profiles(
            Path::new("/tmp/broutr-absent-chromium-root-test"),
            "chromium",
            "Chromium",
            Path::new("/usr/bin/chromium"),
        );
        // A non-existent user data directory uses the existing Default target fallback.
        let t = targets.pop().unwrap();
        assert_eq!(
            t.command[1..],
            [
                "--user-data-dir=/tmp/broutr-absent-chromium-root-test",
                "--profile-directory=Default"
            ]
        );
        let mut expected = t.command;
        expected.push("--incognito".into());
        assert_eq!(t.private_command.unwrap(), expected);
    }
}

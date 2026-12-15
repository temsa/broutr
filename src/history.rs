//! Learn suggestions from manual decisions, never from browser history or page content.
use std::{
    collections::{HashMap, VecDeque},
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::Path,
};

use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use url::Url;

use crate::{host, retry, Target, APP};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OwnerScope {
    owner: String,
    host: String,
    path_prefix: Option<String>,
}

#[derive(Default, Deserialize, Serialize)]
pub(crate) struct Keys {
    #[serde(skip_serializing_if = "Option::is_none")]
    path_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    owner_key: Option<String>,
}

pub(crate) struct Context<'a> {
    url: &'a Url,
    path_scope: Option<String>,
    owner: Option<&'a str>,
    partitioned: bool,
}

impl<'a> Context<'a> {
    pub(crate) fn new(url: &'a Url, scopes: &'a [OwnerScope]) -> Result<Self, String> {
        let hostname = host(url);
        let mut segments = url.path().strip_prefix('/').unwrap_or_default().split('/');
        let first = segments.next().filter(|s| !s.is_empty());
        // On these services the *path*, not just the provider hostname, is the
        // namespace boundary. An unknown workspace must not inherit another's votes.
        let (mut partitioned, prefix) = match hostname {
            "github.com" if matches!(first, Some("orgs" | "users")) => (true, segments.next()),
            "github.com"
                if matches!(
                    first,
                    Some(
                        "login"
                            | "settings"
                            | "dashboard"
                            | "notifications"
                            | "issues"
                            | "pulls"
                            | "search"
                            | "explore"
                            | "marketplace"
                    )
                ) =>
            {
                (true, None)
            }
            "gitlab.com" if first == Some("groups") => (true, segments.next()),
            "gitlab.com"
                if matches!(
                    first,
                    Some("-" | "users" | "dashboard" | "explore" | "admin" | "search")
                ) =>
            {
                (true, None)
            }
            "bitbucket.org" if first == Some("workspaces") => (true, segments.next()),
            "bitbucket.org" if matches!(first, Some("account" | "dashboard" | "site" | "!api")) => {
                (true, None)
            }
            "github.com" | "gitlab.com" | "dev.azure.com" | "bitbucket.org" => (true, first),
            // Document IDs, account slots, and meeting URLs do not identify an
            // owner. Only an explicit owner mapping can supply a suggestion here.
            "docs.google.com"
            | "drive.google.com"
            | "teams.microsoft.com"
            | "onedrive.live.com" => (true, None),
            "app.slack.com" => (
                true,
                if first == Some("client") {
                    segments.next()
                } else {
                    None
                },
            ),
            _ => (false, first),
        };
        let path_scope = prefix.filter(|s| !s.is_empty()).map(|s| {
            if hostname == "github.com" || hostname == "dev.azure.com" {
                s.to_ascii_lowercase()
            } else {
                s.to_owned()
            }
        });
        let mut best: Option<(usize, &str)> = None;
        for scope in scopes {
            let prefix = scope.path_prefix.as_deref().unwrap_or("/");
            if !crate::clean(&scope.owner)
                || url::Host::parse(&scope.host).is_err()
                || !prefix.starts_with('/')
                || prefix.contains(['?', '#'])
            {
                return Err("Invalid owner scope: use an owner name, exact hostname and optional absolute path prefix.".into());
            }
            if !hostname.eq_ignore_ascii_case(scope.host.trim_end_matches('.')) {
                continue;
            }
            let prefix = prefix.trim_end_matches('/');
            partitioned |= !prefix.is_empty();
            if url
                .path()
                .strip_prefix(prefix)
                .is_some_and(|tail| tail.is_empty() || tail.starts_with('/'))
            {
                if best.is_some_and(|(len, owner)| len == prefix.len() && owner != scope.owner) {
                    return Err(
                        "Conflicting owner scopes for the same host and path prefix.".into(),
                    );
                }
                if best.is_none_or(|(len, _)| prefix.len() > len) {
                    best = Some((prefix.len(), &scope.owner));
                }
            }
        }
        Ok(Self {
            url,
            path_scope,
            owner: best.map(|(_, owner)| owner),
            partitioned,
        })
    }

    pub(crate) fn keys(&self, state_home: &Path, create: bool) -> Keys {
        if self.path_scope.is_none() && self.owner.is_none() {
            return Keys::default();
        }
        let Ok(key) = local_key(&state_home.join(APP), create) else {
            return Keys::default();
        };
        Keys {
            path_key: self.path_scope.as_ref().map(|s| {
                digest(
                    &key,
                    &[
                        "path",
                        self.url.scheme(),
                        host(self.url),
                        &self.url.port().unwrap_or(0).to_string(),
                        s,
                    ],
                )
            }),
            owner_key: self.owner.map(|s| digest(&key, &["owner", s])),
        }
    }
}

pub(super) fn digest(key: &[u8; 32], parts: &[&str]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("fixed-length HMAC key");
    for s in parts {
        mac.update(&(s.len() as u64).to_le_bytes());
        mac.update(s.as_bytes());
    }
    use std::fmt::Write;
    let mut hex = String::with_capacity(64);
    for byte in mac.finalize().into_bytes() {
        write!(hex, "{byte:02x}").expect("writing to a String cannot fail");
    }
    hex
}

pub(super) fn private_file(path: &Path) -> io::Result<File> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.permissions().mode() & 0o077 != 0 {
        return Err(io::Error::other("not a private regular file"));
    }
    File::open(path)
}

pub(super) fn local_key(dir: &Path, create: bool) -> io::Result<[u8; 32]> {
    let path = dir.join("history.key");
    let read = || -> io::Result<_> {
        let mut f = private_file(&path)?;
        if f.metadata()?.len() != 32 {
            return Err(io::Error::other("invalid key"));
        }
        let mut key = [0; 32];
        f.read_exact(&mut key)?;
        Ok(key)
    };
    match read() {
        Err(e) if create && e.kind() == io::ErrorKind::NotFound => {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)?;
            let mut key = [0; 32];
            File::open("/dev/urandom")?.read_exact(&mut key)?;
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path.as_path())
            {
                Ok(mut f) => {
                    f.write_all(&key)?;
                    Ok(key)
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => read(),
                Err(e) => Err(e),
            }
        }
        result => result,
    }
}

#[derive(Deserialize)]
struct Row {
    version: u8,
    scheme: String,
    host: String,
    port: Option<u16>,
    target: String,
    #[serde(default)]
    private: bool,
    #[serde(flatten)]
    keys: Keys,
    #[serde(flatten)]
    event: retry::Event,
}

pub(crate) struct Hint {
    pub(crate) index: usize,
    pub(crate) private: bool,
    pub(crate) reason: String,
}

const WINDOW: usize = 8;
const MAX_BYTES: u64 = 1024 * 1024;

pub(crate) fn suggest(
    state_home: &Path,
    context: &Context<'_>,
    targets: &[Target],
) -> Option<Hint> {
    let mut f = private_file(&state_home.join(APP).join("choices.jsonl")).ok()?;
    let start = f.metadata().ok()?.len().saturating_sub(MAX_BYTES);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    f.take(MAX_BYTES).read_to_end(&mut bytes).ok()?;
    let keys = context.keys(state_home, false);
    let mut votes: [VecDeque<(&str, bool, u32)>; 3] = Default::default();
    let mut rows = Vec::new();
    for line in bytes.split(|&b| b == b'\n').skip(usize::from(start != 0)) {
        let Ok(row) = serde_json::from_slice::<Row>(line) else {
            continue;
        };
        if row.version != 1 {
            continue;
        }
        rows.push(row);
    }
    // Resolve links before taking the last eight effective votes. A correction
    // still supersedes its predecessor even if it is later corrected itself.
    let discounts: HashMap<_, _> = rows.iter().filter_map(|row| row.event.discount()).collect();
    for row in &rows {
        let weight = row
            .event
            .event_id
            .as_deref()
            .and_then(|id| discounts.get(id))
            .copied()
            .unwrap_or(retry::FULL);
        if weight == 0 {
            continue;
        }
        let same_origin = row.scheme == context.url.scheme()
            && row.host == host(context.url)
            && row.port == context.url.port();
        let same_owner = keys.owner_key.is_some()
            && keys.owner_key == row.keys.owner_key
            && row.scheme == context.url.scheme()
            && row.port == context.url.port();
        let same_path = keys.path_key.is_some() && keys.path_key == row.keys.path_key;
        // Never pool two independently owned paths just because they share a
        // hostname (or even the same first segment in a custom path mapping).
        let compatible_owner = if context.owner.is_some() {
            same_owner
        } else {
            row.keys.owner_key.is_none()
        };
        for (bucket, applies) in votes.iter_mut().zip([
            same_origin && same_path && compatible_owner,
            same_origin && (!context.partitioned || same_owner),
            same_owner,
        ]) {
            if applies {
                if bucket.len() == WINDOW {
                    bucket.pop_front();
                }
                bucket.push_back((&row.target, row.private, weight));
            }
        }
    }
    for (level, bucket) in votes.iter().enumerate() {
        let Some(last) = bucket.back() else { continue };
        let agrees = |v: &(&str, bool, u32)| v.0 == last.0 && v.1 == last.1;
        let hits = bucket.iter().filter(|v| agrees(v)).count();
        let support: u32 = bucket.iter().filter(|v| agrees(v)).map(|v| v.2).sum();
        let total: u32 = bucket.iter().map(|v| v.2).sum();
        if hits < 2 || support * 5 < total * 4 {
            continue;
        }
        // A more specific correction outweighs a generic default, even if
        // there aren't enough examples to offer a replacement yet.
        if votes[..level].iter().flatten().any(|v| !agrees(v)) {
            return None;
        }
        let index = targets
            .iter()
            .position(|t| t.id == last.0 && (!last.1 || t.private_command.is_some()))?;
        let scope = match level {
            0 if host(context.url) == "github.com" => "this GitHub namespace",
            0 if host(context.url) == "gitlab.com" => "this GitLab namespace",
            0 if host(context.url) == "dev.azure.com" => "this Azure DevOps organization",
            0 if context.partitioned => "this workspace path",
            0 => "this path prefix",
            1 => "this site",
            _ => "this configured owner",
        };
        let owner_note = context
            .owner
            .map_or(String::new(), |owner| format!(" (owner: {owner})"));
        let adjusted = if total < bucket.len() as u32 * retry::FULL {
            " (retry weighted)"
        } else {
            ""
        };
        return Some(Hint {
            index,
            private: last.1,
            reason: format!(
                "History: {hits}/{} recent choices for {scope}{owner_note}{adjusted}.",
                bucket.len()
            ),
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };
    static NEXT: AtomicUsize = AtomicUsize::new(0);

    struct History {
        state: PathBuf,
        scopes: Vec<OwnerScope>,
        targets: Vec<Target>,
    }
    impl History {
        fn new() -> Self {
            let state = std::env::temp_dir().join(format!(
                "broutr-history-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&state).unwrap();
            Self {
                state,
                scopes: vec![],
                targets: ["work", "home"]
                    .map(|id| Target {
                        id: id.into(),
                        label: id.into(),
                        icon: None,
                        command: vec![],
                        private_command: Some(vec![]),
                    })
                    .into(),
            }
        }
        fn record(&self, input: &str, target: &str, private: bool) {
            self.record_at(input, target, private, None);
        }
        fn record_at(&self, input: &str, target: &str, private: bool, now: Option<u64>) {
            let url = Url::parse(input).unwrap();
            let context = Context::new(&url, &self.scopes).unwrap();
            crate::record(
                &self.state,
                crate::Choice {
                    version: 1,
                    scheme: url.scheme(),
                    host: host(&url),
                    port: url.port(),
                    source: None,
                    keys: context.keys(&self.state, true),
                    target,
                    private,
                    suggested: None,
                    suggested_private: None,
                    suggestion_source: None,
                },
                now.map(|time| (input, time)),
            )
            .unwrap();
        }
        fn hint(&self, input: &str) -> Option<(usize, bool)> {
            let url = Url::parse(input).unwrap();
            suggest(
                &self.state,
                &Context::new(&url, &self.scopes).unwrap(),
                &self.targets,
            )
            .map(|h| (h.index, h.private))
        }
    }
    impl Drop for History {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.state);
        }
    }

    #[test]
    fn path_fingerprint_matches_existing_history_format() {
        // Independent HMAC-SHA256 vector: little-endian u64 length before each field.
        let key = std::array::from_fn(|i| i as u8);
        assert_eq!(
            digest(&key, &["path", "https", "example.org", "0", "team"]),
            "8ef84f0127f59d3d843be10b380dc88c6547dfe76c1210762c841ef2e8e8fe61"
        );
    }

    #[test]
    fn retry_replaces_only_the_previous_exact_link_vote() {
        let h = History::new();
        let link = "https://someone:password@example.org/team/secret?token=hidden#frag";
        h.record_at(link, "home", false, Some(100));
        h.record_at("https://other.example/", "home", false, Some(110));
        h.record_at(link, "work", true, Some(160));
        assert_eq!(h.hint(link), None); // One correction is not two votes.
        h.record_at(link, "work", true, Some(161));
        assert_eq!(h.hint(link), Some((0, true)));
        let dir = h.state.join(APP);
        let log = fs::read_to_string(dir.join("choices.jsonl")).unwrap();
        let cache = fs::read_to_string(dir.join("recent.json")).unwrap();
        let rows: Vec<serde_json::Value> = log
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[2]["correction_of"], rows[0]["event_id"]);
        assert_eq!(rows[2]["retry_seconds"], 60);
        assert!(rows[3].get("correction_of").is_none());
        assert!(!log.contains("fingerprint"));
        for part in ["someone", "password", "secret", "token", "hidden", "frag"] {
            assert!(!log.contains(part) && !cache.contains(part));
        }
        assert_eq!(
            fs::metadata(dir.join("recent.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }

    #[test]
    fn private_only_switches_decay_and_expire_even_on_root_links() {
        for delay in [0, 60, 120, 180, 181, 299, 300, 301, -1_i64] {
            let h = History::new();
            let link = "https://example.org/";
            h.record_at(link, "work", false, Some(100));
            h.record_at(link, "work", true, Some((100 + delay) as u64));
            h.record_at(link, "work", true, Some((101 + delay) as u64));
            assert_eq!(
                h.hint(link).is_some(),
                (0..=180).contains(&delay),
                "delay={delay}"
            );
            let text = fs::read_to_string(h.state.join(APP).join("choices.jsonl")).unwrap();
            assert_eq!(text.contains("correction_of"), (0..300).contains(&delay));
        }
    }

    #[test]
    fn distinct_urls_never_supersede_each_other() {
        for suffix in ["?q=1", "#section", "/different"] {
            let h = History::new();
            let link = "https://example.org/team/project";
            h.record_at(&format!("{link}{suffix}"), "home", false, Some(1));
            h.record_at(link, "work", true, Some(2));
            h.record_at(link, "work", true, Some(3));
            assert_eq!(h.hint(link), None);
        }
    }

    #[test]
    fn retry_chain_and_legacy_votes_coexist() {
        let h = History::new();
        let link = "https://example.org/";
        h.record(link, "work", false);
        h.record_at(link, "home", false, Some(100));
        h.record_at(link, "work", true, Some(105));
        h.record_at(link, "work", false, Some(115));
        assert_eq!(h.hint(link), Some((0, false)));
    }

    #[test]
    fn learns_joint_choice_per_workspace_not_per_provider() {
        let h = History::new();
        for _ in 0..2 {
            h.record("https://github.com/Acme/repo", "work", true);
            h.record("https://github.com/mine/repo", "home", false);
        }
        assert_eq!(
            h.hint("https://github.com/orgs/ACME/projects/5?q=other"),
            Some((0, true))
        );
        assert_eq!(h.hint("https://github.com/mine/another"), Some((1, false)));
        assert_eq!(h.hint("https://github.com/acme-new/repo"), None);
        assert_eq!(h.hint("https://example.org/Acme/repo"), None);
    }

    #[test]
    fn specific_correction_beats_host_and_no_raw_path_is_kept() {
        let h = History::new();
        for _ in 0..6 {
            h.record("https://example.org/public/other", "home", false);
        }
        let link = "https://someone:password@example.org/secret-team/document?token=key#fragment";
        assert_eq!(h.hint(link), Some((1, false)));
        h.record(link, "work", true);
        assert_eq!(h.hint(link), None);
        h.record(link, "work", true);
        assert_eq!(
            h.hint("https://example.org/secret-team/another"),
            Some((0, true))
        );
        let dir = h.state.join(APP);
        assert_eq!(
            fs::metadata(dir.join("history.key"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        let log = fs::read_to_string(dir.join("choices.jsonl")).unwrap();
        for part in [
            "someone",
            "password",
            "secret-team",
            "document",
            "token",
            "fragment",
        ] {
            assert!(!log.contains(part));
        }
    }

    #[test]
    fn explicit_owner_links_sites_without_substring_or_scheme_matches() {
        let mut h = History::new();
        h.scopes = serde_json::from_str(r#"[{"owner":"team","host":"docs.example.org"},{"owner":"team","host":"github.com","path_prefix":"/acme"}]"#).unwrap();
        for _ in 0..2 {
            h.record("https://docs.example.org/guide", "work", true);
        }
        assert_eq!(h.hint("https://github.com/acme/repo"), Some((0, true)));
        for other in [
            "https://github.com/acme-team/repo",
            "https://github.com.example.org/acme",
            "http://github.com/acme",
            "https://github.com:8080/acme",
        ] {
            assert_eq!(h.hint(other), None);
        }
    }

    #[test]
    fn tied_votes_opaque_ownership_and_removed_capability_abstain() {
        let mut h = History::new();
        let link = "https://example.org/path";
        h.record(link, "work", true);
        assert_eq!(h.hint(link), None);
        h.record(link, "work", true);
        h.targets[0].private_command = None;
        assert_eq!(h.hint(link), None);
        h.record(link, "home", false);
        h.record(link, "home", false);
        assert_eq!(h.hint(link), None);
        for _ in 0..2 {
            h.record("https://docs.google.com/document/d/abc", "home", false);
        }
        assert_eq!(h.hint("https://docs.google.com/document/d/xyz"), None);
    }
}

use serde_json::{json, Value};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

static NEXT: AtomicUsize = AtomicUsize::new(0);
const URL: &str = "https://user:secret@DOCS.example.org/team/article?a=secret&b=two#secret";

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "broutr-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let f = Self(root);
        fs::create_dir(f.0.join("bin")).unwrap();
        fs::create_dir_all(f.0.join("config/broutr")).unwrap();
        f.script(
            "browser",
            "printf '%s\\n' \"$@\" > \"$FIXTURE/launch.tmp\"; /usr/bin/mv \"$FIXTURE/launch.tmp\" \"$FIXTURE/launch\"",
        );
        f
    }

    fn script(&self, name: &str, body: &str) {
        let file = self.0.join("bin").join(name);
        fs::write(&file, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
    }

    fn config(&self, record: bool, rules: Value) {
        fs::write(
            self.0.join("config/broutr/config.json"),
            json!({
                "discover": false,
                "record_choices": record,
                "targets": [
                    {"id":"personal", "label":"A · Personal", "command":["browser","--personal"]},
                    {"id":"work", "label":"B · Work", "command":["browser","--work"]}
                ],
                "rules": rules,
            })
            .to_string(),
        )
        .unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_broutr"))
            .env("HOME", &self.0)
            .env("XDG_CONFIG_HOME", self.0.join("config"))
            .env("XDG_STATE_HOME", self.0.join("state"))
            .env("PATH", self.0.join("bin"))
            .env("FIXTURE", &self.0)
            .args(args)
            .output()
            .unwrap()
    }

    fn log(&self) -> PathBuf {
        self.0.join("state/broutr/choices.jsonl")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn assert_success(out: &Output) {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn wait_for(path: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Ok(value) = fs::read_to_string(path) {
            return value;
        }
        assert!(Instant::now() < deadline, "browser did not start");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn auto_launch_skips_dialog_and_log() {
    let f = Fixture::new();
    f.config(true, json!([
        {"host_regex":"(^|\\.)example\\.org$", "path_regex":"^/team/", "target":"work", "mode":"auto"},
        {"host":"docs.example.org", "target":"personal"}
    ]));
    assert_success(&f.run(&[URL]));
    assert_eq!(wait_for(&f.0.join("launch")), format!("--work\n{URL}\n"));
    assert!(!f.log().exists());
}

#[test]
fn preview_handles_missing_targets_and_does_not_match_query() {
    let f = Fixture::new();
    f.config(
        true,
        json!([
            {"path_regex":"private", "target":"personal", "mode":"auto"},
            {"host":"docs.example.org.", "target":"missing", "mode":"auto"},
            {"host_regex":"example", "target":"work", "mode":"auto"}
        ]),
    );
    let out = f.run(&["--preview", "https://docs.example.org/team?q=private"]);
    assert_success(&out);
    assert_eq!(out.stdout, b"ask\n");
    assert!(!f.0.join("launch").exists());
    assert!(!f.log().exists());
}

#[test]
fn rejects_other_schemes_and_invalid_rules_before_launch() {
    let f = Fixture::new();
    f.config(true, json!([{ "host_regex":"[", "target":"work" }]));
    let bad_link = f.run(&["--", "file:///sensitive"]);
    assert!(!bad_link.status.success());
    assert!(!String::from_utf8_lossy(&bad_link.stderr).contains("sensitive"));
    let bad_rule = f.run(&[URL]);
    assert!(!bad_rule.status.success());
    assert!(String::from_utf8_lossy(&bad_rule.stderr).contains("invalid host_regex"));
    assert!(!f.0.join("launch").exists());
    assert!(!f.log().exists());
}

#[test]
fn discovers_nightly_work_from_profile_group() {
    let f = Fixture::new();
    let root = f.0.join(".mozilla/firefox");
    let store = f.0.join("config/mozilla/firefox");
    fs::create_dir(f.0.join(".mozilla")).unwrap();
    fs::create_dir_all(store.join("Profile Groups")).unwrap();
    std::os::unix::fs::symlink(&store, &root).unwrap();
    for name in ["base.default-nightly", "work.Profile 1", "other-edition"] {
        fs::create_dir(store.join(name)).unwrap();
        let install = if name == "other-edition" {
            "/usr/lib/firefox".into()
        } else {
            f.0.join("bin").display().to_string()
        };
        fs::write(
            store.join(name).join("compatibility.ini"),
            format!("[Compatibility]\nLastPlatformDir={install}\n"),
        )
        .unwrap();
    }
    fs::write(
        store.join("profiles.ini"),
        format!(
            "[Profile0]\nName=default-nightly\nIsRelative=0\nPath={}\nStoreID=test-group\n",
            store.join("base.default-nightly").display()
        ),
    )
    .unwrap();
    fs::write(
        store.join("Profile Groups/test-group.sqlite"),
        "stub database",
    )
    .unwrap();
    f.script("firefox-nightly", "exec \"$FIXTURE/bin/browser\" \"$@\"");
    f.script("sqlite3", r#"
        case " $* " in *' -readonly '*'SELECT name, path FROM Profiles ORDER BY id;'*) ;; *) exit 8;; esac
        printf '%s\n' '[{"name":"Original profile","path":"base.default-nightly"},{"name":"Work","path":"work.Profile 1"},{"name":"Personal","path":"../../config/mozilla/firefox/base.default-nightly"},{"name":"Wrong edition","path":"other-edition"},{"name":"Stale","path":"missing"}]'
    "#);
    let out = f.run(&["--list"]);
    assert_success(&out);
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "firefox-nightly:base.default-nightly\tFirefox Nightly · Personal\nfirefox-nightly:work.Profile 1\tFirefox Nightly · Work\n");
    f.script("sqlite3", "exit 5");
    let out = f.run(&["--list"]);
    assert_success(&out);
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "firefox-nightly:base.default-nightly\tFirefox Nightly · default-nightly\n"
    );
}

#[test]
fn legacy_history_can_suggest_but_never_overrides_rules_or_writes_on_preview() {
    let f = Fixture::new();
    f.config(true, json!([]));
    fs::create_dir_all(f.log().parent().unwrap()).unwrap();
    let records =
        "{\"version\":1,\"host\":\"docs.example.org\",\"scheme\":\"https\",\"target\":\"work\"}\n"
            .repeat(2);
    fs::write(f.log(), &records).unwrap();
    fs::set_permissions(f.log(), fs::Permissions::from_mode(0o600)).unwrap();
    let preview = || {
        let out = f.run(&["--ask", "--preview", URL]);
        assert_success(&out);
        String::from_utf8(out.stdout).unwrap()
    };
    assert_eq!(
        preview(),
        "suggest\twork\tnormal\tHistory: 2/2 recent choices for this site.\n"
    );
    for (record, rules, expected) in [
        (
            true,
            json!([{"host":"docs.example.org","target":"personal"}]),
            "suggest\tpersonal\n",
        ),
        (
            true,
            json!([{"host":"docs.example.org","target":"removed"}]),
            "ask\n",
        ),
        (false, json!([]), "ask\n"),
    ] {
        f.config(record, rules);
        assert_eq!(preview(), expected);
    }
    assert_eq!(fs::read_to_string(f.log()).unwrap(), records);
    assert!(!f.log().with_file_name("history.key").exists());
    assert!(!f.0.join("launch").exists());
}

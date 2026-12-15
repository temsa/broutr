mod dialog;
mod discovery;
mod history;
mod icons;
mod retry;

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
};
use url::Url;

const APP: &str = env!("CARGO_PKG_NAME");
const HELP: &str = "Usage: broutr [--ask] [--from APP] [--] URL
       broutr --preview [--ask] [--from APP] URL
       broutr --list

Open an HTTP(S) link in a selected browser profile.
  --ask      Always ask, even if a rule would open the link automatically.
  --from     Supply an application ID when invoking directly (optional).
  --preview  Show the route or history suggestion without opening anything.
  --list     Show target IDs and labels without opening anything.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    id: String,
    label: String,
    icon: Option<String>,
    command: Vec<String>,
    private_command: Option<Vec<String>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Config {
    discover: Option<bool>,
    record_choices: bool,
    history_suggestions: Option<bool>,
    owner_scopes: Vec<history::OwnerScope>,
    targets: Vec<Target>,
    rules: Vec<Rule>,
}

#[derive(Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    #[default]
    Suggest,
    Auto,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    host: Option<String>,
    host_regex: Option<String>,
    path_regex: Option<String>,
    source: Option<String>,
    target: String,
    #[serde(default)]
    mode: Mode,
}

fn valid_source(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn clean(s: &str) -> bool {
    !s.trim().is_empty() && !s.chars().any(char::is_control)
}

fn parse_link(s: &str) -> Result<Url, String> {
    let bad_url = || "Expected an absolute HTTP or HTTPS URL with a host.".to_owned();
    if s.trim() != s || s.chars().any(char::is_control) {
        return Err(bad_url());
    }
    let (scheme, rest) = s.split_once("://").ok_or_else(bad_url)?;
    if !(scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
        || rest.starts_with(['/', '\\'])
    {
        return Err(bad_url());
    }
    let url = Url::parse(s).map_err(|_| bad_url())?;
    if url.host_str().is_none() {
        return Err(bad_url());
    }
    Ok(url)
}

fn host(url: &Url) -> &str {
    // DNS names with a trailing root dot match the same hostname.
    url.host_str().unwrap_or_default().trim_end_matches('.')
}

impl Rule {
    fn matches(&self, url: &Url, source: Option<&str>) -> Result<bool, String> {
        if self.host.is_none()
            && self.host_regex.is_none()
            && self.path_regex.is_none()
            && self.source.is_none()
        {
            return Err("specify at least one match field".into());
        }
        if self.host.as_ref().is_some_and(|s| !clean(s))
            || self.source.as_ref().is_some_and(|s| !valid_source(s))
            || !clean(&self.target)
        {
            return Err("invalid host, source or target".into());
        }
        let match_regex = |pattern: &Option<String>, value: &str, field: &str| {
            pattern.as_ref().map_or(Ok(true), |pat| {
                Regex::new(pat)
                    .map(|r| r.is_match(value))
                    .map_err(|_| format!("invalid {field}"))
            })
        };
        let host_matches = match_regex(&self.host_regex, host(url), "host_regex")?;
        let path_matches = match_regex(&self.path_regex, url.path(), "path_regex")?;
        Ok(host_matches
            && path_matches
            && self
                .host
                .as_ref()
                .is_none_or(|h| host(url).eq_ignore_ascii_case(h.trim_end_matches('.')))
            && self.source.as_deref().is_none_or(|s| Some(s) == source))
    }
}

fn route<'a>(
    rules: &'a [Rule],
    url: &Url,
    source: Option<&str>,
) -> Result<Option<&'a Rule>, String> {
    let mut matched = None;
    for (i, rule) in rules.iter().enumerate() {
        if rule
            .matches(url, source)
            .map_err(|e| format!("Rule {}: {e}.", i + 1))?
            && matched.is_none()
        {
            matched = Some(rule);
        }
    }
    Ok(matched)
}

fn valid_command(command: &[String]) -> bool {
    command.first().is_some_and(|p| clean(p)) && command.iter().all(|arg| !arg.contains('\0'))
}

fn targets(
    discover: bool,
    custom: Vec<Target>,
    home: &Path,
    config_home: &Path,
) -> Result<Vec<Target>, String> {
    let discovered = if discover {
        discovery::discover(home, config_home)
    } else {
        vec![]
    };
    let mut by_id = BTreeMap::new();
    let mut ambiguous = HashSet::new();
    for target in discovered {
        if clean(&target.id) && target.id.len() <= 256 && clean(&target.label) {
            let id = target.id.clone();
            if by_id.insert(id.clone(), target).is_some() {
                ambiguous.insert(id);
            }
        }
    }
    for id in ambiguous {
        by_id.remove(&id);
    }
    let mut custom_ids = HashSet::new();
    for target in custom {
        if !clean(&target.id)
            || target.id.len() > 256
            || !clean(&target.label)
            || !valid_command(&target.command)
            || target
                .private_command
                .as_deref()
                .is_some_and(|cmd| !valid_command(cmd))
            || !custom_ids.insert(target.id.clone())
        {
            return Err(
                "Invalid or duplicate custom target; check its id, label and command.".into(),
            );
        }
        by_id.insert(target.id.clone(), target);
    }
    let mut list: Vec<_> = by_id.into_values().collect();
    list.sort_by(|a, b| a.label.cmp(&b.label).then(a.id.cmp(&b.id)));
    Ok(list)
}

fn choose(
    url: &Url,
    targets: &[Target],
    suggested: Option<usize>,
    learned: Option<&history::Hint>,
) -> Result<Option<dialog::Selection>, String> {
    let origin = format!(
        "{}://{}{}",
        url.scheme(),
        host(url),
        url.port().map_or(String::new(), |p| format!(":{p}"))
    );
    let first = suggested.unwrap_or(0);
    let rows: Vec<_> = std::iter::once(first)
        .chain((0..targets.len()).filter(|i| *i != first))
        .map(|index| dialog::ProfileRow {
            index,
            label: &targets[index].label,
            executable: &targets[index].command[0],
            icon: targets[index].icon.as_deref(),
            supports_private: targets[index].private_command.is_some(),
            suggested: Some(index) == suggested,
        })
        .collect();
    dialog::choose(
        &origin,
        &rows,
        learned.map(|hint| hint.reason.as_str()),
        learned.is_some_and(|hint| hint.private),
    )
}

fn launch(target: &Target, original_url: &str, private: bool) -> Result<(), String> {
    let command = if private {
        target
            .private_command
            .as_ref()
            .ok_or_else(|| format!("{} has no private launch command.", target.label))?
    } else {
        &target.command
    };
    Command::new(&command[0])
        .args(&command[1..])
        .arg(original_url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not start {}: {e}", target.label))
}

#[derive(Serialize)]
struct Choice<'a> {
    version: u8,
    scheme: &'a str,
    host: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    port: Option<u16>,
    #[serde(flatten)]
    keys: history::Keys,
    #[serde(skip_serializing_if = "Option::is_none")]
    suggested_private: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    suggestion_source: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<&'a str>,
    target: &'a str,
    private: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    suggested: Option<&'a str>,
}

fn record(
    state_home: &Path,
    choice: Choice<'_>,
    retry_link: Option<(&str, u64)>,
) -> io::Result<()> {
    let dir = state_home.join(APP);
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(dir.join("choices.jsonl"))?;
    let meta = log.metadata()?;
    if !meta.is_file() || meta.permissions().mode() & 0o077 != 0 {
        return Err(io::Error::other(
            "choices.jsonl must be a private regular file",
        ));
    }
    log.lock()?;
    let pending = retry_link.and_then(|(url, now)| {
        retry::Pending::prepare(&dir, url, choice.target, choice.private, now).ok()
    });
    #[derive(Serialize)]
    struct Recorded<'a> {
        #[serde(flatten)]
        choice: Choice<'a>,
        #[serde(flatten)]
        event: Option<&'a retry::Event>,
    }
    let mut line = serde_json::to_vec(&Recorded {
        choice,
        event: pending.as_ref().map(|(_, e)| e),
    })?;
    line.push(b'\n');
    log.write_all(&line)?;
    if let Some((cache, _)) = pending {
        // A missing cache loses a possible correction, never the successful pick.
        let _ = cache.save();
    }
    Ok(())
}

fn complete_choice(
    target: &Target,
    original_url: &str,
    mut choice: Choice<'_>,
    state_home: Option<&Path>,
    context: Option<&history::Context<'_>>,
) -> Result<(), String> {
    launch(target, original_url, choice.private)?;
    if let Some(state_home) = state_home {
        if let Some(context) = context {
            choice.keys = context.keys(state_home, true);
        }
        let retry_link = context.and_then(|_| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()
                .map(|t| (original_url, t.as_secs()))
        });
        record(state_home, choice, retry_link).map_err(|e| {
            format!("The browser was started, but the choice was not recorded: {e}")
        })?;
    }
    Ok(())
}

fn xdg(var: &str, home: &Path, fallback: &str) -> PathBuf {
    env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(fallback))
}

fn read_config(config_home: &Path) -> Result<Config, String> {
    match fs::read(config_home.join(APP).join("config.json")) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).map_err(|e| format!("Invalid config.json: {e}"))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(format!("Could not read config.json: {e}")),
    }
}

#[derive(Default)]
struct Args {
    ask: bool,
    desktop: bool,
    help: bool,
    list: bool,
    preview: bool,
    source: Option<String>,
    url: Option<String>,
}

fn parse_args(args: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut out = Args::default();
    let mut rest = args;
    let mut positional = false;
    while let Some(arg) = rest.next() {
        match (positional, arg.as_str()) {
            (false, "--") => positional = true,
            (false, "--desktop") => out.desktop = true,
            (false, "--ask") => out.ask = true,
            (false, "--preview") => out.preview = true,
            (false, "--list") => out.list = true,
            (false, "-h" | "--help") => out.help = true,
            (false, "--from") if out.source.is_none() => {
                out.source = Some(rest.next().filter(|s| valid_source(s))
                    .ok_or("--from requires an application ID using letters, digits, dots, underscores or dashes.")?);
            }
            (false, s) if s.starts_with('-') => return Err("Unknown option; see --help.".into()),
            _ if out.url.is_none() => out.url = Some(arg),
            _ => return Err("Expected one URL per invocation.".into()),
        }
    }
    Ok(out)
}

fn run(args: Args) -> Result<(), String> {
    if args.help {
        println!("{HELP}");
        return Ok(());
    }
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("HOME must be an absolute path.")?;
    let config_home = xdg("XDG_CONFIG_HOME", &home, ".config");
    let config = read_config(&config_home)?;
    let targets = targets(
        config.discover.unwrap_or(true),
        config.targets,
        &home,
        &config_home,
    )?;
    if args.list && args.url.is_none() && !args.preview {
        for target in targets {
            println!("{}\t{}", target.id, target.label);
        }
        return Ok(());
    }
    if args.list {
        return Err("--list cannot be combined with a URL or --preview.".into());
    }
    let original_url = args.url.ok_or("A URL is required; see --help.")?;
    let url = parse_link(&original_url)?;
    let source = args.source.as_deref();
    let rule = route(&config.rules, &url, source)?;
    let state_home = xdg("XDG_STATE_HOME", &home, ".local/state");
    let context = (config.record_choices && config.history_suggestions.unwrap_or(true))
        .then(|| history::Context::new(&url, &config.owner_scopes))
        .transpose()?;
    // Even a stale explicit rule takes precedence: ask instead of substituting
    // a learned destination. Only explicit rules may skip the chooser.
    let learned = context
        .as_ref()
        .filter(|_| rule.is_none())
        .and_then(|ctx| history::suggest(&state_home, ctx, &targets));
    let suggested = rule
        .and_then(|r| targets.iter().position(|t| t.id == r.target))
        .or_else(|| learned.as_ref().map(|h| h.index));
    let auto = !args.ask && rule.is_some_and(|r| r.mode == Mode::Auto);
    if targets.is_empty() {
        return Err(
            "No browser profiles found. See the README for how to add a custom target.".into(),
        );
    }
    if args.preview {
        if let Some(hint) = &learned {
            println!(
                "suggest\t{}\t{}\t{}",
                targets[hint.index].id,
                if hint.private { "private" } else { "normal" },
                hint.reason
            );
        } else if let Some(i) = suggested {
            println!(
                "{}\t{}",
                if auto { "auto" } else { "suggest" },
                targets[i].id
            );
        } else {
            println!("ask");
        }
    } else if let Some(i) = suggested.filter(|_| auto) {
        launch(&targets[i], &original_url, false)?;
    } else if let Some(pick) = choose(&url, &targets, suggested, learned.as_ref())? {
        let target = &targets[pick.index];
        complete_choice(
            target,
            &original_url,
            Choice {
                version: 1,
                scheme: url.scheme(),
                host: host(&url),
                port: url.port(),
                keys: Default::default(),
                suggested_private: suggested.map(|_| learned.as_ref().is_some_and(|h| h.private)),
                suggestion_source: suggested.map(|_| {
                    if learned.is_some() {
                        "history"
                    } else {
                        "rule"
                    }
                }),
                source,
                target: &target.id,
                private: pick.private,
                suggested: suggested.map(|i| targets[i].id.as_str()),
            },
            config.record_choices.then_some(state_home.as_path()),
            context.as_ref(),
        )?;
    }
    Ok(())
}

fn main() -> process::ExitCode {
    let mut desktop = false;
    let result = parse_args(
        env::args_os()
            .skip(1)
            .map(|s| s.to_string_lossy().into_owned()),
    )
    .and_then(|args| {
        desktop = args.desktop;
        run(args)
    });
    if let Err(e) = result {
        eprintln!("{APP}: {e}");
        if desktop {
            dialog::show_error(&e);
        }
        process::ExitCode::FAILURE
    } else {
        process::ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod choice_tests {
    use super::*;

    #[test]
    fn invalid_punycode_cannot_match_an_ascii_routing_host() {
        for input in ["https://xn--example-.org/", "https://example.org.xn--/"] {
            assert!(parse_link(input).is_err());
        }
        assert_eq!(
            host(&parse_link("https://bücher.example/").unwrap()),
            "xn--bcher-kva.example"
        );
    }

    #[test]
    fn normal_and_private_requests_keep_the_mode_in_the_dataset() {
        let local = env::temp_dir().join(format!("broutr-choice-log-{}", process::id()));
        let target = Target {
            id: "profile".into(),
            label: "Profile".into(),
            icon: None,
            command: vec!["/usr/bin/true".into()],
            private_command: Some(vec!["/usr/bin/true".into(), "--private-window".into()]),
        };
        let choice = |private| Choice {
            version: 1,
            scheme: "https",
            host: "example.org",
            port: None,
            keys: Default::default(),
            suggested_private: None,
            suggestion_source: None,
            source: None,
            target: &target.id,
            private,
            suggested: None,
        };
        let url = "https://example.org/path?secret=1";
        complete_choice(&target, url, choice(false), None, None).unwrap();
        assert!(!local.exists());
        for private in [false, true] {
            complete_choice(&target, url, choice(private), Some(&local), None).unwrap();
        }
        let log = local.join("broutr/choices.jsonl");
        let text = fs::read_to_string(&log).unwrap();
        assert_eq!(
            fs::metadata(log).unwrap().permissions().mode() & 0o777,
            0o600
        );
        fs::remove_dir_all(local).unwrap();
        let rows: Vec<serde_json::Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(rows.len(), 2);
        for (row, private) in rows.iter().zip([false, true]) {
            assert_eq!(
                row,
                &serde_json::json!({"version":1,"scheme":"https","host":"example.org","target":"profile","private":private})
            );
        }
    }

    #[test]
    fn private_requires_an_explicit_command_and_never_uses_the_normal_one() {
        let target = Target {
            id: "custom".into(),
            label: "Custom".into(),
            icon: None,
            command: vec!["/usr/bin/true".into()],
            private_command: None,
        };
        assert!(launch(&target, "https://example.org", true)
            .unwrap_err()
            .contains("no private launch command"));
    }
}

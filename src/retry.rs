//! Track the most recent confirmation per exact link without putting link fingerprints
//! in the training log. The caller serializes cache and log updates under the log lock.
use crate::history::{digest, local_key, private_file};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const MAX_RECENT: usize = 64;
const EXPIRE: u64 = 300;
pub const FULL: u32 = 240;

#[derive(Default, Deserialize, Serialize)]
pub struct Event {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correction_of: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_seconds: Option<u64>,
}

impl Event {
    // The superseded vote is zero for one minute, then rises to full at five.
    pub fn discount(&self) -> Option<(&str, u32)> {
        let seconds = self.retry_seconds?;
        (seconds < EXPIRE).then_some((
            self.correction_of.as_deref()?,
            seconds.saturating_sub(60) as u32,
        ))
    }
}

#[derive(Serialize, Deserialize)]
struct Recent {
    fingerprint: String,
    id: String,
    time: u64,
    target: String,
    private: bool,
}

pub struct Pending {
    path: PathBuf,
    recent: Vec<Recent>,
}

impl Pending {
    pub fn prepare(
        dir: &Path,
        url: &str,
        target: &str,
        private: bool,
        now: u64,
    ) -> io::Result<(Self, Event)> {
        let key = local_key(dir, true)?;
        let fingerprint = digest(&key, &["retry", url]);
        let path = dir.join("recent.json");
        let mut recent: Vec<Recent> = private_file(&path)
            .ok()
            .and_then(|f| serde_json::from_reader(f.take(256 * 1024)).ok())
            .unwrap_or_default();
        recent.retain(|r| now.checked_sub(r.time).is_some_and(|age| age < EXPIRE));
        let mut random = [0; 16];
        File::open("/dev/urandom")?.read_exact(&mut random)?;
        let id = format!("{:032x}", u128::from_le_bytes(random));
        let mut event = Event {
            event_id: Some(id.clone()),
            ..Default::default()
        };
        if let Some(i) = recent.iter().position(|r| r.fingerprint == fingerprint) {
            let old = recent.remove(i);
            if old.target != target || old.private != private {
                event.correction_of = Some(old.id);
                event.retry_seconds = Some(now - old.time);
            }
        }
        recent.push(Recent {
            fingerprint,
            id,
            time: now,
            target: target.into(),
            private,
        });
        recent.drain(..recent.len().saturating_sub(MAX_RECENT));
        Ok((Self { path, recent }, event))
    }

    pub fn save(self) -> io::Result<()> {
        let tmp = self
            .path
            .with_extension(format!("tmp-{}", std::process::id()));
        let mut out = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        let result = out
            .write_all(&serde_json::to_vec(&self.recent)?)
            .and_then(|_| fs::rename(&tmp, self.path));
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}

//! Platform-independent Windows mute ownership and recovery policy.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const WINDOWS_MARKER: &str = "background-mute.windows.v1.json";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecoveryRecord {
    pub version: u32,
    pub os: String,
    pub endpoint_id: String,
    pub original_muted: bool,
    pub session: u64,
    pub created_at_ms: u64,
}

impl RecoveryRecord {
    fn valid(&self) -> bool {
        self.version == 1
            && self.os == "windows"
            && !self.endpoint_id.is_empty()
            && !self.endpoint_id.contains('\0')
            && self.endpoint_id.len() <= 4096
            && !self.original_muted
            && self.session > 0
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MuteStatus {
    pub pending_recovery: bool,
    pub can_restore: bool,
    pub can_discard: bool,
    pub error: Option<String>,
}

/// All calls (and any COM objects) stay on the worker thread. Only mute bits are exposed.
pub trait EndpointAdapter {
    fn default_endpoint(&mut self) -> Result<String, String>;
    fn read_muted(&mut self, id: &str) -> Result<bool, String>;
    fn set_muted(&mut self, id: &str, muted: bool) -> Result<(), String>;
    fn watch(&mut self, id: &str, initial_muted: bool) -> Result<(), String>;
    fn external_mute_changed(&mut self) -> bool;
    fn unwatch(&mut self);
}

pub struct MuteController<A> {
    pub adapter: A,
    marker: PathBuf,
    record: Option<RecoveryRecord>,
    pending: bool,
    owned: bool,
    recording: bool,
    enabled: bool,
    session: u64,
    deadline: Option<Instant>,
    error: Option<String>,
}

impl<A: EndpointAdapter> MuteController<A> {
    pub fn new(adapter: A, marker: PathBuf, enabled: bool) -> Self {
        let pending = marker.exists();
        use std::io::Read;
        let record = std::fs::File::open(&marker).ok().and_then(|file| {
            let mut data = Vec::new();
            file.take(16_385).read_to_end(&mut data).ok()?;
            // Bound parsing; a corrupt/unknown record is discard-only, never default-device recovery.
            if data.len() > 16_384 {
                return None;
            }
            serde_json::from_slice::<RecoveryRecord>(&data)
                .ok()
                .filter(RecoveryRecord::valid)
        });
        Self {
            adapter,
            marker,
            record,
            pending,
            owned: false,
            recording: false,
            enabled,
            session: 0,
            deadline: None,
            error: if pending {
                Some("recovery".into())
            } else {
                None
            },
        }
    }

    pub fn status(&self) -> MuteStatus {
        MuteStatus {
            pending_recovery: self.pending && !self.owned,
            can_restore: self.record.is_some() && !self.recording,
            can_discard: !self.recording && !self.owned,
            error: self.error.clone(),
        }
    }

    pub fn report_error(&mut self, stage: &str) {
        self.error = Some(stage.into());
    }

    pub fn wait_duration(&self) -> Duration {
        self.deadline
            .map(|at| at.saturating_duration_since(Instant::now()))
            .unwrap_or(Duration::from_millis(100))
            .min(Duration::from_millis(100))
    }

    pub fn recording_changed(&mut self, recording: bool) {
        self.observe_external_change();
        self.recording = recording;
        self.session = self.session.wrapping_add(1).max(1);
        self.deadline = if recording && self.enabled && !self.pending {
            Some(Instant::now() + Duration::from_millis(500))
        } else {
            None
        };
        if !recording {
            self.restore_owned();
        }
    }

    pub fn enabled_changed(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.deadline = None;
            self.observe_external_change();
            self.restore_owned();
        }
        // Enabling in the middle of a recording never re-arms its delayed mute.
    }

    pub fn tick(&mut self) {
        self.observe_external_change();
        if self.deadline.is_some_and(|at| Instant::now() >= at) {
            self.deadline = None;
            if self.recording && self.enabled && !self.pending {
                if let Err(stage) = self.mute() {
                    self.error = Some(stage);
                }
            }
        }
    }

    fn mute(&mut self) -> Result<(), String> {
        let id = self
            .adapter
            .default_endpoint()
            .map_err(|_| "device".to_string())?;
        if self
            .adapter
            .read_muted(&id)
            .map_err(|_| "query".to_string())?
        {
            return Ok(());
        }
        self.adapter
            .watch(&id, false)
            .map_err(|_| "notification".to_string())?;
        let record = RecoveryRecord {
            version: 1,
            os: "windows".into(),
            endpoint_id: id.clone(),
            original_muted: false,
            session: self.session,
            created_at_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
                .min(u64::MAX as u128) as u64,
        };
        if publish_record(&self.marker, &record).is_err() {
            self.adapter.unwatch();
            // Never overwrite an existing, possibly unresolved recovery task.
            self.pending = self.marker.exists();
            return Err("marker".into());
        }
        self.record = Some(record);
        self.pending = true;
        self.owned = true;
        // Registration/persistence can take time. Do not override a user mute observed meanwhile.
        if self.adapter.external_mute_changed() || self.adapter.read_muted(&id).ok() != Some(false)
        {
            self.adapter.unwatch();
            self.owned = false;
            if !self.clear_record() {
                return Err("marker".into());
            }
            return Ok(());
        }
        // Unknown SetMute outcomes retain ownership and the durable recovery record.
        self.adapter
            .set_muted(&id, true)
            .map_err(|_| "mute".to_string())?;
        if self.adapter.read_muted(&id).ok() != Some(true) {
            return Err("mute".into());
        }
        self.error = None;
        Ok(())
    }

    fn observe_external_change(&mut self) {
        if self.owned && self.adapter.external_mute_changed() {
            self.owned = false;
            self.adapter.unwatch();
            // External takeover must NEVER lead to automatic unmute, even if unlink fails.
            if !self.clear_record() {
                self.error = Some("marker".into());
            }
        }
    }

    fn restore_owned(&mut self) {
        if self.owned && self.restore_record().is_err() {
            self.error = Some("restore".into());
            // Relinquish automatic retries; only an explicit user recovery may retry.
            self.owned = false;
            self.adapter.unwatch();
        }
    }

    fn restore_record(&mut self) -> Result<(), String> {
        let record = self.record.as_ref().ok_or("record")?;
        let id = record.endpoint_id.clone();
        if self.adapter.read_muted(&id).map_err(|_| "device")? {
            self.adapter.set_muted(&id, false).map_err(|_| "restore")?;
        }
        if self.adapter.read_muted(&id).ok() != Some(false) {
            return Err("restore".into());
        }
        self.adapter.unwatch();
        if !self.clear_record() {
            return Err("marker".into());
        }
        Ok(())
    }

    fn clear_record(&mut self) -> bool {
        match std::fs::remove_file(&self.marker) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return false,
        }
        self.pending = false;
        self.owned = false;
        self.record = None;
        self.error = None;
        true
    }

    /// Startup records are historical evidence, not proof of present ownership.
    pub fn resolve_recovery(&mut self, restore: bool) -> Result<(), String> {
        if self.recording || self.owned {
            return Err("recording".into());
        }
        if restore {
            self.restore_record()
        } else {
            if self.clear_record() {
                Ok(())
            } else {
                Err("marker".into())
            }
        }
    }

    pub fn shutdown(&mut self) {
        self.recording = false;
        self.deadline = None;
        self.observe_external_change();
        self.restore_owned();
        self.adapter.unwatch();
    }
}

fn publish_record(path: &Path, record: &RecoveryRecord) -> std::io::Result<()> {
    use std::io::Write;
    let parent = path
        .parent()
        .ok_or_else(|| std::io::Error::other("marker parent"))?;
    std::fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(
        ".background-mute-{}-{}.tmp",
        std::process::id(),
        record.session
    ));
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(&serde_json::to_vec(record)?)?;
        file.sync_all()?;
        drop(file);
        // Atomic same-directory publication without replacement of a pending record.
        std::fs::hard_link(&temporary, path)
    })();
    let _ = std::fs::remove_file(temporary);
    result
}

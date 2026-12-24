use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub const ETC_DIR: &str = "/etc/study-bitch";
pub const SECRETS_FILE: &str = "/etc/study-bitch/secrets.json";
pub const CONFIG_FILE: &str = "/etc/study-bitch/config.json";
pub const STATE_FILE: &str = "/var/lib/study-bitch/state.json";
pub const STATE_DIR: &str = "/var/lib/study-bitch";
pub const RUN_DIR: &str = "/run/study-bitch";
pub const SOCKET_PATH: &str = "/run/study-bitch/daemon.sock";
pub const DIST_DIR: &str = "/opt/study-bitch/dist";

pub const POLICY_DIRS: &[&str] = &[
    "/etc/chromium/policies/managed",
    "/etc/brave/policies/managed",
];
pub const POLICY_FILENAME: &str = "study-bitch.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnhookConfig {
    pub home: bool,
    pub sidebar: bool,
    pub shorts: bool,
    pub comments: bool,
    pub endscreens: bool,
    pub autoplay: bool,
    pub notifications: bool,
    #[serde(rename = "redirectShortsToWatch")]
    pub redirect_shorts_to_watch: bool,
}

impl Default for UnhookConfig {
    fn default() -> Self {
        Self {
            home: true,
            sidebar: true,
            shorts: true,
            comments: true,
            endscreens: true,
            autoplay: true,
            notifications: true,
            redirect_shorts_to_watch: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallMeta {
    pub extension_id: String,
    #[serde(default = "default_update_port")]
    pub update_port: u16,
    #[serde(default = "default_devtools_blocked")]
    pub block_devtools_when_locked: bool,
}

fn default_update_port() -> u16 {
    38421
}

fn default_devtools_blocked() -> bool {
    false
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScheduleConfig {
    pub enabled: bool,
    pub days: Vec<u8>, // 1=Mon .. 7=Sun
    pub start_min: u16, // minutes since midnight (0..1439)
    pub end_min: u16,   // minutes since midnight (0..1439), supports overnight if end < start
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        Self {
            enabled: false, // off by default
            days: vec![1, 2, 3, 4, 5, 6],
            start_min: 16 * 60, // 16:00
            end_min: 22 * 60,   // 22:00
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppState {
    pub locked: bool,
    pub mode: String, // "blocklist" | "allowlist"
    pub tab_action: String, // "redirect" | "close"
    pub unlocked_until: Option<u64>,
    #[serde(default)]
    pub session_lock_until: Option<u64>,
    #[serde(default)]
    pub schedule: ScheduleConfig,
    pub blocklist: Vec<String>,
    pub allowlist: Vec<String>,
    #[serde(default = "default_keywords")]
    pub keywords: Vec<String>,
    pub unhook: UnhookConfig,
    pub extension_id: String,
    pub update_port: u16,
    pub block_devtools_when_locked: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            locked: false,
            mode: "blocklist".to_string(),
            tab_action: "redirect".to_string(),
            unlocked_until: None,
            session_lock_until: None,
            schedule: ScheduleConfig::default(),
            blocklist: default_blocklist(),
            allowlist: default_allowlist(),
            keywords: default_keywords(),
            unhook: UnhookConfig::default(),
            extension_id: String::new(),
            update_port: default_update_port(),
            block_devtools_when_locked: false,
        }
    }
}

pub fn default_blocklist() -> Vec<String> {
    [
        "instagram.com",
        "x.com",
        "twitter.com",
        "reddit.com",
        "tiktok.com",
        "facebook.com",
        "threads.net",
        "twitch.tv",
        "netflix.com",
        "primevideo.com",
        "hotstar.com",
        "pinterest.com",
        "tumblr.com",
        "9gag.com",
        "discord.com",
        "youtube.com/shorts",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

pub fn default_allowlist() -> Vec<String> {
    [
        "scholar.google.com",
        "arxiv.org",
        "wikipedia.org",
        "github.com",
        "stackoverflow.com",
        "developer.mozilla.org",
        "youtube.com",
        "docs.google.com",
        "drive.google.com",
        "notion.so",
        "localhost",
        "127.0.0.1",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

pub fn default_keywords() -> Vec<String> {
    [
        "free online",
        "watch free",
        "full movie",
        "full game",
        "playthrough",
        "stand up comedy",
        "standup comedy",
        "reels",
        "memes",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

pub fn normalize_keywords(list: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in list {
        let clean = item.trim().to_lowercase();
        if !clean.is_empty() && !out.contains(&clean) {
            out.push(clean);
        }
    }
    out
}

pub fn normalize_entry(raw: &str) -> String {
    let mut s = raw.trim().to_lowercase();
    if let Some(rest) = s.strip_prefix("https://") {
        s = rest.to_string();
    } else if let Some(rest) = s.strip_prefix("http://") {
        s = rest.to_string();
    }
    if let Some(rest) = s.strip_prefix("www.") {
        s = rest.to_string();
    }
    while s.ends_with('/') {
        s.pop();
    }
    s
}

pub fn normalize_list(list: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in list {
        let clean = normalize_entry(item);
        if !clean.is_empty() && !out.contains(&clean) {
            out.push(clean);
        }
    }
    out
}

pub fn atomic_write(path: &Path, bytes: &[u8], mode: u32) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp: PathBuf = path.with_extension("tmp");
    let mut f = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    fs::set_permissions(&tmp, fs::Permissions::from_mode(mode))?;
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn load_state(path: &Path) -> AppState {
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(state) = serde_json::from_str::<AppState>(&raw) {
            return state;
        }
    }
    AppState::default()
}

pub fn save_state(path: &Path, state: &AppState) -> std::io::Result<()> {
    let json = serde_json::to_vec_pretty(state)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    atomic_write(path, &json, 0o644)
}

pub fn load_install_meta() -> Option<InstallMeta> {
    let raw = fs::read_to_string(CONFIG_FILE).ok()?;
    serde_json::from_str::<InstallMeta>(&raw).ok()
}

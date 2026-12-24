use crate::config::{
    atomic_write, load_install_meta, load_state, normalize_keywords, normalize_list, save_state,
    AppState, ScheduleConfig, DIST_DIR, RUN_DIR, SECRETS_FILE, SOCKET_PATH, STATE_DIR, STATE_FILE,
};
use crate::policy;
use crate::totp::{self, RecoveryHash, Secrets};
use qrcode::render::svg;
use qrcode::QrCode;
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn load_secrets() -> Result<Secrets, String> {
    let raw = fs::read_to_string(SECRETS_FILE)
        .map_err(|_| "not set up yet. run: sudo study-bitch setup".to_string())?;
    serde_json::from_str::<Secrets>(&raw).map_err(|e| format!("corrupt secrets file: {}", e))
}

pub fn save_secrets(secrets: &Secrets) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(secrets).map_err(|e| e.to_string())?;
    atomic_write(Path::new(SECRETS_FILE), &bytes, 0o600).map_err(|e| e.to_string())
}

struct PendingSetup {
    secret: String,
    uri: String,
    plain_codes: Vec<String>,
    recovery_hashes: Vec<RecoveryHash>,
}

struct DaemonCtx {
    state: AppState,
    pending_setup: Option<PendingSetup>,
}

fn is_sealed() -> bool {
    Path::new(SECRETS_FILE).exists()
}

fn render_qr_svg(uri: &str) -> Result<String, String> {
    let code = QrCode::new(uri.as_bytes()).map_err(|e| e.to_string())?;
    Ok(code
        .render::<svg::Color>()
        .min_dimensions(220, 220)
        .dark_color(svg::Color("#0a0a0a"))
        .light_color(svg::Color("#f2f2f2"))
        .quiet_zone(true)
        .build())
}

fn local_weekday_and_minute() -> Option<(u8, u16)> {
    // uses system local timezone cleanly with zero extra crates
    let out = Command::new("date").arg("+%u:%H:%M").output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    let mut parts = s.trim().split(':');
    let day: u8 = parts.next()?.parse().ok()?;
    let hour: u16 = parts.next()?.parse().ok()?;
    let min: u16 = parts.next()?.parse().ok()?;
    Some((day, hour * 60 + min))
}

fn is_in_schedule(schedule: &ScheduleConfig, day: u8, minute: u16) -> bool {
    if !schedule.enabled {
        return false;
    }
    let start = schedule.start_min;
    let end = schedule.end_min;
    if start == end {
        return schedule.days.contains(&day);
    }
    if start < end {
        schedule.days.contains(&day) && minute >= start && minute < end
    } else {
        // overnight window (e.g. 22:00 -> 06:00)
        let prev_day = if day == 1 { 7 } else { day - 1 };
        (schedule.days.contains(&day) && minute >= start)
            || (schedule.days.contains(&prev_day) && minute < end)
    }
}

fn state_to_value(state: &AppState) -> Value {
    json!({
        "locked": state.locked,
        "mode": state.mode,
        "tab_action": state.tab_action,
        "unlocked_until": state.unlocked_until,
        "session_lock_until": state.session_lock_until,
        "schedule": state.schedule,
        "blocklist": state.blocklist,
        "allowlist": state.allowlist,
        "keywords": state.keywords,
        "unhook": state.unhook,
        "sealed": is_sealed(),
    })
}

fn handle_request(req: Value, shared: &Arc<Mutex<DaemonCtx>>) -> Value {
    let action = req.get("action").and_then(|v| v.as_str()).unwrap_or("");
    let mut ctx = shared.lock().unwrap();
    let state = &mut ctx.state;

    match action {
        "get_status" => json!({ "ok": true, "state": state_to_value(state) }),
        "setup_begin" => {
            if is_sealed() {
                return json!({ "ok": false, "error": "already sealed." });
            }
            let pending = ctx.pending_setup.get_or_insert_with(|| {
                let secret = totp::generate_secret();
                let uri = totp::build_otpauth_uri(&secret, "study-bitch");
                let (plain_codes, recovery_hashes) = totp::generate_recovery_codes(8);
                PendingSetup {
                    secret,
                    uri,
                    plain_codes,
                    recovery_hashes,
                }
            });
            let qr_svg = match render_qr_svg(&pending.uri) {
                Ok(s) => s,
                Err(e) => return json!({ "ok": false, "error": e }),
            };
            json!({
                "ok": true,
                "uri": pending.uri,
                "secret": pending.secret,
                "qr_svg": qr_svg,
                "recovery_codes": pending.plain_codes,
            })
        }
        "setup_confirm" => {
            if is_sealed() {
                return json!({ "ok": false, "error": "already sealed." });
            }
            let code = req.get("code").and_then(|v| v.as_str()).unwrap_or("");
            let (secret, hashes) = match ctx.pending_setup.as_ref() {
                Some(p) => (p.secret.clone(), p.recovery_hashes.clone()),
                None => return json!({ "ok": false, "error": "start setup first." }),
            };
            if let Some(step) = totp::verify_totp(&secret, code, now_secs(), None, 1) {
                let secrets = Secrets {
                    secret_base32: secret,
                    last_step: Some(step),
                    recovery_hashes: hashes,
                    failed_attempts: 0,
                    locked_out_until: 0,
                };
                if let Err(e) = save_secrets(&secrets) {
                    return json!({ "ok": false, "error": e });
                }
                ctx.pending_setup = None;
                ctx.state.locked = false;
                ctx.state.unlocked_until = None;
                ctx.state.session_lock_until = None;
                let _ = save_state(Path::new(STATE_FILE), &ctx.state);
                let _ = policy::apply_policies(&ctx.state);
                json!({ "ok": true, "state": state_to_value(&ctx.state) })
            } else {
                json!({ "ok": false, "error": "code didn't match. check phone clock and try again." })
            }
        }
        "lock" => {
            let now = now_secs();
            let until_epoch = req
                .get("until_epoch")
                .and_then(|v| v.as_u64())
                .filter(|&t| t > now);
            let mins = req
                .get("minutes")
                .and_then(|v| v.as_u64())
                .filter(|&m| m > 0)
                .map(|m| m.clamp(1, 24 * 60 * 7));
            state.locked = true;
            state.unlocked_until = None;
            state.session_lock_until = if let Some(t) = until_epoch {
                Some(t)
            } else {
                mins.map(|m| now + m * 60)
            };
            let _ = save_state(Path::new(STATE_FILE), state);
            let _ = policy::apply_policies(state);
            json!({ "ok": true, "state": state_to_value(state) })
        }
        "set_schedule" => {
            if state.locked {
                return json!({
                    "ok": false,
                    "error": "locked: can only change schedule when blocker is off."
                });
            }
            if let Some(sched_val) = req.get("schedule") {
                if let Ok(mut parsed) = serde_json::from_value::<ScheduleConfig>(sched_val.clone()) {
                    parsed.start_min = parsed.start_min.min(1439);
                    parsed.end_min = parsed.end_min.min(1439);
                    parsed.days.retain(|&d| (1..=7).contains(&d));
                    state.schedule = parsed;
                    let _ = save_state(Path::new(STATE_FILE), state);
                    let _ = policy::apply_policies(state);
                    return json!({ "ok": true, "state": state_to_value(state) });
                }
            }
            json!({ "ok": false, "error": "invalid schedule." })
        }
        "unlock" => {
            let code = req.get("code").and_then(|v| v.as_str()).unwrap_or("");
            // minutes == 0 (or stay_off: true) unlocks indefinitely until manually locked or scheduled
            let stay_off = req.get("stay_off").and_then(|v| v.as_bool()).unwrap_or(false);
            let minutes = if stay_off {
                0
            } else {
                req.get("minutes")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0)
                    .min(24 * 60)
            };

            let mut secrets = match load_secrets() {
                Ok(s) => s,
                Err(e) => return json!({ "ok": false, "error": e }),
            };

            let now = now_secs();
            let result = totp::verify_code_with_backoff(&mut secrets, code, now);
            let _ = save_secrets(&secrets);

            match result {
                Ok(method) => {
                    state.locked = false;
                    state.session_lock_until = None;
                    state.unlocked_until = if minutes > 0 {
                        Some(now + minutes * 60)
                    } else {
                        None
                    };
                    let _ = save_state(Path::new(STATE_FILE), &state);
                    let _ = policy::apply_policies(&state);
                    json!({
                        "ok": true,
                        "method": method,
                        "state": state_to_value(&state)
                    })
                }
                Err(err) => json!({ "ok": false, "error": err }),
            }
        }
        "set_mode" => {
            let target = req.get("mode").and_then(|v| v.as_str()).unwrap_or("blocklist");
            if state.locked && state.mode == "allowlist" && target == "blocklist" {
                return json!({
                    "ok": false,
                    "error": "locked: switching back from allowlist needs a 2fa code."
                });
            }
            state.mode = if target == "allowlist" {
                "allowlist".to_string()
            } else {
                "blocklist".to_string()
            };
            let _ = save_state(Path::new(STATE_FILE), &state);
            let _ = policy::apply_policies(&state);
            json!({ "ok": true, "state": state_to_value(&state) })
        }
        "update_rules" => {
            let req_mode = req.get("mode").and_then(|v| v.as_str());
            let req_tab = req.get("tab_action").and_then(|v| v.as_str());
            let req_block = req.get("blocklist").and_then(|v| v.as_array()).map(|arr| {
                let raw: Vec<String> = arr
                    .iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect();
                normalize_list(&raw)
            });
            let req_allow = req.get("allowlist").and_then(|v| v.as_array()).map(|arr| {
                let raw: Vec<String> = arr
                    .iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect();
                normalize_list(&raw)
            });
            let req_keywords = req.get("keywords").and_then(|v| v.as_array()).map(|arr| {
                let raw: Vec<String> = arr
                    .iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect();
                normalize_keywords(&raw)
            });

            if state.locked {
                // while locked, only allow tightening changes
                if let Some(m) = req_mode {
                    if state.mode == "allowlist" && m != "allowlist" {
                        return json!({
                            "ok": false,
                            "error": "locked: can't loosen from allowlist without 2fa."
                        });
                    }
                    if m == "allowlist" {
                        state.mode = "allowlist".to_string();
                    }
                }
                if let Some(new_block) = req_block {
                    for entry in new_block {
                        if !state.blocklist.contains(&entry) {
                            state.blocklist.push(entry);
                        }
                    }
                }
                if let Some(new_allow) = req_allow {
                    state.allowlist.retain(|e| new_allow.contains(e));
                }
                if let Some(new_kw) = req_keywords {
                    for kw in new_kw {
                        if !state.keywords.contains(&kw) {
                            state.keywords.push(kw);
                        }
                    }
                }
                if let Some(uh) = req.get("unhook").and_then(|v| v.as_object()) {
                    if uh.get("home").and_then(|v| v.as_bool()) == Some(true) {
                        state.unhook.home = true;
                    }
                    if uh.get("sidebar").and_then(|v| v.as_bool()) == Some(true) {
                        state.unhook.sidebar = true;
                    }
                    if uh.get("shorts").and_then(|v| v.as_bool()) == Some(true) {
                        state.unhook.shorts = true;
                    }
                    if uh.get("comments").and_then(|v| v.as_bool()) == Some(true) {
                        state.unhook.comments = true;
                    }
                    if uh.get("endscreens").and_then(|v| v.as_bool()) == Some(true) {
                        state.unhook.endscreens = true;
                    }
                    if uh.get("autoplay").and_then(|v| v.as_bool()) == Some(true) {
                        state.unhook.autoplay = true;
                    }
                    if uh.get("notifications").and_then(|v| v.as_bool()) == Some(true) {
                        state.unhook.notifications = true;
                    }
                    if uh.get("redirectShortsToWatch").and_then(|v| v.as_bool()) == Some(false) {
                        state.unhook.redirect_shorts_to_watch = false;
                    }
                }
                if let Some(t) = req_tab {
                    if t == "close" {
                        state.tab_action = "close".to_string();
                    }
                }
            } else {
                // unlocked: full edits allowed
                if let Some(m) = req_mode {
                    state.mode = if m == "allowlist" {
                        "allowlist".to_string()
                    } else {
                        "blocklist".to_string()
                    };
                }
                if let Some(t) = req_tab {
                    state.tab_action = if t == "close" {
                        "close".to_string()
                    } else {
                        "redirect".to_string()
                    };
                }
                if let Some(new_block) = req_block {
                    state.blocklist = new_block;
                }
                if let Some(new_allow) = req_allow {
                    state.allowlist = new_allow;
                }
                if let Some(new_kw) = req_keywords {
                    state.keywords = new_kw;
                }
                if let Some(sched_val) = req.get("schedule") {
                    if let Ok(mut parsed) = serde_json::from_value::<ScheduleConfig>(sched_val.clone()) {
                        parsed.start_min = parsed.start_min.min(1439);
                        parsed.end_min = parsed.end_min.min(1439);
                        parsed.days.retain(|&d| (1..=7).contains(&d));
                        state.schedule = parsed;
                    }
                }
                if let Some(uh) = req.get("unhook") {
                    if let Ok(parsed) = serde_json::from_value(uh.clone()) {
                        state.unhook = parsed;
                    }
                }
            }

            let _ = save_state(Path::new(STATE_FILE), &state);
            let _ = policy::apply_policies(&state);
            json!({ "ok": true, "state": state_to_value(&state) })
        }
        "verify_uninstall" => {
            let code = req.get("code").and_then(|v| v.as_str()).unwrap_or("");
            let mut secrets = match load_secrets() {
                Ok(s) => s,
                Err(e) => return json!({ "ok": false, "error": e }),
            };
            let res = totp::verify_code_with_backoff(&mut secrets, code, now_secs());
            let _ = save_secrets(&secrets);
            match res {
                Ok(method) => json!({ "ok": true, "method": method }),
                Err(e) => json!({ "ok": false, "error": e }),
            }
        }
        _ => json!({ "ok": false, "error": "unknown action" }),
    }
}

fn handle_unix_client(stream: UnixStream, shared: Arc<Mutex<DaemonCtx>>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    if reader.read_line(&mut line).is_ok() && !line.trim().is_empty() {
        let req: Value = serde_json::from_str(&line).unwrap_or_else(|_| json!({}));
        let resp = handle_request(req, &shared);
        let mut out = stream;
        let _ = writeln!(out, "{}", resp);
        let _ = out.flush();
    }
}

fn serve_http_updates(port: u16) {
    let addr = format!("127.0.0.1:{}", port);
    let listener = match TcpListener::bind(&addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("study-bitchd: update server bind failed on {}: {}", addr, e);
            return;
        }
    };
    for incoming in listener.incoming().flatten() {
        thread::spawn(move || handle_http_conn(incoming));
    }
}

fn handle_http_conn(mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let mut buf = [0u8; 1024];
    let n = stream.read(&mut buf).unwrap_or(0);
    if n == 0 {
        return;
    }
    let req = String::from_utf8_lossy(&buf[..n]);
    let first_line = req.lines().next().unwrap_or("");
    let raw_path = first_line.split_whitespace().nth(1).unwrap_or("/");
    let path = raw_path.split('?').next().unwrap_or("/");

    let (file_path, content_type) = match path {
        "/updates.xml" => (format!("{}/updates.xml", DIST_DIR), "application/xml"),
        "/study-bitch.crx" => (
            format!("{}/study-bitch.crx", DIST_DIR),
            "application/x-chrome-extension",
        ),
        _ => {
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
            return;
        }
    };

    match fs::read(&file_path) {
        Ok(body) => {
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                content_type,
                body.len()
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(&body);
        }
        Err(_) => {
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
        }
    }
}

pub fn run_daemon() -> Result<(), String> {
    fs::create_dir_all(STATE_DIR).map_err(|e| e.to_string())?;
    fs::create_dir_all(RUN_DIR).map_err(|e| e.to_string())?;

    let mut state = load_state(Path::new(STATE_FILE));
    if let Some(meta) = load_install_meta() {
        state.extension_id = meta.extension_id;
        state.update_port = meta.update_port;
        state.block_devtools_when_locked = meta.block_devtools_when_locked;
    }

    let port = state.update_port;
    let _ = save_state(Path::new(STATE_FILE), &state);
    let _ = policy::apply_policies(&state);

    let shared = Arc::new(Mutex::new(DaemonCtx {
        state,
        pending_setup: None,
    }));

    // auto-relock / schedule / manual session timer thread
    let timer_state = Arc::clone(&shared);
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(5));
        let now = now_secs();
        let mut ctx = timer_state.lock().unwrap();
        let s = &mut ctx.state;
        let mut changed = false;

        // 1. temporary 2fa unlock expired -> relock
        if !s.locked {
            if let Some(until) = s.unlocked_until {
                if now >= until {
                    s.locked = true;
                    s.unlocked_until = None;
                    changed = true;
                }
            }
        }

        // 2. manual timed session lock expired -> unlock
        if s.locked {
            if let Some(sess_until) = s.session_lock_until {
                if now >= sess_until {
                    s.session_lock_until = None;
                    s.locked = false;
                    changed = true;
                }
            }
        }

        // 3. scheduled window check (only when no active manual session or temporary unlock)
        if s.schedule.enabled && s.session_lock_until.is_none() && s.unlocked_until.is_none() {
            if let Some((day, min)) = local_weekday_and_minute() {
                let should_lock = is_in_schedule(&s.schedule, day, min);
                if s.locked != should_lock {
                    s.locked = should_lock;
                    changed = true;
                }
            }
        }

        if changed {
            let _ = save_state(Path::new(STATE_FILE), s);
            let _ = policy::apply_policies(s);
        }
    });

    // localhost CRX update manifest server
    thread::spawn(move || serve_http_updates(port));

    // unix socket listener
    let _ = fs::remove_file(SOCKET_PATH);
    let listener = UnixListener::bind(SOCKET_PATH).map_err(|e| e.to_string())?;
    // readable/writable so the unprivileged native-host bridge can talk to the daemon
    // (no secrets are ever returned over this socket)
    let _ = fs::set_permissions(SOCKET_PATH, fs::Permissions::from_mode(0o666));

    for incoming in listener.incoming().flatten() {
        let s = Arc::clone(&shared);
        thread::spawn(move || handle_unix_client(incoming, s));
    }
    Ok(())
}

pub fn send_rpc(req: &Value) -> Result<Value, String> {
    let mut stream = UnixStream::connect(SOCKET_PATH)
        .map_err(|_| "daemon isn't running. check: systemctl status study-bitchd".to_string())?;
    let mut msg = serde_json::to_string(req).map_err(|e| e.to_string())?;
    msg.push('\n');
    stream.write_all(msg.as_bytes()).map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;

    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    serde_json::from_str(&line).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_handles_normal_overnight_and_disabled() {
        let mut s = ScheduleConfig::default();
        assert!(!is_in_schedule(&s, 1, 17 * 60)); // off by default

        s.enabled = true;
        s.days = vec![1, 2, 3, 4, 5];
        s.start_min = 16 * 60;
        s.end_min = 22 * 60;
        assert!(is_in_schedule(&s, 1, 16 * 60));
        assert!(is_in_schedule(&s, 5, 21 * 60 + 59));
        assert!(!is_in_schedule(&s, 5, 22 * 60));
        assert!(!is_in_schedule(&s, 6, 17 * 60)); // Saturday off

        // overnight 22:00 -> 06:00 on Mon
        s.days = vec![1];
        s.start_min = 22 * 60;
        s.end_min = 6 * 60;
        assert!(is_in_schedule(&s, 1, 23 * 60));
        assert!(is_in_schedule(&s, 2, 5 * 60 + 30)); // Tue morning belongs to Mon night
        assert!(!is_in_schedule(&s, 2, 6 * 60));
    }
}

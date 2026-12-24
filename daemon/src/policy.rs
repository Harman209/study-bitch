use crate::config::{atomic_write, AppState, POLICY_DIRS, POLICY_FILENAME};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn url_pattern(entry: &str) -> String {
    if entry.contains('/') {
        format!("*://*.{}*", entry)
    } else {
        entry.to_string()
    }
}

pub fn build_policy_json(state: &AppState) -> Value {
    let mut map = serde_json::Map::new();

    if !state.extension_id.is_empty() {
        let update_url = format!("http://127.0.0.1:{}/updates.xml", state.update_port);
        map.insert(
            "ExtensionInstallForcelist".to_string(),
            json!([format!("{};{}", state.extension_id, update_url)]),
        );
        map.insert(
            "ExtensionSettings".to_string(),
            json!({
                state.extension_id.clone(): {
                    "installation_mode": "force_installed",
                    "update_url": update_url,
                    "toolbar_pin": "force_pinned"
                }
            }),
        );
    }

    if state.locked {
        // disable incognito & guest mode so distractions can't dodge the extension
        map.insert("IncognitoModeAvailability".to_string(), json!(1));
        map.insert("BrowserGuestModeEnabled".to_string(), json!(false));

        if state.block_devtools_when_locked {
            map.insert("DeveloperToolsAvailability".to_string(), json!(2));
        }

        if state.mode == "allowlist" {
            let mut allow: Vec<String> = state
                .allowlist
                .iter()
                .map(|e| url_pattern(e))
                .collect();
            allow.push("chrome://*".to_string());
            allow.push("brave://*".to_string());
            if !state.extension_id.is_empty() {
                allow.push(format!("chrome-extension://{}/*", state.extension_id));
            }
            map.insert("URLBlocklist".to_string(), json!(["*"]));
            map.insert("URLAllowlist".to_string(), json!(allow));
        } else {
            let blocks: Vec<String> = state
                .blocklist
                .iter()
                .map(|e| url_pattern(e))
                .collect();
            map.insert("URLBlocklist".to_string(), json!(blocks));
        }
    }

    Value::Object(map)
}

pub fn apply_policies_to_dirs(state: &AppState, dirs: &[&str]) -> std::io::Result<()> {
    let payload = serde_json::to_vec_pretty(&build_policy_json(state))
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    for dir in dirs {
        let p = Path::new(dir);
        if p.is_dir() {
            atomic_write(&p.join(POLICY_FILENAME), &payload, 0o644)?;
        }
    }
    Ok(())
}

pub fn apply_policies(state: &AppState) -> std::io::Result<()> {
    apply_policies_to_dirs(state, POLICY_DIRS)
}

pub fn remove_policies_from_dirs(dirs: &[&str]) {
    for dir in dirs {
        let path = Path::new(dir).join(POLICY_FILENAME);
        let _ = fs::remove_file(path);
    }
}

pub fn remove_policies() {
    remove_policies_from_dirs(POLICY_DIRS);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn policy_preserves_other_files_and_toggles_incognito() {
        let uniq = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("sb-pol-{}", uniq));
        fs::create_dir_all(&dir).unwrap();
        let other = dir.join("omarchy.json");
        fs::write(&other, r#"{"keep":true}"#).unwrap();

        let mut state = AppState::default();
        state.extension_id = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string();
        state.locked = true;
        apply_policies_to_dirs(&state, &[dir.to_str().unwrap()]).unwrap();

        let written: Value =
            serde_json::from_str(&fs::read_to_string(dir.join(POLICY_FILENAME)).unwrap()).unwrap();
        assert_eq!(written["IncognitoModeAvailability"], 1);
        assert!(written["ExtensionInstallForcelist"].is_array());
        assert!(other.exists());

        state.locked = false;
        apply_policies_to_dirs(&state, &[dir.to_str().unwrap()]).unwrap();
        let unlocked: Value =
            serde_json::from_str(&fs::read_to_string(dir.join(POLICY_FILENAME)).unwrap()).unwrap();
        assert!(unlocked.get("IncognitoModeAvailability").is_none());

        remove_policies_from_dirs(&[dir.to_str().unwrap()]);
        assert!(!dir.join(POLICY_FILENAME).exists());
        assert!(other.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn allowlist_mode_blocks_star_and_allows_extension() {
        let mut state = AppState::default();
        state.locked = true;
        state.extension_id = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".to_string();
        state.mode = "allowlist".to_string();
        let pol = build_policy_json(&state);
        assert_eq!(pol["URLBlocklist"], json!(["*"]));
        let allow = pol["URLAllowlist"].as_array().unwrap();
        assert!(allow.iter().any(|v| v.as_str().unwrap().contains("extension://bbbb")));
    }
}

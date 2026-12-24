mod config;
mod daemon;
mod native_host;
mod policy;
mod totp;

use config::{ETC_DIR, SECRETS_FILE};
use daemon::{load_secrets, now_secs, run_daemon, save_secrets, send_rpc};
use native_host::run_native_host;
use serde_json::json;
use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::process::Command;
use totp::{build_otpauth_uri, generate_recovery_codes, generate_secret, verify_totp, Secrets};

fn prompt(label: &str) -> String {
    print!("{}", label);
    let _ = io::stdout().flush();
    let mut line = String::new();
    let _ = io::stdin().lock().read_line(&mut line);
    line.trim().to_string()
}

fn cmd_setup() -> Result<(), String> {
    fs::create_dir_all(ETC_DIR).map_err(|e| e.to_string())?;
    if std::path::Path::new(SECRETS_FILE).exists() {
        return Err("already set up. uninstall first if you want to rotate secrets.".to_string());
    }

    let account = prompt("account label (e.g. your name): ");
    let account = if account.is_empty() {
        "me".to_string()
    } else {
        account
    };

    let secret = generate_secret();
    let uri = build_otpauth_uri(&secret, &account);
    let (plain_codes, recovery_hashes) = generate_recovery_codes(8);

    println!("\nhave your friend scan this in their authenticator app (google auth, aegis, 2fas, etc):\n");
    let qr_ok = Command::new("qrencode")
        .args(["-t", "ANSIUTF8", &uri])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !qr_ok {
        println!("(qrencode not installed, paste this uri or secret manually)");
    }
    println!("uri:    {}", uri);
    println!("secret: {}", secret);

    println!("\nemergency backup codes (one-time use, send these to them and don't save them):");
    for code in &plain_codes {
        println!("  {}", code);
    }

    println!();
    loop {
        let test = prompt("enter the live 6-digit code from their app to seal setup: ");
        if let Some(step) = verify_totp(&secret, &test, now_secs(), None, 1) {
            let secrets = Secrets {
                secret_base32: secret,
                last_step: Some(step),
                recovery_hashes,
                failed_attempts: 0,
                locked_out_until: 0,
            };
            save_secrets(&secrets)?;
            println!("\nsealed. secrets saved to {} (0600 root:root).", SECRETS_FILE);
            println!("don't forget to clear your terminal history / scrollback.");
            break;
        }
        println!("nope, that code didn't match. check phone clock and try again.");
    }
    Ok(())
}

fn cmd_status() -> Result<(), String> {
    let resp = send_rpc(&json!({ "action": "get_status" }))?;
    if resp.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        return Err(resp
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("error")
            .to_string());
    }
    let st = &resp["state"];
    let locked = st["locked"].as_bool().unwrap_or(true);
    let mode = st["mode"].as_str().unwrap_or("blocklist");
    let blocks = st["blocklist"].as_array().map(|a| a.len()).unwrap_or(0);
    let allows = st["allowlist"].as_array().map(|a| a.len()).unwrap_or(0);

    println!("study, bitch");
    println!("  state:     {}", if locked { "locked" } else { "unlocked" });
    println!("  mode:      {}", mode);
    println!("  blocklist: {} entries", blocks);
    println!("  allowlist: {} entries", allows);
    if !locked {
        if let Some(until) = st["unlocked_until"].as_u64() {
            let left = until.saturating_sub(now_secs());
            println!("  relocks:   {}m {}s", left / 60, left % 60);
        }
    }
    Ok(())
}

fn cmd_lock(minutes: u64) -> Result<(), String> {
    let payload = if minutes > 0 {
        json!({ "action": "lock", "minutes": minutes })
    } else {
        json!({ "action": "lock" })
    };
    let resp = send_rpc(&payload)?;
    if resp.get("ok").and_then(|v| v.as_bool()) == Some(true) {
        if minutes > 0 {
            println!("locked for {}m. go study.", minutes);
        } else {
            println!("locked. go study.");
        }
        Ok(())
    } else {
        Err(resp
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("failed to lock")
            .to_string())
    }
}

fn cmd_unlock(minutes: u64) -> Result<(), String> {
    let code = prompt("friend's totp or recovery code: ");
    let resp = send_rpc(&json!({
        "action": "unlock",
        "code": code,
        "minutes": minutes,
        "stay_off": minutes == 0
    }))?;
    if resp.get("ok").and_then(|v| v.as_bool()) == Some(true) {
        if minutes > 0 {
            println!("unlocked for {}m.", minutes);
        } else {
            println!("unlocked (staying off).");
        }
        Ok(())
    } else {
        Err(resp
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("wrong code")
            .to_string())
    }
}

fn cmd_verify_uninstall() -> Result<(), String> {
    let code = prompt("friend's totp or recovery code to uninstall: ");
    // verify directly against secrets file when run as root
    let mut secrets = load_secrets()?;
    let res = totp::verify_code_with_backoff(&mut secrets, &code, now_secs());
    let _ = save_secrets(&secrets);
    match res {
        Ok(method) => {
            println!("verified via {}.", method);
            policy::remove_policies();
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn print_help() {
    println!(
        "study, bitch — cli\n\
         \n\
         usage:\n\
           study-bitch status\n\
           study-bitch lock\n\
           study-bitch unlock [--minutes N]\n\
           sudo study-bitch setup\n\
           sudo study-bitch verify-uninstall\n\
           sudo study-bitch daemon\n\
           study-bitch native-host"
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("status");

    let res = if cmd.starts_with("chrome-extension://") {
        // browsers invoke native messaging host binary with origin as argv[1]
        run_native_host()
    } else {
        match cmd {
            "daemon" => run_daemon(),
            "native-host" => run_native_host(),
            "setup" => cmd_setup(),
            "status" => cmd_status(),
            "lock" => {
                let mut mins = 0u64;
                if let Some(pos) = args.iter().position(|a| a == "--minutes" || a == "-m") {
                    if let Some(v) = args.get(pos + 1).and_then(|s| s.parse::<u64>().ok()) {
                        mins = v.min(24 * 60 * 7);
                    }
                }
                cmd_lock(mins)
            }
            "unlock" => {
                let mut mins = 0u64;
                if let Some(pos) = args.iter().position(|a| a == "--minutes" || a == "-m") {
                    if let Some(v) = args.get(pos + 1).and_then(|s| s.parse::<u64>().ok()) {
                        mins = v.min(24 * 60);
                    }
                }
                cmd_unlock(mins)
            }
            "verify-uninstall" => cmd_verify_uninstall(),
            "-h" | "--help" | "help" => {
                print_help();
                Ok(())
            }
            _ => {
                print_help();
                Err(format!("unknown command: {}", cmd))
            }
        }
    };

    if let Err(err) = res {
        eprintln!("error: {}", err);
        std::process::exit(1);
    }
}

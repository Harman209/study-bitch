use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256};

type HmacSha1 = Hmac<Sha1>;
type HmacSha256 = Hmac<Sha256>;

const BASE32_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const RECOVERY_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789"; // unambiguous chars
const PBKDF2_ITERS: u32 = 100_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryHash {
    pub salt_hex: String,
    pub hash_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Secrets {
    pub secret_base32: String,
    #[serde(default)]
    pub last_step: Option<u64>,
    #[serde(default)]
    pub recovery_hashes: Vec<RecoveryHash>,
    #[serde(default)]
    pub failed_attempts: u32,
    #[serde(default)]
    pub locked_out_until: u64,
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn base32_encode(input: &[u8]) -> String {
    let mut out = String::new();
    let mut buffer: u32 = 0;
    let mut bits_left = 0;
    for &byte in input {
        buffer = (buffer << 8) | byte as u32;
        bits_left += 8;
        while bits_left >= 5 {
            bits_left -= 5;
            let idx = ((buffer >> bits_left) & 0x1f) as usize;
            out.push(BASE32_ALPHABET[idx] as char);
        }
    }
    if bits_left > 0 {
        let idx = ((buffer << (5 - bits_left)) & 0x1f) as usize;
        out.push(BASE32_ALPHABET[idx] as char);
    }
    out
}

pub fn base32_decode(input: &str) -> Result<Vec<u8>, String> {
    let mut buffer: u32 = 0;
    let mut bits_left = 0;
    let mut out = Vec::new();
    for ch in input.bytes() {
        if ch == b'=' || ch == b' ' || ch == b'\n' || ch == b'\r' || ch == b'\t' {
            continue;
        }
        let upper = ch.to_ascii_uppercase();
        let val = BASE32_ALPHABET
            .iter()
            .position(|&b| b == upper)
            .ok_or_else(|| "invalid base32 character".to_string())? as u32;
        buffer = (buffer << 5) | val;
        bits_left += 5;
        if bits_left >= 8 {
            bits_left -= 8;
            out.push(((buffer >> bits_left) & 0xff) as u8);
        }
    }
    Ok(out)
}

pub fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

pub fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    if s.len() % 2 != 0 {
        return Err("odd hex length".to_string());
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let chunk = std::str::from_utf8(&bytes[i..i + 2]).map_err(|_| "bad utf8".to_string())?;
        let val = u8::from_str_radix(chunk, 16).map_err(|_| "bad hex".to_string())?;
        out.push(val);
        i += 2;
    }
    Ok(out)
}

pub fn generate_secret() -> String {
    let mut raw = [0u8; 20]; // 160-bit secret (RFC 4226 recommended)
    getrandom::getrandom(&mut raw).expect("csprng failed");
    base32_encode(&raw)
}

pub fn build_otpauth_uri(secret_b32: &str, account: &str) -> String {
    let issuer = "study%2C%20bitch";
    let acct = account.replace(' ', "%20");
    format!(
        "otpauth://totp/{}:{}?secret={}&issuer={}&algorithm=SHA1&digits=6&period=30",
        issuer, acct, secret_b32, issuer
    )
}

pub fn totp_code_at_step(secret_b32: &str, step: u64, digits: u32) -> Result<String, String> {
    let key = base32_decode(secret_b32)?;
    let mut mac = HmacSha1::new_from_slice(&key).map_err(|_| "invalid key length".to_string())?;
    mac.update(&step.to_be_bytes());
    let digest = mac.finalize().into_bytes();

    let offset = (digest[19] & 0x0f) as usize;
    let bin = ((digest[offset] as u32 & 0x7f) << 24)
        | ((digest[offset + 1] as u32) << 16)
        | ((digest[offset + 2] as u32) << 8)
        | (digest[offset + 3] as u32);
    let modulus = 10u32.pow(digits);
    let code = bin % modulus;
    Ok(format!("{:0width$}", code, width = digits as usize))
}

#[cfg(test)]
pub fn totp_code(secret_b32: &str, unix_secs: u64) -> Result<String, String> {
    totp_code_at_step(secret_b32, unix_secs / 30, 6)
}

/// checks RFC 6238 code with +-window drift and replay protection.
pub fn verify_totp(
    secret_b32: &str,
    candidate: &str,
    unix_secs: u64,
    last_step: Option<u64>,
    window: i64,
) -> Option<u64> {
    let clean = candidate.trim().replace(' ', "");
    if clean.len() != 6 || !clean.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    let current_step = unix_secs / 30;
    for delta in -window..=window {
        let step_i64 = current_step as i64 + delta;
        if step_i64 < 0 {
            continue;
        }
        let step = step_i64 as u64;
        if let Some(prev) = last_step {
            if step <= prev {
                continue;
            }
        }
        if let Ok(expected) = totp_code_at_step(secret_b32, step, 6) {
            if constant_time_eq(clean.as_bytes(), expected.as_bytes()) {
                return Some(step);
            }
        }
    }
    None
}

/// PBKDF2-HMAC-SHA256 for single-use recovery codes (pure minimal deps).
fn pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let mut u = [0u8; 32];
    let mut block_input = Vec::with_capacity(salt.len() + 4);
    block_input.extend_from_slice(salt);
    block_input.extend_from_slice(&1u32.to_be_bytes());

    let mut mac = HmacSha256::new_from_slice(password).expect("hmac accepts any key len");
    mac.update(&block_input);
    let mut prev: [u8; 32] = mac.finalize().into_bytes().into();
    u.copy_from_slice(&prev);

    for _ in 1..iterations {
        let mut mac = HmacSha256::new_from_slice(password).expect("hmac accepts any key len");
        mac.update(&prev);
        let cur: [u8; 32] = mac.finalize().into_bytes().into();
        for (a, b) in u.iter_mut().zip(cur.iter()) {
            *a ^= b;
        }
        prev = cur;
    }
    u
}

fn normalize_recovery(code: &str) -> String {
    code.trim()
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

pub fn generate_recovery_codes(count: usize) -> (Vec<String>, Vec<RecoveryHash>) {
    let mut plain = Vec::with_capacity(count);
    let mut hashed = Vec::with_capacity(count);
    for _ in 0..count {
        let mut raw = [0u8; 12];
        getrandom::getrandom(&mut raw).expect("csprng failed");
        let chars: String = raw
            .iter()
            .map(|b| RECOVERY_ALPHABET[(*b as usize) % RECOVERY_ALPHABET.len()] as char)
            .collect();
        let display = format!("{}-{}-{}", &chars[0..4], &chars[4..8], &chars[8..12]);

        let mut salt = [0u8; 16];
        getrandom::getrandom(&mut salt).expect("csprng failed");
        let derived = pbkdf2_sha256(chars.as_bytes(), &salt, PBKDF2_ITERS);
        plain.push(display);
        hashed.push(RecoveryHash {
            salt_hex: hex_encode(&salt),
            hash_hex: hex_encode(&derived),
        });
    }
    (plain, hashed)
}

pub fn consume_recovery_code(secrets: &mut Secrets, candidate: &str) -> bool {
    let norm = normalize_recovery(candidate);
    if norm.len() != 12 {
        return false;
    }
    let mut matched_idx = None;
    for (idx, entry) in secrets.recovery_hashes.iter().enumerate() {
        let salt = match hex_decode(&entry.salt_hex) {
            Ok(s) => s,
            Err(_) => continue,
        };
        let expected = match hex_decode(&entry.hash_hex) {
            Ok(h) => h,
            Err(_) => continue,
        };
        let derived = pbkdf2_sha256(norm.as_bytes(), &salt, PBKDF2_ITERS);
        if constant_time_eq(&derived, &expected) {
            matched_idx = Some(idx);
            break;
        }
    }
    if let Some(idx) = matched_idx {
        secrets.recovery_hashes.remove(idx);
        true
    } else {
        false
    }
}

/// validates either a totp code or a single-use recovery code, with rate-limit backoff.
pub fn verify_code_with_backoff(secrets: &mut Secrets, candidate: &str, now: u64) -> Result<&'static str, String> {
    if now < secrets.locked_out_until {
        let wait = secrets.locked_out_until - now;
        return Err(format!("too many wrong codes. wait {}s.", wait));
    }

    if let Some(step) = verify_totp(&secrets.secret_base32, candidate, now, secrets.last_step, 1) {
        secrets.last_step = Some(step);
        secrets.failed_attempts = 0;
        secrets.locked_out_until = 0;
        return Ok("totp");
    }

    if consume_recovery_code(secrets, candidate) {
        secrets.failed_attempts = 0;
        secrets.locked_out_until = 0;
        return Ok("recovery");
    }

    secrets.failed_attempts += 1;
    if secrets.failed_attempts >= 5 {
        let shift = (secrets.failed_attempts - 5).min(4);
        let penalty = (60u64 << shift).min(900);
        secrets.locked_out_until = now + penalty;
    }
    Err("wrong code.".to_string())
}

// suppress unused warning in case sha2 Digest import stays handy
#[allow(dead_code)]
fn _sha256_unused_guard(b: &[u8]) -> [u8; 32] {
    Sha256::digest(b).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6238_sha1_vectors() {
        // RFC 6238 Appendix B secret: "12345678901234567890"
        let secret = base32_encode(b"12345678901234567890");
        assert_eq!(totp_code_at_step(&secret, 59 / 30, 8).unwrap(), "94287082");
        assert_eq!(totp_code_at_step(&secret, 1111111109 / 30, 8).unwrap(), "07081804");
        assert_eq!(totp_code_at_step(&secret, 1234567890 / 30, 8).unwrap(), "89005924");
    }

    #[test]
    fn replay_protection_blocks_reuse() {
        let secret = generate_secret();
        let now = 1_700_000_000u64;
        let code = totp_code(&secret, now).unwrap();
        let step = verify_totp(&secret, &code, now, None, 1).expect("first use should pass");
        assert!(verify_totp(&secret, &code, now, Some(step), 1).is_none());
    }

    #[test]
    fn recovery_code_is_single_use() {
        let (plain, hashes) = generate_recovery_codes(2);
        let mut secrets = Secrets {
            secret_base32: generate_secret(),
            last_step: None,
            recovery_hashes: hashes,
            failed_attempts: 0,
            locked_out_until: 0,
        };
        assert!(consume_recovery_code(&mut secrets, &plain[0]));
        assert_eq!(secrets.recovery_hashes.len(), 1);
        assert!(!consume_recovery_code(&mut secrets, &plain[0]));
    }

    #[test]
    fn backoff_triggers_after_five_failures() {
        let mut secrets = Secrets {
            secret_base32: generate_secret(),
            last_step: None,
            recovery_hashes: Vec::new(),
            failed_attempts: 0,
            locked_out_until: 0,
        };
        for _ in 0..5 {
            assert!(verify_code_with_backoff(&mut secrets, "000000", 1_700_000_000).is_err());
        }
        assert!(secrets.locked_out_until > 1_700_000_000);
        let err = verify_code_with_backoff(&mut secrets, "000000", 1_700_000_005).unwrap_err();
        assert!(err.contains("wait"));
    }
}

use crate::daemon::send_rpc;
use serde_json::{json, Value};
use std::io::{self, Read, Write};

fn write_native_msg(stdout: &mut impl Write, val: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(val)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let len = (body.len() as u32).to_le_bytes();
    stdout.write_all(&len)?;
    stdout.write_all(&body)?;
    stdout.flush()
}

/// chrome native messaging bridge: 4-byte LE length-prefixed json <-> unix socket daemon.
pub fn run_native_host() -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = stdin.lock();
    let mut writer = stdout.lock();

    loop {
        let mut len_buf = [0u8; 4];
        match reader.read_exact(&mut len_buf) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e.to_string()),
        }
        let len = u32::from_le_bytes(len_buf) as usize;
        if len == 0 || len > 1024 * 1024 {
            break;
        }
        let mut payload = vec![0u8; len];
        reader
            .read_exact(&mut payload)
            .map_err(|e| e.to_string())?;

        let req: Value = match serde_json::from_slice(&payload) {
            Ok(v) => v,
            Err(_) => {
                let _ = write_native_msg(&mut writer, &json!({ "ok": false, "error": "bad json" }));
                continue;
            }
        };

        let resp = match send_rpc(&req) {
            Ok(r) => r,
            Err(e) => json!({ "ok": false, "error": e }),
        };
        if write_native_msg(&mut writer, &resp).is_err() {
            break;
        }
    }
    Ok(())
}

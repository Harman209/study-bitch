# architecture & dev guide

short, practical overview if you want to read, fork, or contribute to `study, bitch`.

## how the pieces talk

```text
chromium / brave (mv3 extension)
  └── native messaging stdio ("com.study_bitch.host")
        └── /usr/local/bin/study-bitch (detects chrome-extension:// argv[1])
              └── /run/study-bitch/daemon.sock (unix socket, newline json rpc)
                    └── study-bitchd (rust, root, systemd)
                          ├── /etc/study-bitch/secrets.json (0600 root:root)
                          ├── /var/lib/study-bitch/state.json
                          ├── /etc/{chromium,brave}/policies/managed/study-bitch.json
                          └── http://127.0.0.1:38421/{updates.xml,study-bitch.crx}
```

one single rust binary (`daemon/src/main.rs`) handles everything:
- `study-bitch daemon`: unix socket rpc server, 5s timer thread (auto-relock, timed sessions, schedule), and localhost `.crx` update server.
- `study-bitch native-host` (or auto-triggered when chromium/brave passes `chrome-extension://<id>/` as `argv[1]`): 4-byte little-endian length-prefixed stdio bridge.
- `study-bitch setup` / `status` / `lock` / `unlock` / `verify-uninstall`: cli commands.

## repo layout

```text
study-bitch/
├── daemon/
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs          # cli + native host origin auto-dispatch
│       ├── config.rs        # paths, AppState, ScheduleConfig, defaults, atomic writes
│       ├── totp.rs          # rfc 6238 totp, replay guard, backoff, pbkdf2 recovery codes
│       ├── policy.rs        # writes/removes study-bitch.json without touching other policies
│       ├── daemon.rs        # rpc handlers, one-time qr setup, timer thread, http crx server
│       └── native_host.rs   # chrome native messaging stdio framing
├── extension/               # vanilla mv3 (no bundler, no framework)
│   ├── manifest.json
│   ├── background.js        # native host sync, declarativeNetRequest, tab sweeper
│   ├── lib/matcher.js       # shared url, path, and keyword matcher
│   ├── rules/
│   │   ├── default-blocklist.json
│   │   └── presets.json     # curated onboarding & settings packs
│   ├── content/
│   │   ├── unhook.css       # pure css :has() youtube declutter
│   │   └── unhook.js        # flag sync, /shorts/ redirect, autoplay killer
│   └── pages/
│       ├── onboarding.*     # 5-step setup wizard with inline svg qr + recovery mailto/copy
│       ├── popup.*          # status, schedule toggle, timed lock, 2fa unlock
│       ├── options.*        # preset chips, schedule editor, lists, unhook toggles
│       └── blocked.*        # monochrome blocked screen
├── scripts/
│   └── pack_extension.py    # packs crx with browser (--no-sandbox under root), writes updates.xml
├── systemd/
│   └── study-bitchd.service
├── tests/
│   └── test_matcher.js      # node --test suite for extension/lib/matcher.js
├── install.sh               # works both locally and via curl | sudo bash
└── uninstall.sh             # totp/recovery-code gated cleanup
```

## key invariants (don't break these)

- **secrets stay root-only:** `/etc/study-bitch/secrets.json` is `0600 root:root`. the daemon never returns the secret over the unix socket after sealing.
- **one-time qr setup:** `setup_begin` and `setup_confirm` hold the pending secret only in ram and permanently refuse requests once `secrets.json` exists.
- **tighten-only while locked:** while `state.locked == true`, `update_rules` can add blocks/keywords, remove allowlist entries, or flip `blocklist -> allowlist`, never loosen them.
- **schedule lock:** `set_schedule` and schedule updates inside `update_rules` are rejected while `locked == true`.
- **never touch unrelated policies:** `policy.rs` only creates, updates, or deletes `study-bitch.json`.
- **query strings on crx updates:** chromium/brave append `?x=...` to `/updates.xml`, so the http handler strips everything after `?` before matching paths.

## running tests & building

```bash
# js matcher tests
node --test tests/test_matcher.js

# rust unit tests (rfc 6238 vectors, replay guard, backoff, recovery codes, policy, schedule)
cd daemon && cargo test

# stripped release binary (~630 kb)
cd daemon && cargo build --release

# syntax check extension scripts
node --check extension/background.js
node --check extension/pages/onboarding.js
node --check extension/pages/options.js
node --check extension/pages/popup.js

# smoke-test packaging without a browser binary
python3 scripts/pack_extension.py --ext-dir extension --out dist --check
```

## local dev install loop

after editing the rust daemon:

```bash
cd daemon && cargo build --release && cd ..
sudo systemctl stop study-bitchd
sudo cp daemon/target/release/study-bitch /usr/local/bin/study-bitch
sudo systemctl start study-bitchd
```

after editing the extension:

1. bump `version` in `extension/manifest.json`.
2. repack into `/opt/study-bitch/dist`:
   ```bash
   sudo python3 scripts/pack_extension.py --ext-dir extension --out /opt/study-bitch/dist --port 38421
   ```
3. hit **update** in `brave://extensions` (or `chrome://extensions`).

## porting notes (macos / windows)

the extension is already cross-platform for any chromium browser. only three pieces in `daemon/` are linux-specific:

- **managed browser policies (`policy.rs`):** macos uses `.plist` / `.mobileconfig` in `/Library/Managed Preferences/`; windows uses registry keys under `HKLM\SOFTWARE\Policies\...`.
- **service manager (`install.sh` / `systemd/`):** macos uses `launchd`; windows uses a windows service.
- **ipc & local clock (`daemon.rs`):** macos works as-is with unix sockets and `date +%u:%H:%M`. windows needs a named pipe (or localhost tcp + token) and native local time.

## contributing

keep it small, dependency-light, and readable. no heavy frontend bundlers or async rust runtimes unless there's a really good reason.

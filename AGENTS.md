# agents.md

short rules for ai agents and contributors working on `study, bitch`. for architecture details, see `docs/architecture.md`.

## hard invariants

- **secrets stay root-only:** `/etc/study-bitch/secrets.json` is `0600 root:root`. never return the totp secret or recovery hashes over the unix socket after setup is sealed.
- **one-time qr setup:** `setup_begin` and `setup_confirm` in `daemon/src/daemon.rs` hold pending secrets only in memory and must always fail once `secrets.json` exists.
- **tighten-only while locked:** while `state.locked == true`, `update_rules` may add blocks/keywords, remove allowlist entries, turn on unhook flags, or switch `blocklist -> allowlist`. never loosen rules without valid totp or a single-use recovery code.
- **schedule lock:** `set_schedule` and schedule edits inside `update_rules` must be rejected while `state.locked == true`. keep `schedule.enabled` defaulting to `false`.
- **policy isolation:** `daemon/src/policy.rs` may only create, update, or remove `study-bitch.json`. never modify or delete other managed policy files (e.g. `color.json`, `omarchy.json`).

## browser & packaging gotchas

- **native messaging argv:** chromium and brave launch the native host binary with `chrome-extension://<id>/` as `argv[1]`. keep the origin auto-dispatch in `daemon/src/main.rs`.
- **update server query strings:** browsers append `?x=...` to `/updates.xml`. always strip the query string before path matching in `daemon/src/daemon.rs`.
- **packing under root:** `scripts/pack_extension.py` must pass `--no-sandbox --disable-gpu` when `euid == 0` and stage the extension in a temp dir.
- **extension updates:** bump `version` in `extension/manifest.json` and repack into `/opt/study-bitch/dist/` so browsers pull the update.

## stack & style

- keep the extension vanilla mv3 (no react, vite, or bundler).
- keep the rust daemon lean (minimal crates, no async runtime, stripped release build).
- copy tone: casual, lowkey, lowercase, pure monochrome ui.
- never use em dashes in copy, docs, or ui text.

## verify before pushing

```bash
node --test tests/test_matcher.js
node --check extension/background.js extension/pages/onboarding.js extension/pages/options.js extension/pages/popup.js
cd daemon && cargo test && cargo build --release
python3 scripts/pack_extension.py --ext-dir extension --out dist --check
```

## local deploy loop

- **daemon changed:** `sudo systemctl stop study-bitchd && sudo cp daemon/target/release/study-bitch /usr/local/bin/study-bitch && sudo systemctl start study-bitchd`
- **extension changed:** bump `extension/manifest.json` version, run `sudo python3 scripts/pack_extension.py --ext-dir extension --out /opt/study-bitch/dist --port 38421`, then click **update** in `brave://extensions`.

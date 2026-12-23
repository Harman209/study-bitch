# study, bitch

a linux-first distraction blocker for chromium and brave that actually stays on.

it blocks distracting sites, sweeps open tabs, turns on built-in youtube unhook automatically, disables incognito via managed browser policies, and locks everything behind a **root-owned rust daemon** that only accepts a **6-digit totp code from your friend's authenticator app** (or a single-use recovery code she holds).

---

## what it does

- **blocklist & strict allowlist modes:** blocks common distractions by default (`instagram.com`, `x.com`, `reddit.com`, `tiktok.com`, `youtube.com/shorts`, etc.), or flips to strict allowlist mode where only study domains open.
- **built-in youtube unhook:** pure css `:has()` hiding + tiny spa observer turns on automatically when locked. kills home feed, recommended sidebar, shorts (plus `/shorts/*` redirect), comments, end screens, autoplay, live chat, bell badge, and trending.
- **real tab enforcement:** sweeps existing distracting tabs on lock and blocks new ones via `declarativeNetRequest` + `tabs.onUpdated`.
- **managed browser policies:** writes `/etc/{chromium,brave}/policies/managed/study-bitch.json` to force-install the extension, disable incognito/guest mode, and enforce `URLBlocklist` / `URLAllowlist`. existing policy files are never touched.
- **tiny rust daemon (`study-bitch`):** single stripped binary (~1–3 mb ram idle) handling the unix socket daemon, localhost crx update server, chrome native messaging bridge, totp + replay protection, rate-limit backoff, and cli.
- **lowkey monochrome ui:** pure black/white, lowercase, zero fluff.

## architecture

```
chromium / brave (mv3 extension)
  └── native messaging stdio ("study-bitch native-host")
        └── /run/study-bitch/daemon.sock
              └── study-bitchd (rust, root)
                    ├── /etc/study-bitch/secrets.json (0600 root:root)
                    ├── /etc/{chromium,brave}/policies/managed/study-bitch.json
                    └── http://127.0.0.1:38421/{updates.xml,study-bitch.crx}
```

## honest threat model

if you have `sudo` on your laptop, nothing local is 100% unbreakable against root-you. this kills every casual/impulsive bypass (toggling off the extension, removing it, incognito, clearing blocklists, opening blocked tabs) and forces real friction and accountability.

## requirements

- linux with `systemd`
- `chromium` or `brave`
- `rust` / `cargo` (only to build from source)
- `python3` & `openssl` (only during packaging/install)
- optional: `qrencode` for terminal qr output during setup

## quick start

one-line install (clones, builds the rust daemon, packs the extension, starts systemd, and opens browser onboarding with the qr code right inside):

```bash
curl -fsSL https://raw.githubusercontent.com/Harman209/study-bitch/main/install.sh | sudo bash
```

or from a local clone:

```bash
git clone https://github.com/Harman209/study-bitch.git
cd study-bitch
cd daemon && cargo build --release && cd ..
sudo ./install.sh
```

inside the browser onboarding wizard:
1. pick your mode (`blocklist` or `strict allowlist`).
2. select preset block packs & keywords (expand any pack to toggle single items).
3. pick allowlist packs & youtube unhook toggles.
4. have your friend scan the monochrome qr code right on screen, send her the 8 one-time recovery codes, and enter one live 6-digit code to seal `/etc/study-bitch/secrets.json` (`0600 root:root`).
5. save & restart chromium/brave if needed.

(cli fallback if you prefer terminal setup: `sudo study-bitch setup`.)

## cli

```bash
study-bitch status
study-bitch lock
study-bitch unlock --minutes 30
```

## uninstall

requires a valid totp or single-use recovery code from your friend:

```bash
sudo ./uninstall.sh
```

## tests

```bash
cd daemon && cargo test
node --test tests/test_matcher.js
python3 scripts/pack_extension.py --out dist --check
```

## credits

youtube unhook css selector patterns adapted from mit-licensed community projects (`youtube-hidden-shorts`, `remove-youtube-shorts`) and `remove-youtube-suggestions`.

## license

mit

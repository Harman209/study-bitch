# study, bitch

a lightweight linux distraction blocker for chromium and brave that actually stays on.

i built this with ai to help myself stop getting sucked into youtube rabbit holes, pirate movie tabs, and endless scrolling when i'm supposed to be studying. open-sourcing it in case someone else needs the same kind of lock.

it blocks distracting sites, catches bad urls and tab titles by keyword (cold turkey style), strips youtube automatically, disables incognito with managed browser policies, and locks everything behind a tiny root-owned rust daemon. the only way to unlock it early is a 6-digit code from a friend's authenticator app (or a one-time recovery code they hold).

---

## what's inside

- **blocklist & strict allowlist modes:** block preset packs (`social media`, `forums & rabbit holes`, `streaming & movies`, `youtube distractions`, `gaming`, `shopping`, `news`, `adult / nsfw`), or flip to strict allowlist mode where only study sites open.
- **keyword blocking:** blocks any url or tab title containing your keywords (catches rotating streaming mirrors and distracting youtube videos even if you don't know the domain).
- **built-in youtube unhook:** pure css `:has()` rules + a tiny spa script turn on whenever locked. hides the home feed, recommended sidebar, shorts (plus `/shorts/*` redirect), comments, end screens, autoplay, live chat, bell badge, and trending.
- **web onboarding with live qr:** installs, opens a 5-step monochrome wizard in your browser, lets you pick preset packs, and renders a live svg qr code right on step 4 for your friend to scan.
- **schedule + timed sessions:** daily/weekly study hours (off by default, supports overnight windows) plus manual `1h / 2h / 4h / until 2fa` session locks. you can only edit the schedule when the blocker is off.
- **tiny footprint:** ~670 kb total on disk (630 kb stripped rust binary + 24 kb `.crx` extension) and ~3 mb ram idle.
- **honest about ai:** this project was built with ai assistance to solve a real personal problem. feel free to read every line, fork it, break it, or improve it.

## quick start

one-line install on linux (clones the repo, builds the rust daemon, packs the extension, enables systemd, and opens onboarding in brave/chromium):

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

after install:
1. go to `brave://policy` (or `chrome://policy`) and click **reload policies**.
2. the onboarding wizard opens automatically (or open `chrome-extension://<ext_id>/pages/onboarding.html`).
3. pick your mode, block packs, allowlist packs, and youtube unhook toggles.
4. on step 4, have your friend scan the qr code in any authenticator app (aegis, 2fas, google auth, etc.). send them the 8 one-time recovery codes (there's an email + copy button right there) and delete them from your sent folder.
5. enter one live 6-digit code from their phone to seal the setup.

## honest threat model

if you have `sudo` on your laptop, nothing local is 100% unbreakable against root-you. this kills every casual/impulsive bypass (disabling the extension, removing it, incognito, clearing blocklists, opening blocked tabs) and puts real friction + accountability in the way.

## cli

```bash
study-bitch status
study-bitch lock
study-bitch unlock --minutes 30
```

fallback terminal setup (if you'd rather skip the browser qr step):

```bash
sudo study-bitch setup
```

## uninstall

requires a valid totp code or a single-use recovery code from your friend:

```bash
sudo ./uninstall.sh
```

## requirements

- linux with `systemd`
- `brave` or `chromium`
- `rust` / `cargo` (to build from source)
- `python3` & `openssl` (for packing the `.crx` during install)

## dev docs

see [docs/architecture.md](docs/architecture.md) for how the rust daemon, native messaging bridge, managed policies, and mv3 extension fit together, how to run tests, and what's needed for macos/windows ports.

## android

native kotlin port lives in [android/](android/README.md) (app blocker, browser url/keyword blocker, device admin uninstall guard, totp + recovery codes, schedule + timed sessions). apks build automatically via github actions.

## credits

youtube unhook css selector patterns were adapted from mit-licensed community projects (`youtube-hidden-shorts`, `remove-youtube-shorts`) and `remove-youtube-suggestions`.

## license

mit

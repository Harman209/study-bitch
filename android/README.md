# study, bitch (android)

native kotlin port of `study, bitch` for android. same pure monochrome lowercase vibe, zero heavy frameworks.

## what it does

- **app blocker (`AccessibilityService`):** closes distracting apps (instagram, x, reddit, tiktok, discord, netflix, hotstar, twitch, etc. + custom packages) while locked.
- **browser url & keyword blocker:** reads the address bar and visible text on chrome, brave, firefox, edge, samsung internet, opera, and kiwi. catches bad domains, strict allowlist misses, and cold-turkey style keywords.
- **uninstall guard (`DeviceAdminReceiver` + settings guard):** warns on disable and blocks opening accessibility/device-admin/uninstall settings pages for `study, bitch` while locked.
- **totp + recovery code lock:** same rfc 6238 flow as linux. another person scans the qr in aegis/2fas/google auth, you send them the 8 one-time recovery codes (share/email or copy), and verify one live 6-digit code to seal.
- **schedule + timed sessions:** `schedule.enabled` defaults to `false`. only editable when unlocked. also supports `1h / 2h / 4h / until 2fa` session locks.

## get the apk

1. open the repo's **actions** tab on github.
2. click the latest green **build android apk** run.
3. download `study-bitch-android-debug` and install the `.apk` on your phone.

## honest threat model

safe mode boot or `adb` can still remove any non-enterprise android app. this stops every casual/impulsive bypass and adds real friction + accountability.

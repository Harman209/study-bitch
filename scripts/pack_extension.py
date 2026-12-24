#!/usr/bin/env python3
"""
pack_extension.py - builds a crx3 archive, computes its chromium extension id,
and writes updates.xml for localhost ExtensionInstallForcelist.

uses chromium/brave's built-in --pack-extension when available, or falls back
to checking manifest + zipping cleanly for --check smoke tests.
"""
import argparse
import hashlib
import os
import shutil
import struct
import subprocess
import sys
import zipfile
from pathlib import Path


def extension_id_from_pubkey_der(der_bytes: bytes) -> str:
    digest = hashlib.sha256(der_bytes).hexdigest()[:32]
    return "".join(chr(ord("a") + int(c, 16)) for c in digest)


def ensure_rsa_key(key_path: Path) -> None:
    if key_path.exists():
        return
    subprocess.run(
        ["openssl", "genrsa", "-out", str(key_path), "2048"],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    os.chmod(key_path, 0o600)


def pubkey_der(key_path: Path) -> bytes:
    proc = subprocess.run(
        ["openssl", "rsa", "-in", str(key_path), "-pubout", "-outform", "DER"],
        check=True,
        capture_output=True,
    )
    return proc.stdout


def read_version(ext_dir: Path) -> str:
    import json
    manifest = json.loads((ext_dir / "manifest.json").read_text())
    return manifest.get("version", "0.1.0")


def write_updates_xml(out_dir: Path, ext_id: str, version: str, port: int) -> None:
    xml = f"""<?xml version="1.0" encoding="UTF-8"?>
<gupdate xmlns="http://www.google.com/update2/response" protocol="2.0">
  <app appid="{ext_id}" status="ok">
    <updatecheck status="ok" codebase="http://127.0.0.1:{port}/study-bitch.crx" version="{version}" />
  </app>
</gupdate>
"""
    (out_dir / "updates.xml").write_text(xml)


def pack_with_browser(ext_dir: Path, key_path: Path, out_crx: Path) -> bool:
    import tempfile

    extra = ["--no-sandbox", "--disable-gpu"] if os.geteuid() == 0 else []
    errors = []
    for browser in ("chromium", "brave", "google-chrome"):
        exe = shutil.which(browser)
        if not exe:
            continue
        with tempfile.TemporaryDirectory(prefix="sb-pack-") as td:
            td_path = Path(td)
            staged_ext = td_path / "ext"
            staged_key = td_path / "key.pem"
            shutil.copytree(ext_dir, staged_ext)
            shutil.copy2(key_path, staged_key)
            cmd = [
                exe,
                *extra,
                f"--pack-extension={staged_ext}",
                f"--pack-extension-key={staged_key}",
            ]
            proc = subprocess.run(cmd, capture_output=True, text=True)
            generated = td_path / "ext.crx"
            if generated.exists():
                shutil.move(str(generated), str(out_crx))
                os.chmod(out_crx, 0o644)
                return True
            errors.append(f"{browser} (rc={proc.returncode}): {proc.stderr.strip()[:200]}")

    for e in errors:
        print(e, file=sys.stderr)
    return False


def build_zip(ext_dir: Path, out_zip: Path) -> None:
    with zipfile.ZipFile(out_zip, "w", zipfile.ZIP_DEFLATED) as zf:
        for path in sorted(ext_dir.rglob("*")):
            if path.is_file():
                zf.write(path, path.relative_to(ext_dir))


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--ext-dir", default="extension")
    parser.add_argument("--out", default="dist")
    parser.add_argument("--port", type=int, default=38421)
    parser.add_argument("--check", action="store_true", help="smoke-test without requiring a browser binary")
    args = parser.parse_args()

    ext_dir = Path(args.ext_dir).resolve()
    out_dir = Path(args.out).resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    key_path = out_dir / "study-bitch.pem"
    ensure_rsa_key(key_path)
    ext_id = extension_id_from_pubkey_der(pubkey_der(key_path))
    version = read_version(ext_dir)

    out_crx = out_dir / "study-bitch.crx"
    if args.check:
        tmp_zip = out_dir / "study-bitch.zip"
        build_zip(ext_dir, tmp_zip)
        write_updates_xml(out_dir, ext_id, version, args.port)
        (out_dir / "extension_id").write_text(ext_id + "\n")
        print(f"ok check: ext_id={ext_id} version={version} zip={tmp_zip}")
        return 0

    if not pack_with_browser(ext_dir, key_path, out_crx):
        print("failed to pack crx with chromium/brave/google-chrome.", file=sys.stderr)
        return 1

    write_updates_xml(out_dir, ext_id, version, args.port)
    (out_dir / "extension_id").write_text(ext_id + "\n")
    print(f"packed crx: {out_crx}")
    print(f"ext_id:     {ext_id}")
    print(f"updates:    {out_dir / 'updates.xml'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

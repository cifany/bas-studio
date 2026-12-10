#!/usr/bin/env python3
"""Publish the BAS workbench source tree and release assets to GitHub.

Examples:
  python3 tools/upload_github.py --dry-run
  python3 tools/upload_github.py --repo cifany/bas-studio --tag v0.3.0 \
      --notes RELEASE-NOTES.md --assets dist/*.deb dist/*.zip gui/assets/*.png
"""
from __future__ import annotations

import argparse
import hashlib
import json
import mimetypes
import os
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
API = "https://api.github.com"
TOKEN_HINTS = (
    Path.home() / ".config" / "bas-github-token",
    Path.home() / ".config" / "cutline-github-token",
    Path("/home/cifany/.config/bas-github-token"),
    Path("/home/cifany/.config/cutline-github-token"),
)


def token() -> str:
    value = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
    if value:
        return value.strip()
    for path in TOKEN_HINTS:
        if path.is_file():
            text = path.read_text(encoding="utf-8").strip()
            if text:
                return text
    raise SystemExit("missing GitHub token: export GITHUB_TOKEN=... or write ~/.config/bas-github-token")


def api(method: str, path: str, body: dict | None = None, *, raw: bytes | None = None, content_type: str | None = None):
    url = path if path.startswith("https://") else API + path
    data = None
    headers = {
        "Authorization": f"token {token()}",
        "Accept": "application/vnd.github+json",
        "X-GitHub-Api-Version": "2022-11-28",
        "User-Agent": "bas-workbench-uploader/1.0",
    }
    if body is not None:
        data = json.dumps(body, ensure_ascii=False).encode("utf-8")
        headers["Content-Type"] = "application/json"
    elif raw is not None:
        data = raw
        headers["Content-Type"] = content_type or "application/octet-stream"
    request = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            payload = response.read()
            return response.status, json.loads(payload) if payload else None
    except urllib.error.HTTPError as error:
        payload = error.read()
        try:
            parsed = json.loads(payload) if payload else None
        except json.JSONDecodeError:
            parsed = payload.decode("utf-8", "replace")
        return error.code, parsed


def ensure_repo(repo: str, description: str) -> None:
    status, data = api("GET", f"/repos/{repo}")
    if status == 200:
        print(f"repository exists: {repo}")
        return
    owner, name = repo.split("/", 1)
    status, data = api(
        "POST",
        "/user/repos" if owner == token_owner() else f"/orgs/{owner}/repos",
        {
            "name": name,
            "description": description,
            "homepage": f"https://github.com/{repo}",
            "private": False,
            "has_issues": True,
            "has_wiki": False,
        },
    )
    if status not in (200, 201):
        raise SystemExit(f"cannot create repository {repo}: HTTP {status} {data}")
    print(f"created repository: {repo}")


def token_owner() -> str:
    status, data = api("GET", "/user")
    if status != 200:
        raise SystemExit(f"cannot read token owner: HTTP {status}")
    return data["login"]


def git(*args: str, remote_url: str | None = None) -> None:
    command = ["git", "-C", str(ROOT), *args]
    if remote_url:
        command = ["git", "-C", str(ROOT), "-c", f"url.{remote_url}.insteadOf=https://github.com/", *args]
    subprocess.run(command, check=True)


def push_source(repo: str, branch: str, message: str, dry_run: bool) -> None:
    if dry_run:
        print(f"[dry-run] git init/add/commit/push {repo} ({branch})")
        return
    if not (ROOT / ".git").is_dir():
        subprocess.run(["git", "-C", str(ROOT), "init", "-b", branch], check=True)
    subprocess.run(["git", "-C", str(ROOT), "add", "-A"], check=True)
    staged = subprocess.run(["git", "-C", str(ROOT), "diff", "--cached", "--quiet"])
    if staged.returncode != 0:
        subprocess.run(
            [
                "git", "-C", str(ROOT),
                "-c", "user.name=cifany",
                "-c", "user.email=210111023+cifany@users.noreply.github.com",
                "commit", "-m", message,
            ],
            check=True,
        )
    remote = f"https://x-access-token:{token()}@github.com/{repo}.git"
    subprocess.run(["git", "-C", str(ROOT), "remote", "remove", "origin"], check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    subprocess.run(["git", "-C", str(ROOT), "remote", "add", "origin", remote], check=True)
    subprocess.run(["git", "-C", str(ROOT), "push", "-u", "origin", branch], check=True)
    subprocess.run(["git", "-C", str(ROOT), "remote", "set-url", "origin", f"https://github.com/{repo}.git"], check=True)
    print(f"pushed source to {repo}#{branch}")


def ensure_release(repo: str, tag: str, title: str, notes: str) -> dict:
    status, data = api("GET", f"/repos/{repo}/releases/tags/{urllib.parse.quote(tag)}")
    if status == 200:
        print(f"release exists: {data['html_url']}")
        return data
    status, data = api(
        "POST",
        f"/repos/{repo}/releases",
        {
            "tag_name": tag,
            "target_commitish": "main",
            "name": title,
            "body": notes,
            "draft": False,
            "prerelease": False,
        },
    )
    if status not in (200, 201):
        raise SystemExit(f"cannot create release {tag}: HTTP {status} {data}")
    print(f"created release: {data['html_url']}")
    return data


def upload_assets(repo: str, release: dict, assets: list[Path]) -> None:
    upload_url = release["upload_url"].split("{", 1)[0]
    for path in assets:
        if not path.is_file():
            raise SystemExit(f"missing asset: {path}")
        name = path.name
        status, existing = api("GET", release["assets_url"])
        if status == 200:
            for asset in existing:
                if asset.get("name") == name:
                    api("DELETE", f"/repos/{repo}/releases/assets/{asset['id']}")
        content_type = mimetypes.guess_type(name)[0] or "application/octet-stream"
        with path.open("rb") as handle:
            status, data = api(
                "POST",
                f"{upload_url}?name={urllib.parse.quote(name)}",
                raw=handle.read(),
                content_type=content_type,
            )
        if status not in (200, 201):
            raise SystemExit(f"upload failed for {name}: HTTP {status} {data}")
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        print(f"uploaded {name} ({path.stat().st_size} bytes, sha256 {digest})")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--repo", default="cifany/bas-studio")
    parser.add_argument("--tag", default="v0.3.0")
    parser.add_argument("--title", default="BAS Workbench v0.3.0 · 1040 个预设模块")
    parser.add_argument("--notes", default="RELEASE-NOTES.md")
    parser.add_argument("--assets", nargs="*", default=[])
    parser.add_argument("--branch", default="main")
    parser.add_argument("--commit-message", default="BAS Workbench 0.3.0: 36 preset modules, 1040 named presets")
    parser.add_argument("--skip-git", action="store_true")
    parser.add_argument("--skip-release", action="store_true")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    notes_path = (ROOT / args.notes).resolve()
    notes = notes_path.read_text(encoding="utf-8") if notes_path.is_file() else ""
    assets = [Path(item).resolve() for item in args.assets]

    if args.dry_run:
        print(json.dumps({
            "repo": args.repo,
            "tag": args.tag,
            "title": args.title,
            "notes": str(notes_path),
            "assets": [str(path) for path in assets],
            "skip_git": args.skip_git,
            "skip_release": args.skip_release,
        }, ensure_ascii=False, indent=2))
        return 0

    ensure_repo(args.repo, "BAS 弹幕可视化工作台 · Rust GPUI + 1040 个命名预设")
    if not args.skip_git:
        push_source(args.repo, args.branch, args.commit_message, dry_run=False)
    if not args.skip_release:
        release = ensure_release(args.repo, args.tag, args.title, notes)
        upload_assets(args.repo, release, assets)
    print("done")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

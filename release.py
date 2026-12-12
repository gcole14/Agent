"""Build and publish an Agent update.

    python release.py 0.2.0 --notes "Faster startup"            # build, verify, commit and tag
    python release.py 0.2.0 --notes "Faster startup" --publish  # ...and upload to GitHub Releases

Each release carries Agent-Setup-<version>.exe for new users (built with Inno Setup 6, including the
voice clips unless --no-voices) plus the update ZIP and latest.json that installed copies read from
https://github.com/<repo>/releases/latest/download/latest.json, where <repo> comes from release.json.
Publishing needs the GitHub CLI (gh) signed in with write access, and a public repository.
"""
import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

root = Path(__file__).resolve().parent
sys.path.insert(0, str(root / "voice"))
from package_windows import installer, update_archive  # noqa: E402

CARGO = root / "Cargo.toml"
VERSION = re.compile(r'(\[workspace\.package\][^\[]*?\nversion = ")([^"]+)(")', re.S)


def parse(text):
    match = re.fullmatch(r"v?(\d+)\.(\d+)\.(\d+)", text.strip())
    if not match:
        sys.exit(f"Use a plain version like 0.2.0, not {text!r}.")
    return tuple(int(part) for part in match.groups())


def run(*command, capture=False):
    print("+", " ".join(command), flush=True)
    result = subprocess.run(command, cwd=root, text=True, capture_output=capture)
    if result.returncode:
        if capture:
            print(result.stdout, result.stderr, sep="\n")
        sys.exit(f"Failed: {' '.join(command)}")
    return result.stdout if capture else ""


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("version", help="new version, for example 0.2.0")
    parser.add_argument("--notes", default="", help="release notes; the first line shows in the app")
    parser.add_argument("--notes-file", type=Path, help="read release notes from a file")
    parser.add_argument("--publish", action="store_true", help="push and upload the GitHub release")
    parser.add_argument("--skip-checks", action="store_true", help="skip fmt, tests and clippy")
    parser.add_argument("--allow-dirty", action="store_true", help="release with uncommitted changes")
    parser.add_argument("--no-voices", action="store_true", help="leave the voice clips out of the installer")
    args = parser.parse_args()

    notes = args.notes_file.read_text(encoding="utf-8") if args.notes_file else args.notes
    repo = json.loads((root / "release.json").read_text(encoding="utf-8")).get("repo", "").strip()
    if not re.fullmatch(r"[\w.-]+/[\w.-]+", repo):
        sys.exit('Set "repo" in release.json to the GitHub owner/name that hosts releases.')
    cargo = CARGO.read_text(encoding="utf-8")
    current = VERSION.search(cargo).group(2)
    new = ".".join(map(str, parse(args.version)))
    if parse(new) <= parse(current):
        sys.exit(f"{new} must be newer than the current version {current}.")
    if not args.allow_dirty and run("git", "status", "--porcelain", capture=True).strip():
        sys.exit("Commit or stash your changes first, or pass --allow-dirty.")
    tag = f"v{new}"
    if run("git", "tag", "--list", tag, capture=True).strip():
        sys.exit(f"Tag {tag} already exists.")

    CARGO.write_text(VERSION.sub(rf"\g<1>{new}\g<3>", cargo, count=1), encoding="utf-8")
    try:
        if not args.skip_checks:
            run("cargo", "fmt", "--all", "--", "--check")
            run("cargo", "test", "--workspace")
            run("cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings")
        run("cargo", "build", "--release", "-p", "studio", "-p", "agent")
    except SystemExit:
        CARGO.write_text(cargo, encoding="utf-8")
        raise

    out = root / "local/releases" / tag
    archive = update_archive(out / f"Agent-{new}-update.zip")
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    feed = out / "latest.json"
    feed.write_text(json.dumps({
        "version": new,
        "notes": notes.strip(),
        "url": f"https://github.com/{repo}/releases/download/{tag}/{archive.name}",
        "sha256": digest,
    }, indent=2) + "\n", encoding="utf-8")
    print(f"\nBuilt {archive} ({archive.stat().st_size / 1e6:.1f} MB, sha256 {digest})")
    setup = installer(voices=not args.no_voices, out=out)
    print(f"Built {setup} ({setup.stat().st_size / 1e6:.1f} MB)")

    run("git", "add", "Cargo.toml", "Cargo.lock")
    run("git", "commit", "-m", f"Release {tag}")
    run("git", "tag", "-a", tag, "-m", f"Agent {new}")

    upload = ["gh", "release", "create", tag, str(setup), str(archive), str(feed), "--repo", repo,
              "--title", f"Agent {new}", "--notes", notes.strip() or f"Agent {new}"]
    if not args.publish:
        print("\nNot published. To publish, run:\n  " + subprocess.list2cmdline(upload))
        return
    if run("git", "remote", capture=True).strip():
        run("git", "push", "--follow-tags")
    run(*upload)
    print(f"\nPublished {tag}. Installed copies will offer the update within six hours or on next start.")


if __name__ == "__main__":
    main()

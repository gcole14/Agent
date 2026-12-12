//! Finds newer Agent releases and installs them over the running app folder.
//!
//! A release feed is a small JSON file: `{"version", "notes", "url", "sha256"}`. The update archive
//! mirrors the install layout (Setup.cmd, target/release/*.exe, voice/*). Files are swapped by
//! renaming the existing copy to `*.old`, which Windows allows even for the running executable.
use sha2::{Digest, Sha256};
use std::{
    env, fs, io,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const NO_WINDOW: u32 = 0x0800_0000;
/// A change to these needs Setup to refresh the Python environments after installing.
const DEPENDENCIES: [&str; 3] = [
    "voice/requirements.txt",
    "voice/models.lock",
    "voice/cuda.lock",
];
/// Folders that may hold replaced `*.old` files after an update.
const SWAPPED: [&str; 3] = ["", "target/release", "voice"];

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub sha256: String,
}

/// The feed URL: `AGENT_UPDATE_FEED` overrides the GitHub repository named in release.json.
pub fn feed() -> Option<String> {
    if let Some(feed) = env::var("AGENT_UPDATE_FEED")
        .ok()
        .filter(|f| !f.trim().is_empty())
    {
        return Some(feed.trim().to_owned());
    }
    let repo = env!("AGENT_RELEASE_REPO");
    (!repo.is_empty())
        .then(|| format!("https://github.com/{repo}/releases/latest/download/latest.json"))
}

/// Parses a plain `X.Y.Z` version with an optional leading `v`.
pub fn version(text: &str) -> Option<[u64; 3]> {
    let mut parts = text.trim().trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse::<u64>().ok();
    let parsed = [next()?, next()?, next()?];
    parts.next().is_none().then_some(parsed)
}

impl Release {
    pub fn is_newer(&self) -> bool {
        version(&self.version) > version(CURRENT)
    }
    /// First line of the release notes, for the update banner.
    pub fn summary(&self) -> &str {
        self.notes
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or_default()
    }
}

pub fn parse(json: &[u8]) -> Result<Release, String> {
    let value: serde_json::Value =
        serde_json::from_slice(json).map_err(|_| "The update feed is not valid JSON.")?;
    let field = |name: &str| {
        value
            .get(name)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    let release = Release {
        version: field("version"),
        notes: field("notes"),
        url: field("url"),
        sha256: field("sha256").to_ascii_lowercase(),
    };
    if version(&release.version).is_none() {
        return Err("The update feed has no valid version.".into());
    }
    if !(release.url.starts_with("https://") || Path::new(&release.url).is_absolute()) {
        return Err("The update download must use HTTPS.".into());
    }
    if release.sha256.len() != 64 || !release.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("The update feed has no valid SHA-256 checksum.".into());
    }
    Ok(release)
}

fn system32(name: &str) -> PathBuf {
    env::var_os("SystemRoot")
        .map(|root| PathBuf::from(root).join("System32").join(name))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| name.into())
}

/// Copies an HTTPS URL or local path to `dest`.
fn fetch(source: &str, dest: &Path, seconds: u32) -> io::Result<()> {
    if !source.starts_with("https://") {
        return fs::copy(source, dest).map(drop);
    }
    let status = Command::new(system32("curl.exe"))
        .args(["-fsSL", "--proto", "=https", "--retry", "2", "--max-time"])
        .arg(seconds.to_string())
        .arg("-o")
        .arg(dest)
        .arg(source)
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else if status.code() == Some(22) {
        Err(io::Error::other("No published release was found."))
    } else {
        Err(io::Error::other(
            "Could not reach the update server. Check your connection.",
        ))
    }
}

/// Downloads the feed. `Ok(None)` means updates are not configured.
pub fn check(root: &Path) -> io::Result<Option<Release>> {
    let Some(feed) = feed() else {
        return Ok(None);
    };
    let dir = root.join("local/updates");
    fs::create_dir_all(&dir)?;
    let path = dir.join("latest.json");
    fetch(&feed, &path, 20)?;
    let bytes = fs::read(&path);
    let _ = fs::remove_file(&path);
    parse(&bytes?).map(Some).map_err(io::Error::other)
}

fn sha256(path: &Path) -> io::Result<String> {
    let digest = Sha256::digest(fs::read(path)?);
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

/// Downloads, verifies and installs `release` into `root`. Returns whether Setup must rerun.
pub fn install(root: &Path, release: &Release) -> io::Result<bool> {
    let dir = root.join("local/updates");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    let archive = dir.join(format!("Agent-{}.zip", release.version));
    fetch(&release.url, &archive, 900)?;
    if sha256(&archive)? != release.sha256 {
        return Err(io::Error::other(
            "The downloaded update failed verification. Nothing was changed.",
        ));
    }
    let staging = dir.join("staging");
    fs::create_dir_all(&staging)?;
    // Windows tar (bsdtar) reads ZIP files and refuses absolute or parent-relative entries.
    let extracted = Command::new(system32("tar.exe"))
        .arg("-xf")
        .arg(&archive)
        .arg("-C")
        .arg(&staging)
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if !extracted.success() {
        return Err(io::Error::other("Could not unpack the update."));
    }
    apply(&staging, root)
}

fn files(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            files(&path, base, out)?;
        } else {
            out.push(path.strip_prefix(base).unwrap().to_path_buf());
        }
    }
    Ok(())
}

fn old(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".old");
    name.into()
}

/// Copies every staged file over `root`, keeping replaced files as `*.old` until the next start.
/// Restores the previous files if any copy fails. Returns whether dependency locks changed.
pub fn apply(staging: &Path, root: &Path) -> io::Result<bool> {
    if !staging.join("target/release/agent.exe").is_file() {
        return Err(io::Error::other(
            "The update is incomplete. Nothing was changed.",
        ));
    }
    let mut list = Vec::new();
    files(staging, staging, &mut list)?;
    if list.iter().any(|rel| rel.starts_with("local")) {
        return Err(io::Error::other(
            "The update tried to replace personal data. Nothing was changed.",
        ));
    }
    let dependencies = DEPENDENCIES
        .iter()
        .any(|file| fs::read(staging.join(file)).ok() != fs::read(root.join(file)).ok());
    let mut moved = Vec::new();
    let mut created = Vec::new();
    let result = list.iter().try_for_each(|rel| {
        let dest = root.join(rel);
        fs::create_dir_all(dest.parent().unwrap())?;
        if dest.exists() {
            let backup = old(&dest);
            let _ = fs::remove_file(&backup);
            fs::rename(&dest, &backup)?;
            moved.push(dest.clone());
        }
        created.push(dest.clone());
        fs::copy(staging.join(rel), &dest).map(drop)
    });
    if let Err(err) = result {
        for dest in &created {
            let _ = fs::remove_file(dest);
        }
        for dest in &moved {
            let _ = fs::rename(old(dest), dest);
        }
        return Err(io::Error::other(format!(
            "Could not install the update: {err}. The previous version was kept."
        )));
    }
    Ok(dependencies)
}

/// Removes leftovers from a previous update. Files still in use are retried next start.
pub fn cleanup(root: &Path) {
    let _ = fs::remove_dir_all(root.join("local/updates"));
    for dir in SWAPPED {
        let Ok(entries) = fs::read_dir(root.join(dir)) else {
            continue;
        };
        for path in entries.flatten().map(|e| e.path()) {
            if path.extension().is_some_and(|ext| ext == "old") && path.is_file() {
                let _ = fs::remove_file(path);
            }
        }
    }
}

/// Starts the new version, through Setup when the Python dependencies changed.
pub fn restart(root: &Path, dependencies: bool) -> io::Result<()> {
    if dependencies {
        Command::new(system32("cmd.exe"))
            .args(["/c", "start", "Agent setup", "Setup.cmd"])
            .current_dir(root)
            .creation_flags(NO_WINDOW)
            .spawn()?;
    } else {
        Command::new(root.join("target/release/agent.exe"))
            .arg("--updated")
            .current_dir(root)
            .spawn()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("agent-update-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn put(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn read(root: &Path, rel: &str) -> String {
        fs::read_to_string(root.join(rel)).unwrap()
    }

    #[test]
    fn versions_compare_numerically() {
        assert_eq!(version("v0.10.2"), Some([0, 10, 2]));
        assert!(version("0.10.0") > version("0.9.9"));
        for bad in ["", "1.2", "1.2.3.4", "1.2.x", "1.2.3-beta"] {
            assert_eq!(version(bad), None, "{bad}");
        }
    }

    #[test]
    fn feed_validation() {
        let sha = "a".repeat(64);
        let ok = format!(
            r#"{{"version":"v99.0.0","notes":"\nFaster startup\nMore","url":"https://example.com/a.zip","sha256":"{}"}}"#,
            sha.to_uppercase()
        );
        let release = parse(ok.as_bytes()).unwrap();
        assert!(release.is_newer());
        assert_eq!(release.sha256, sha);
        assert_eq!(release.summary(), "Faster startup");
        let old = ok.replace("v99.0.0", "0.0.1");
        assert!(!parse(old.as_bytes()).unwrap().is_newer());
        for bad in [
            ok.replace("https://", "http://"),
            ok.replace(&sha.to_uppercase(), "abc"),
            ok.replace("v99.0.0", "latest"),
            "<html>".into(),
        ] {
            assert!(parse(bad.as_bytes()).is_err(), "{bad}");
        }
    }

    #[test]
    fn apply_swaps_files_and_detects_dependencies() {
        let root = temp("root");
        let staging = temp("staging");
        put(&root, "target/release/agent.exe", "old exe");
        put(&root, "voice/requirements.txt", "numpy");
        put(&root, "local/voice-settings.json", "{}");
        put(&staging, "target/release/agent.exe", "new exe");
        put(&staging, "voice/requirements.txt", "numpy");
        put(&staging, "voice/new.py", "print()");
        assert!(!apply(&staging, &root).unwrap());
        assert_eq!(read(&root, "target/release/agent.exe"), "new exe");
        assert_eq!(read(&root, "target/release/agent.exe.old"), "old exe");
        assert_eq!(read(&root, "voice/new.py"), "print()");
        assert_eq!(read(&root, "local/voice-settings.json"), "{}");
        put(&staging, "voice/requirements.txt", "numpy\ntorch");
        assert!(apply(&staging, &root).unwrap());
        cleanup(&root);
        assert!(!root.join("target/release/agent.exe.old").exists());
        assert!(!root.join("voice/requirements.txt.old").exists());
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(staging).unwrap();
    }

    #[test]
    fn apply_rejects_bad_archives_and_rolls_back() {
        let root = temp("rollback");
        let staging = temp("rollback-staging");
        put(&root, "target/release/agent.exe", "old exe");
        put(&staging, "voice/worker.py", "new");
        assert!(apply(&staging, &root).is_err());
        put(&staging, "target/release/agent.exe", "new exe");
        put(&staging, "local/voice-settings.json", "{}");
        assert!(apply(&staging, &root).is_err());
        fs::remove_file(staging.join("local/voice-settings.json")).unwrap();
        // A file where a staged folder must go makes the install fail after agent.exe was swapped.
        put(&root, "voice", "not a folder");
        assert!(apply(&staging, &root).is_err());
        assert_eq!(read(&root, "target/release/agent.exe"), "old exe");
        assert!(!root.join("target/release/agent.exe.old").exists());
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(staging).unwrap();
    }

    #[test]
    fn install_verifies_and_unpacks_a_zip() {
        let root = temp("install");
        let source = temp("install-source");
        put(&root, "target/release/agent.exe", "old exe");
        put(&source, "target/release/agent.exe", "new exe");
        put(&source, "Setup.cmd", "@echo off");
        let archive = env::temp_dir().join(format!("agent-update-{}.zip", std::process::id()));
        let packed = Command::new(system32("tar.exe"))
            .arg("-a")
            .arg("-cf")
            .arg(&archive)
            .args(["-C"])
            .arg(&source)
            .args(["Setup.cmd", "target"])
            .status()
            .unwrap();
        assert!(packed.success());
        let mut release = Release {
            version: "9.9.9".into(),
            notes: String::new(),
            url: archive.display().to_string(),
            sha256: "0".repeat(64),
        };
        assert!(install(&root, &release).is_err());
        assert_eq!(read(&root, "target/release/agent.exe"), "old exe");
        release.sha256 = sha256(&archive).unwrap();
        assert!(!install(&root, &release).unwrap());
        assert_eq!(read(&root, "target/release/agent.exe"), "new exe");
        assert_eq!(read(&root, "Setup.cmd"), "@echo off");
        fs::remove_file(archive).unwrap();
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(source).unwrap();
    }
}

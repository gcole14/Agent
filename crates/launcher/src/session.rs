use std::{
    env, fs, io,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};

pub use voice_settings::Preferences as Settings;
use voice_settings::{JEV_ENDPOINT, Provider};

pub fn root() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent()?.parent()?.parent().map(Path::to_path_buf))
        .filter(|dir| dir.join("voice/worker.py").is_file())
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
}
pub fn load(root: &Path) -> Settings {
    let mut prefs = fs::read(root.join("local/voice-settings.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Settings>(&b).ok())
        .unwrap_or_default();
    prefs.profile = if prefs.profile <= 3 {
        prefs.profile.saturating_sub(1)
    } else {
        0
    };
    prefs.normalize();
    prefs
}
fn save(settings: &Settings, root: &Path) -> io::Result<()> {
    let path = root.join("local/voice-settings.json");
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut persisted = settings.clone();
    // IDs 1 and 2 remain compatible with existing Studio preferences.
    persisted.profile += 1;
    fs::write(&tmp, serde_json::to_vec_pretty(&persisted)?)?;
    fs::rename(tmp, path)
}
pub fn provider(endpoint: &str, model: &str, allow_jev: bool) -> Result<Provider, &'static str> {
    let endpoint = endpoint.trim();
    let url = url::Url::parse(endpoint).map_err(|_| "Enter a full API endpoint URL.")?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if endpoint.len() > 512
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !(url.scheme() == "https" || (local && url.scheme() == "http"))
    {
        return Err(
            "Use an HTTPS endpoint without credentials or a query. Localhost can use HTTP.",
        );
    }
    if !(url.path().ends_with("/chat/completions") || allow_jev && url.as_str() == JEV_ENDPOINT) {
        return Err("Enter the full Chat Completions endpoint, ending in /chat/completions.");
    }
    let model = model.trim();
    if model.is_empty() || model.chars().any(char::is_control) {
        return Err("Enter the provider's model ID.");
    }
    Ok(Provider {
        endpoint: url.to_string(),
        model: model.to_owned(),
    })
}

pub fn preview(index: usize) -> io::Result<()> {
    let file = match index {
        0 => "jarvis.wav",
        1 => "ultron.wav",
        2 => "cowboy.wav",
        _ => return Err(io::Error::other("Select a saved profile first.")),
    };
    let path = root().join("local/previews").join(file);
    let wide: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: the nul-terminated filename remains valid for the entire Win32 call.
    if unsafe {
        PlaySoundW(
            wide.as_ptr(),
            std::ptr::null_mut(),
            SND_ASYNC | SND_FILENAME | SND_NODEFAULT,
        )
    } == 0
    {
        return Err(io::Error::other("Could not play the saved sample."));
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Save,
    Preview,
    Studio,
    Assistant,
}

pub fn execute(
    action: Action,
    settings: Settings,
    keys: [String; 2],
    smoke: bool,
) -> io::Result<Option<Settings>> {
    let root = root();
    if action == Action::Preview {
        preview(settings.profile)?;
        return Ok(None);
    }
    if !smoke {
        save(&settings, &root)?;
    }
    if action == Action::Save {
        crate::credentials::save(
            &keys,
            [&settings.thinking.endpoint, &settings.decision.endpoint],
        )?;
        return Ok(None);
    }
    let studio = root.join("target/release/studio.exe");
    if !studio.is_file() {
        return Err(io::Error::other(
            "Missing studio.exe. Build the release studio first.",
        ));
    }
    let mut command = if action == Action::Assistant {
        let python = root.join("local/models/Scripts/python.exe");
        if !python.is_file() || !root.join("local/voice-env/Scripts/python.exe").is_file() {
            return Err(io::Error::other(
                "Voice environment missing. See README for setup.",
            ));
        }
        let mut cmd = Command::new(python);
        cmd.args(["-B", "voice/worker.py", "--studio"]);
        if smoke {
            cmd.arg("--studio-smoke");
        }
        let providers = [settings.thinking, settings.decision];
        let keys = if smoke {
            keys
        } else {
            crate::credentials::resolve(keys, [&providers[0].endpoint, &providers[1].endpoint])?
        };
        for ((role, provider), key) in ["THINKING", "DECISION"]
            .into_iter()
            .zip(providers)
            .zip(keys)
        {
            cmd.env(format!("COMPANION_{role}_ENDPOINT"), provider.endpoint)
                .env(format!("COMPANION_{role}_MODEL"), provider.model)
                .env(format!("COMPANION_{role}_API_KEY"), key.trim());
        }
        cmd
    } else {
        let mut cmd = Command::new(studio);
        if smoke {
            cmd.arg("--smoke");
        }
        cmd
    };
    let log = fs::File::create(root.join("local/session.log"))?;
    let mut child = command
        .current_dir(&root)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .spawn()?;
    drop(command);
    if !child.wait()?.success() {
        return Err(io::Error::other("Session failed. See local/session.log."));
    }
    Ok(Some(load(&root)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoint_validation() {
        for endpoint in [
            "http://example.com/v1/chat/completions",
            "https://user:secret@example.com/v1/chat/completions",
            "https://example.com/v1/chat/completions?key=secret",
            "https://example.com/v1",
        ] {
            assert!(provider(endpoint, "model", false).is_err());
        }
        assert!(provider(JEV_ENDPOINT, "jev-latest", false).is_err());
        assert!(provider(JEV_ENDPOINT, "jev-latest", true).is_ok());
    }

    #[test]
    fn settings_interoperate() {
        let dir = env::temp_dir().join(format!("companion-gpui-{}", std::process::id()));
        let mut settings = load(&dir);
        settings.profile = 2;
        settings.name = "Alex Rivera".into();
        settings.primary_shortcut = "Ctrl+Shift+R".into();
        settings.alternate_shortcut = "F12".into();
        settings.toggle = true;
        settings.thinking = provider(
            "https://example.com/v1/chat/completions",
            "reply-model",
            false,
        )
        .unwrap();
        settings.decision = provider(
            "http://127.0.0.1:11434/v1/chat/completions",
            "expression-model",
            true,
        )
        .unwrap();
        settings.output = Some("Speaker".into());
        save(&settings, &dir).unwrap();
        assert_eq!(load(&dir), settings);
        let path = dir.join("local/voice-settings.json");
        for (stored, index) in [(0, 0), (1, 0), (2, 1), (3, 2)] {
            fs::write(
                &path,
                serde_json::json!({"profile":stored,"clip":false}).to_string(),
            )
            .unwrap();
            assert_eq!(load(&dir).profile, index);
        }
        fs::write(&path, br#"{"profile":1,"shortcut":1}"#).unwrap();
        let existing = load(&dir);
        assert_eq!(existing.primary_shortcut, "F8");
        assert_eq!(existing.alternate_shortcut, "Ctrl+Space");
        assert!(existing.name.is_empty());
        assert_eq!(
            existing.thinking.endpoint,
            voice_settings::DEEPSEEK_ENDPOINT
        );
        assert_eq!(existing.decision.endpoint, JEV_ENDPOINT);
        fs::write(&path, br#"{"profile":91}"#).unwrap();
        assert_eq!(load(&dir).profile, 0);
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir.join("local")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}

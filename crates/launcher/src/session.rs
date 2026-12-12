use serde::{Deserialize, Serialize};
use std::{
    env, fs, io,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};

#[derive(Default, Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub profile: usize,
    pub shortcut: usize,
    pub toggle: bool,
    pub output: Option<String>,
}
pub fn root() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent()?.parent()?.parent().map(Path::to_path_buf))
        .filter(|dir| dir.join("voice/worker.py").is_file())
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
}
impl Settings {
    pub fn load(root: &Path) -> Self {
        fs::read(root.join("local/voice-settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Self>(&b).ok())
            .filter(|p| p.profile <= 3 && p.shortcut < 4)
            .map(|mut p| {
                p.profile = p.profile.saturating_sub(1);
                p
            })
            .unwrap_or_default()
    }
    pub fn save(&self, root: &Path) -> io::Result<()> {
        let path = root.join("local/voice-settings.json");
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut persisted = self.clone();
        // IDs 1 and 2 remain compatible with existing Studio preferences.
        persisted.profile += 1;
        fs::write(&tmp, serde_json::to_vec_pretty(&persisted)?)?;
        fs::rename(tmp, path)
    }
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
        settings.save(&root)?;
    }
    if action == Action::Save {
        crate::credentials::save(&keys)?;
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
        for (var, value) in ["DEEPSEEK_API_KEY", "TYPESAFE_API_KEY"]
            .into_iter()
            .zip(if smoke {
                keys
            } else {
                crate::credentials::resolve(keys)?
            })
        {
            if !value.trim().is_empty() {
                cmd.env(var, value.trim());
            }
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
    Ok(Some(Settings::load(&root)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_interoperate() {
        let dir = env::temp_dir().join(format!("companion-gpui-{}", std::process::id()));
        let s = Settings {
            profile: 2,
            shortcut: 3,
            toggle: true,
            output: Some("Speaker".into()),
        };
        s.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), s);
        let path = dir.join("local/voice-settings.json");
        for (stored, index) in [(0, 0), (1, 0), (2, 1), (3, 2)] {
            fs::write(
                &path,
                serde_json::json!({"profile":stored,"clip":false}).to_string(),
            )
            .unwrap();
            assert_eq!(Settings::load(&dir).profile, index);
        }
        fs::write(&path, br#"{"profile":91}"#).unwrap();
        assert_eq!(Settings::load(&dir), Settings::default());
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir.join("local")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}

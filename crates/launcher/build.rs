//! Embeds the Agent icon and version details in the Windows executable.
use std::{env, fs, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon = manifest
        .join("../../assets/brand/agent.ico")
        .canonicalize()
        .unwrap();
    println!("cargo:rerun-if-changed={}", icon.display());
    // The GitHub repository whose releases carry updates, from release.json at the workspace root.
    let config = manifest.join("../../release.json");
    println!("cargo:rerun-if-changed={}", config.display());
    let text = fs::read_to_string(&config).unwrap_or_default();
    let repo = text
        .split_once("\"repo\"")
        .and_then(|(_, rest)| rest.split('"').nth(1))
        .unwrap_or_default();
    assert!(
        repo.is_empty() || repo.split('/').count() == 2,
        "release.json repo must look like owner/name"
    );
    println!("cargo:rustc-env=AGENT_RELEASE_REPO={repo}");
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = version
        .split(['.', '-'])
        .take(3)
        .collect::<Vec<_>>()
        .join(",");
    let icon = icon.display().to_string();
    let icon = icon.trim_start_matches(r"\\?\").replace('\\', "\\\\");
    let rc = format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "Agent"
      VALUE "ProductName", "Agent"
      VALUE "OriginalFilename", "agent.exe"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("agent.rc");
    fs::write(&out, rc).unwrap();
    embed_resource::compile(&out, embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}

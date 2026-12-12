use std::{fmt::Write, io};
use windows_sys::Win32::{Foundation::ERROR_NOT_FOUND, Security::Credentials::*};

use voice_settings::{DEEPSEEK_ENDPOINT, JEV_ENDPOINT};

fn target(role: usize, endpoint: &str) -> String {
    match (role, endpoint) {
        (0, DEEPSEEK_ENDPOINT) => "Companion/DeepSeek".into(),
        (1, JEV_ENDPOINT) => "Companion/Jev".into(),
        (role, endpoint) => {
            // Credential Manager target names are case insensitive. Encode the case-sensitive URL path.
            let slot = if role == 0 { "Thinking" } else { "Decision" };
            let mut name = format!("Companion/{slot}/");
            for byte in endpoint.bytes() {
                write!(name, "{byte:02x}").expect("writing to String");
            }
            name
        }
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

fn write(target: &str, value: &str) -> io::Result<()> {
    let mut name = wide(target);
    let mut user = wide("Companion");
    let mut bytes = value.as_bytes().to_vec();
    let entry = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        TargetName: name.as_mut_ptr(),
        UserName: user.as_mut_ptr(),
        CredentialBlob: bytes.as_mut_ptr(),
        CredentialBlobSize: bytes.len() as u32,
        ..Default::default()
    };
    // SAFETY: the buffers backing entry live through this synchronous call.
    if unsafe { CredWriteW(&entry, 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
fn read(target: &str) -> io::Result<String> {
    let mut ptr = std::ptr::null_mut();
    // SAFETY: CredReadW initializes ptr on success. Copy the blob before freeing it.
    unsafe {
        if CredReadW(wide(target).as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() == Some(ERROR_NOT_FOUND as i32) {
                return Ok(String::new());
            }
            return Err(error);
        }
        let entry = &*ptr;
        let bytes = if entry.CredentialBlobSize == 0 {
            vec![]
        } else {
            std::slice::from_raw_parts(entry.CredentialBlob, entry.CredentialBlobSize as usize)
                .to_vec()
        };
        CredFree(ptr.cast());
        String::from_utf8(bytes)
            .map_err(|_| io::Error::other("Replace the saved API key in Windows."))
    }
}
pub fn save(keys: &[String; 2], endpoints: [&str; 2]) -> io::Result<()> {
    for (role, (endpoint, key)) in endpoints.into_iter().zip(keys).enumerate() {
        if !key.trim().is_empty() {
            write(&target(role, endpoint), key.trim())?;
        }
    }
    Ok(())
}
pub fn resolve(mut keys: [String; 2], endpoints: [&str; 2]) -> io::Result<[String; 2]> {
    for (role, (endpoint, key)) in endpoints.into_iter().zip(&mut keys).enumerate() {
        if key.trim().is_empty() {
            *key = read(&target(role, endpoint))?;
        }
    }
    Ok(keys)
}
#[test]
fn disposable_credential_round_trip() {
    let name = format!(
        "Companion/Test-{}-{:?}",
        std::process::id(),
        std::time::SystemTime::now()
    );
    write(&name, "fixture").unwrap();
    let result = read(&name);
    // SAFETY: only delete the unique temporary test entry.
    assert_ne!(
        unsafe { CredDeleteW(wide(&name).as_ptr(), CRED_TYPE_GENERIC, 0) },
        0
    );
    assert_eq!(result.unwrap(), "fixture");
    assert!(read(&name).unwrap().is_empty());
}

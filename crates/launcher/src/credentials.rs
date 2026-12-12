use std::io;
use windows_sys::Win32::{Foundation::ERROR_NOT_FOUND, Security::Credentials::*};

const TARGETS: [&str; 2] = ["Companion/DeepSeek", "Companion/Jev"];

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
pub fn save(keys: &[String; 2]) -> io::Result<()> {
    for (target, key) in TARGETS.into_iter().zip(keys) {
        if !key.trim().is_empty() {
            write(target, key.trim())?;
        }
    }
    Ok(())
}
pub fn resolve(mut keys: [String; 2]) -> io::Result<[String; 2]> {
    for (target, key) in TARGETS.into_iter().zip(&mut keys) {
        if key.trim().is_empty() {
            *key = read(target)?;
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

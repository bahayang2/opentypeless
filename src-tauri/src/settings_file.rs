use ring::{
    aead, pbkdf2,
    rand::{SecureRandom, SystemRandom},
};
use std::{
    fs,
    io::{self, Read, Write},
    num::NonZeroU32,
    path::Path,
};
use tauri_plugin_dialog::DialogExt;

// V1 authenticates magic | version | salt | nonce as AAD. The version fixes the
// KDF cost, so a file cannot request an arbitrary amount of work.
const MAGIC: &[u8] = b"OTSET";
const VERSION: u8 = 1;
const SALT_START: usize = MAGIC.len() + 1;
const NONCE_START: usize = SALT_START + 16;
const HEADER_LEN: usize = NONCE_START + 12;
const OVERHEAD: usize = HEADER_LEN + 16; // AES-GCM tag
const MAX_PLAINTEXT: usize = 16 * 1024 * 1024;
const MAX_FILE: usize = MAX_PLAINTEXT + OVERHEAD;
const EXTENSION: &str = "otsettings";

pub(crate) async fn save(
    app: &tauri::AppHandle,
    password: String,
    plaintext: Vec<u8>,
) -> Result<bool, String> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        validate_password(&password)?;
        let Some(file) = app
            .dialog()
            .file()
            .add_filter("OpenTypeless", &[EXTENSION])
            .set_file_name(format!("OpenTypeless.{EXTENSION}"))
            .blocking_save_file()
        else {
            return Ok(false);
        };
        let path = file.into_path().map_err(|_| "io")?;
        validate_save_path(&path)?;
        let encrypted = encrypt(&password, plaintext)?;
        write_atomic(&path, &encrypted).map_err(|_| "io")?;
        Ok(true)
    })
    .await
    .map_err(|_| "io")?
}

pub(crate) async fn open(
    app: &tauri::AppHandle,
    password: String,
) -> Result<Option<Vec<u8>>, String> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        validate_password(&password)?;
        let Some(file) = app
            .dialog()
            .file()
            .add_filter("OpenTypeless", &[EXTENSION])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = file.into_path().map_err(|_| "io")?;
        let mut data = Vec::new();
        fs::File::open(path)
            .map_err(|_| "io")?
            .take(MAX_FILE as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|_| "io")?;
        decrypt(&password, data).map(Some)
    })
    .await
    .map_err(|_| "io")?
}

fn validate_save_path(path: &Path) -> Result<(), &'static str> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(EXTENSION))
    {
        return Err("invalid_file");
    }
    Ok(())
}

fn validate_password(password: &str) -> Result<(), &'static str> {
    if password.chars().take(8).count() < 8 {
        return Err("invalid_password");
    }
    Ok(())
}

fn key_and_nonce(
    password: &str,
    header: &[u8; HEADER_LEN],
) -> Result<(aead::LessSafeKey, aead::Nonce), &'static str> {
    let mut bytes = [0; 32];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(600_000).unwrap(),
        &header[SALT_START..NONCE_START],
        password.as_bytes(),
        &mut bytes,
    );
    let key = aead::UnboundKey::new(&aead::AES_256_GCM, &bytes).map_err(|_| "io")?;
    let nonce = aead::Nonce::try_assume_unique_for_key(&header[NONCE_START..]).map_err(|_| "io")?;
    Ok((aead::LessSafeKey::new(key), nonce))
}

pub(crate) fn encrypt(password: &str, mut data: Vec<u8>) -> Result<Vec<u8>, String> {
    validate_password(password)?;
    if data.len() > MAX_PLAINTEXT {
        return Err("invalid_file".into());
    }
    let mut header = [0; HEADER_LEN];
    header[..MAGIC.len()].copy_from_slice(MAGIC);
    header[MAGIC.len()] = VERSION;
    SystemRandom::new()
        .fill(&mut header[SALT_START..])
        .map_err(|_| "io")?;
    let (key, nonce) = key_and_nonce(password, &header)?;
    data.reserve(OVERHEAD);
    key.seal_in_place_append_tag(nonce, aead::Aad::from(header), &mut data)
        .map_err(|_| "io")?;
    data.splice(..0, header);
    Ok(data)
}

pub(crate) fn decrypt(password: &str, mut data: Vec<u8>) -> Result<Vec<u8>, String> {
    validate_password(password)?;
    if !(OVERHEAD..=MAX_FILE).contains(&data.len()) || !data.starts_with(MAGIC) {
        return Err("invalid_file".into());
    }
    if data[MAGIC.len()] != VERSION {
        return Err("unsupported".into());
    }
    let header = *data.first_chunk::<HEADER_LEN>().ok_or("invalid_file")?;
    let (key, nonce) = key_and_nonce(password, &header)?;
    let len = key
        .open_within(nonce, aead::Aad::from(header), &mut data, HEADER_LEN..)
        .map_err(|_| "invalid_file")?
        .len();
    data.truncate(len);
    Ok(data)
}

pub(crate) fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let temp = path.with_file_name(format!(".opentypeless-{}.tmp", uuid::Uuid::new_v4()));
    let mut options = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.write(true).create_new(true).open(&temp)?;
    let result = file.write_all(data).and_then(|_| file.sync_all());
    drop(file);
    let result = result.and_then(|_| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

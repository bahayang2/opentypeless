//! Editable UTF-8 prompts in the installed resources or beside a standalone executable.
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

#[path = "prompt_keys.rs"]
mod keys;

pub const FILE_NAME: &str = "prompts.zh-TW.txt";
static CATALOG: OnceLock<Result<HashMap<String, String>, String>> = OnceLock::new();

fn placeholders(value: &str) -> Result<Vec<&str>, String> {
    let mut names = Vec::new();
    let mut rest = value;
    while let Some(start) = rest.find("{{") {
        rest = &rest[start + 2..];
        let end = rest.find("}}").ok_or("變數缺少結尾 }}")?;
        let name = &rest[..end];
        if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
            return Err(format!("無效的變數名稱：{name}"));
        }
        names.push(name);
        rest = &rest[end + 2..];
    }
    Ok(names)
}

fn parse(text: &str) -> Result<HashMap<String, String>, String> {
    let normalized = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut catalog = HashMap::new();
    let mut current: Option<String> = None;
    let mut body = String::new();
    let save = |catalog: &mut HashMap<String, String>, key: String, body: &mut String| {
        let value = body.strip_suffix('\n').unwrap_or(body).to_string();
        body.clear();
        if value.trim().is_empty() {
            return Err(format!("提示詞 {key} 不可為空白"));
        }
        if catalog.insert(key.clone(), value).is_some() {
            return Err(format!("提示詞識別名稱重複：{key}"));
        }
        Ok(())
    };
    for line in normalized.split_inclusive('\n') {
        if let Some(key) = line.strip_prefix("@@ ") {
            if let Some(previous) = current.take() {
                save(&mut catalog, previous, &mut body)?;
            }
            let key = key.trim();
            if key.is_empty()
                || !key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_'))
            {
                return Err(format!("無效的提示詞識別名稱：{key}"));
            }
            current = Some(key.to_string());
        } else if current.is_some() {
            body.push_str(line);
        } else if !line.trim().is_empty() {
            return Err("提示詞必須以 @@ 識別名稱 開頭".to_string());
        }
    }
    if let Some(key) = current {
        save(&mut catalog, key, &mut body)?;
    }
    for (key, value) in &catalog {
        if !keys::REQUIRED
            .iter()
            .any(|(known, _)| *known == key.as_str())
        {
            return Err(format!("未知的提示詞識別名稱：{key}"));
        }
        if value.contains('\0') {
            return Err(format!("提示詞 {key} 不可包含 NUL 字元"));
        }
    }
    for (key, expected) in keys::REQUIRED {
        let value = catalog
            .get(*key)
            .ok_or_else(|| format!("缺少必要提示詞：{key}"))?;
        let found = placeholders(value).map_err(|e| format!("提示詞 {key}：{e}"))?;
        if expected.iter().any(|name| !found.contains(name))
            || found.iter().any(|name| !expected.contains(name))
        {
            return Err(format!("提示詞 {key} 的變數錯誤；必須保留：{expected:?}"));
        }
    }
    Ok(catalog)
}

fn load(path: &Path) -> Result<HashMap<String, String>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("無法讀取提示詞檔案 {}：{error}", path.display()))?;
    parse(&text).map_err(|error| format!("提示詞檔案 {}：{error}", path.display()))
}

fn sibling_path() -> Result<PathBuf, String> {
    std::env::current_exe()
        .map(|exe| exe.with_file_name(FILE_NAME))
        .map_err(|_| "io".to_string())
}

pub(crate) fn backup_text() -> Result<String, String> {
    read_backup_text(&sibling_path()?)
}

fn read_backup_text(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|_| "io")?;
    let text = String::from_utf8(bytes).map_err(|_| "invalid_file")?;
    validate_backup_text(&text)?;
    Ok(text)
}

pub(crate) fn validate_backup_text(text: &str) -> Result<(), String> {
    parse(text)
        .map(|_| ())
        .map_err(|_| "invalid_file".to_string())
}

pub(crate) fn replace_backup_text(text: &str) -> Result<(), String> {
    replace_text_at(&sibling_path()?, text)
}

fn replace_text_at(path: &Path, text: &str) -> Result<(), String> {
    validate_backup_text(text)?;
    // Keep the current catalog intact until restart, including on rollback.
    crate::settings_file::write_atomic(path, text.as_bytes()).map_err(|_| "io".to_string())
}

pub fn initialize(package_info: &tauri::PackageInfo) -> Result<(), String> {
    CATALOG
        .get_or_init(|| {
            let exe =
                std::env::current_exe().map_err(|error| format!("無法取得執行檔位置：{error}"))?;
            let sibling = exe.parent().ok_or("無法取得執行檔目錄")?.join(FILE_NAME);

            // Only an absent file permits the platform resource lookup. An
            // invalid or unreadable user-edited copy must fail explicitly.
            match sibling.try_exists() {
                Ok(true) => load(&sibling),
                Ok(false) => {
                    let dir = tauri::utils::platform::resource_dir(
                        package_info,
                        &tauri::utils::Env::default(),
                    )
                    .map_err(|error| format!("無法取得提示詞資源目錄：{error}"))?;
                    load(&dir.join(FILE_NAME))
                }
                Err(error) => Err(format!("無法存取提示詞檔案 {}：{error}", sibling.display())),
            }
        })
        .as_ref()
        .map(|_| ())
        .map_err(Clone::clone)
}

fn catalog() -> &'static HashMap<String, String> {
    #[cfg(test)]
    let result = CATALOG.get_or_init(|| {
        load(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join(FILE_NAME),
        )
    });
    #[cfg(not(test))]
    let result = match CATALOG.get() {
        Some(result) => result,
        None => panic!("提示詞必須在啟動時成功載入"),
    };
    match result {
        Ok(catalog) => catalog,
        Err(error) => panic!("{error}"),
    }
}

pub fn get(key: &str) -> &'static str {
    catalog()
        .get(key)
        .unwrap_or_else(|| panic!("未註冊的提示詞識別名稱：{key}"))
        .as_str()
}

pub(crate) fn is_traditional_chinese(language: &str) -> bool {
    let mut parts = language.trim().split(['-', '_']);
    let base = parts.next().unwrap_or_default();
    let script_or_region = parts.next().unwrap_or_default();
    base.eq_ignore_ascii_case("zh")
        && (script_or_region.eq_ignore_ascii_case("TW")
            || script_or_region.eq_ignore_ascii_case("Hant"))
}

pub(crate) fn localized_scene_prompt<'a>(language: &str, id: &str, default: &'a str) -> &'a str {
    if is_traditional_chinese(language) {
        catalog().get(id).map_or(default, String::as_str)
    } else {
        default
    }
}

pub fn render(key: &str, values: &[(&str, &str)]) -> String {
    render_template(get(key), values)
}

fn render_template(template: &str, values: &[(&str, &str)]) -> String {
    let mut output = String::new();
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        output.push_str(&rest[..start]);
        rest = &rest[start + 2..];
        let end = rest.find("}}").expect("提示詞變數已通過驗證");
        let key = &rest[..end];
        let value = values
            .iter()
            .find(|(name, _)| *name == key)
            .unwrap_or_else(|| panic!("未提供提示詞變數：{key}"));
        output.push_str(value.1);
        rest = &rest[end + 2..];
    }
    output.push_str(rest);
    output
}

#[tauri::command]
pub fn get_builtin_prompts(language: &str) -> HashMap<String, String> {
    keys::REQUIRED
        .iter()
        .filter_map(|&(id, _)| {
            let default = crate::storage::builtin_scene_prompt(id)
                .or_else(|| crate::storage::system_scene_prompt(id))?;
            Some((
                id.to_owned(),
                localized_scene_prompt(language, id, default).to_owned(),
            ))
        })
        .collect()
}

pub fn show_startup_error(message: &str, show_dialog: bool) {
    eprintln!("{message}");
    if !show_dialog {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let message: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
        let title: Vec<u16> = "OpenTypeless：提示詞載入失敗"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                std::ptr::null_mut(),
                message.as_ptr(),
                title.as_ptr(),
                windows_sys::Win32::UI::WindowsAndMessaging::MB_OK
                    | windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONERROR,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> String {
        std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join(FILE_NAME),
        )
        .unwrap()
    }

    #[test]
    fn external_file_is_complete_and_editing_it_changes_loaded_prompts() {
        let path = std::env::temp_dir().join(format!("prompts-{}.txt", uuid::Uuid::new_v4()));
        std::fs::write(&path, source()).unwrap();
        let before = load(&path).unwrap();
        let changed = source().replace(
            "@@ connection.test\n你好",
            "@@ connection.test\n測試外部修改",
        );
        std::fs::write(&path, changed).unwrap();
        let after = load(&path).unwrap();
        assert_eq!(before["connection.test"], "你好");
        assert_eq!(after["connection.test"], "測試外部修改");
        std::fs::remove_file(&path).unwrap();
        assert!(load(&path).unwrap_err().contains("無法讀取"));
    }

    #[test]
    fn invalid_or_incomplete_files_are_rejected_without_fallback() {
        assert!(parse("").unwrap_err().contains("缺少必要提示詞"));
        assert!(parse("invalid").is_err());
        assert!(parse(&(source() + "@@ typo\n錯誤\n"))
            .unwrap_err()
            .contains("未知"));
        assert!(parse(&source().replace("你好", "你\0好"))
            .unwrap_err()
            .contains("NUL"));
        assert!(parse("@@ x\na\n@@ x\nb\n").unwrap_err().contains("重複"));
        assert!(parse("@@ x\n \n").unwrap_err().contains("空白"));
        assert!(parse(&source().replace("{{language}}", "{{missing}}"))
            .unwrap_err()
            .contains("變數錯誤"));
        assert!(parse(&source().replace("{{language}}", "{{language")).is_err());
        assert_eq!(
            parse(&source()).unwrap(),
            parse(&format!("\u{feff}{}", source().replace('\n', "\r\n"))).unwrap()
        );
    }

    #[test]
    fn substitution_never_interprets_placeholders_in_user_content() {
        assert_eq!(
            render_template(
                "{{question}} / {{text}}",
                &[("question", "{{text}}"), ("text", "原文")]
            ),
            "{{text}} / 原文"
        );
        assert!(get("polish.base").contains("臺灣繁體中文"));
        assert!(get("ask.normal").contains("臺灣繁體中文"));
    }
}

use super::{config, credentials::SettingsSecrets};
use crate::app_detector::user_mappings::UserAppMappingStore;
use crate::storage::{
    self, AppConfig, ConfigManager, CorrectionRule, DictionaryEntry, DictionaryStore,
};
use crate::{hotkey, prompts, settings_file};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager, WebviewWindow};

// Only the encrypted file crosses the machine boundary. Neither passwords nor
// the decrypted payload are returned to the renderer or sent to cloud backup.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PortableSettings {
    config: Value,
    credentials: SettingsSecrets,
    prompts: String,
    mappings: Value,
    dictionary: Vec<DictionaryEntry>,
    corrections: Vec<CorrectionRule>,
}

fn portable_config(mut config: AppConfig) -> Result<Value, String> {
    config.managed_stt_capability_state = None;
    config.stt_api_key.clear();
    config.stt_custom_api_key.clear();
    config.llm_api_key.clear();
    serde_json::to_value(config).map_err(|_| "invalid_file".into())
}

fn read_config(mut value: Value, mappings: &Value) -> Result<AppConfig, String> {
    // Older encrypted exports lack optional settings introduced after local.4.
    if let Some(fields) = value.as_object_mut() {
        fields
            .entry("llm_context_enabled")
            .or_insert(Value::Bool(false));
        fields.entry("developer_mode").or_insert(Value::Bool(false));
        fields
            .entry("ask_model")
            .or_insert_with(|| Value::String(String::new()));
        for key in ["llm_reasoning_effort", "ask_reasoning_effort"] {
            fields
                .entry(key)
                .or_insert_with(|| Value::String("auto".into()));
        }
    }
    // AppConfig has serde defaults for legacy installs. A partial backup must
    // not silently reset the destination to those defaults.
    let incoming: AppConfig = serde_json::from_value(value.clone()).map_err(|_| "invalid_file")?;
    if portable_config(incoming.clone())? != value {
        return Err("invalid_file".into());
    }
    let config = config::prepare_config_for_save(incoming).map_err(|_| "invalid_file")?;
    for mapping in mappings["mappings"].as_array().ok_or("invalid_file")? {
        if let Some(id) = mapping["scene_id"].as_str() {
            if storage::scene_prompt_for_id(&config, id).is_none() {
                return Err("invalid_file".into());
            }
        }
    }
    Ok(config)
}

fn check_window(window: &WebviewWindow) -> Result<(), String> {
    if window.label() != "main" {
        return Err("unsupported".into());
    }
    crate::update_install_request::ensure_local_window(window).map_err(|_| "unsupported".into())
}

#[tauri::command]
pub async fn export_local_settings(
    window: WebviewWindow,
    password: String,
) -> Result<bool, String> {
    check_window(&window)?;
    let app = window.app_handle().clone();
    let bytes = tauri::async_runtime::spawn_blocking(move || {
        let transaction = app.state::<hotkey::HotkeyConfigTransaction>();
        let _lock = transaction.0.try_lock().map_err(|_| "busy")?;
        let current = app
            .state::<ConfigManager>()
            .cached_input_config()
            .map_err(|_| "busy")?;
        let mappings = app.state::<UserAppMappingStore>().backup_mappings()?;
        let config = portable_config(current.clone())?;
        read_config(config.clone(), &mappings)?;
        let store = app.state::<DictionaryStore>();
        let dictionary = tauri::async_runtime::block_on(store.list()).map_err(|_| "io")?;
        let corrections =
            tauri::async_runtime::block_on(store.correction_rules()).map_err(|_| "io")?;
        storage::prepare_backup_dictionary(dictionary.clone()).map_err(|_| "invalid_file")?;
        storage::prepare_backup_correction_rules(corrections.clone())
            .map_err(|_| "invalid_file")?;
        let snapshot = PortableSettings {
            config,
            credentials: SettingsSecrets::capture(&current)?,
            prompts: prompts::backup_text()?,
            mappings,
            dictionary,
            corrections,
        };
        serde_json::to_vec(&snapshot).map_err(|_| "invalid_file".to_string())
    })
    .await
    .map_err(|_| "io")??;
    check_window(&window)?;
    settings_file::save(window.app_handle(), password, bytes).await
}

#[tauri::command]
pub async fn import_local_settings(
    window: WebviewWindow,
    password: String,
) -> Result<bool, String> {
    check_window(&window)?;
    let Some(bytes) = settings_file::open(window.app_handle(), password).await? else {
        return Ok(false);
    };
    check_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let snapshot = serde_json::from_slice(&bytes).map_err(|_| "invalid_file")?;
        restore(window.app_handle(), snapshot)?;
        Ok(true)
    })
    .await
    .map_err(|_| "restore")?
}

fn restore(app: &AppHandle, snapshot: PortableSettings) -> Result<(), String> {
    let mappings = app.state::<UserAppMappingStore>();
    mappings.validate_backup_mappings(&snapshot.mappings)?;
    prompts::validate_backup_text(&snapshot.prompts)?;
    let mut incoming = read_config(snapshot.config, &snapshot.mappings)?;
    let words =
        storage::prepare_backup_dictionary(snapshot.dictionary).map_err(|_| "invalid_file")?;
    let rules = storage::prepare_backup_correction_rules(snapshot.corrections)
        .map_err(|_| "invalid_file")?;
    if !incoming.microphone_device.is_empty()
        && !crate::audio::list_input_devices()
            .iter()
            .any(|d| d.name == incoming.microphone_device)
    {
        incoming.microphone_device.clear();
    }

    let transaction = app.state::<hotkey::HotkeyConfigTransaction>();
    let _lock = transaction.0.try_lock().map_err(|_| "busy")?;
    let _idle = hotkey::reserve_input_installation(app).ok_or("busy")?;
    let history = app.state::<storage::HistoryStore>();
    let _restore = history.reserve_backup_restore().map_err(|_| "busy")?;
    let manager = app.state::<ConfigManager>();
    let mut previous = manager.cached_input_config().map_err(|_| "busy")?;
    storage::validate_custom_scene_transition(Some(&previous), &incoming)
        .map_err(|_| "invalid_file")?;
    if !previous.stt_api_key.is_empty()
        || !previous.stt_custom_api_key.is_empty()
        || !previous.llm_api_key.is_empty()
    {
        (_, previous) = manager
            .migrate_current_credentials_commit()
            .map_err(|_| "credentials")?;
    }
    snapshot
        .credentials
        .check_destinations(&previous, &incoming)?;
    let old_text = prompts::backup_text()?;
    let old_mappings = mappings.backup_mappings()?;
    let mut text_changed = false;
    let mut mappings_changed = false;
    let mut config_changed = false;
    let old_keys = snapshot.credentials.apply()?;
    app.state::<crate::dictation_context::DictationContext>()
        .clear();
    // SQLite commits last; everything before it has an in-memory undo copy.
    let result = (|| {
        if old_text != snapshot.prompts {
            prompts::replace_backup_text(&snapshot.prompts)?;
            text_changed = true;
        }
        if old_mappings != snapshot.mappings {
            mappings.replace_backup_mappings(&snapshot.mappings)?;
            mappings_changed = true;
        }
        let saved = manager
            .commit_current_config(|current| {
                *current = storage::config_with_native_managed_state(incoming, Some(current));
                Ok(())
            })
            .map_err(|_| "restore")?;
        config_changed = true;
        app.state::<DictionaryStore>()
            .merge_settings_dictionary(words, rules)
            .map_err(|_| "restore")?;
        Ok(saved)
    })();
    match result {
        Ok((revision, config)) => {
            config::emit_config_commit(app, manager.config_epoch(), revision, &config);
            Ok(())
        }
        Err(error) => {
            let mut failed = false;
            if config_changed {
                failed |= manager
                    .commit_current_config(|current| {
                        *current =
                            storage::config_with_native_managed_state(previous, Some(current));
                        Ok(())
                    })
                    .is_err();
            }
            if mappings_changed {
                failed |= mappings.replace_backup_mappings(&old_mappings).is_err();
            }
            if text_changed {
                failed |= prompts::replace_backup_text(&old_text).is_err();
            }
            failed |= old_keys.rollback().is_err();
            Err(if failed { "rollback".into() } else { error })
        }
    }
}

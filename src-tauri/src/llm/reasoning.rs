use std::collections::HashMap;
use std::sync::OnceLock;

pub(crate) fn ask_model(config: &crate::storage::AppConfig) -> &str {
    let model = config.ask_model.trim();
    if config.llm_provider == "openai" && !model.is_empty() {
        model
    } else {
        config.llm_model.trim()
    }
}

// Drafts and practice transformations use the polish pipeline with a session-local config.
pub(crate) fn use_ask_model_for_polish(config: &mut crate::storage::AppConfig) {
    if config.llm_provider == "openai" {
        config.llm_model = ask_model(config).to_owned();
        config.llm_reasoning_effort = config.ask_reasoning_effort.clone();
    }
}

pub(crate) fn sanitized_effort(provider: &str, model: &str, effort: &str) -> Option<&'static str> {
    if provider != "openai" || matches!(effort, "" | "auto") {
        return None;
    }
    static LEVELS: OnceLock<HashMap<String, Vec<String>>> = OnceLock::new();
    let levels = LEVELS.get_or_init(|| {
        serde_json::from_str(include_str!("../../../src/lib/reasoningLevels.json"))
            .expect("reasoningLevels.json must map model IDs to supported efforts")
    });
    levels
        .get(model.trim())?
        .iter()
        .find(|level| *level == effort)
        .map(String::as_str)
}

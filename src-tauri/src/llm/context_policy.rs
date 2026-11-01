use crate::app_detector::types::{
    AppStyleOverride, ArtifactKind, ContextFamily, Density, Formality, ListBehavior, MarkupPolicy,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextPolicy {
    pub artifact_kind: ArtifactKind,
    pub formality: Formality,
    pub density: Density,
    pub markup: MarkupPolicy,
    pub list_behavior: ListBehavior,
    pub sentence_completeness: bool,
    pub preserve_technical_tokens: bool,
    pub forbidden_additions: Vec<&'static str>,
}

impl ContextPolicy {
    pub fn for_family(family: ContextFamily) -> Self {
        use ArtifactKind::*;
        use Density::*;
        use Formality::*;
        use ListBehavior::*;
        use MarkupPolicy::*;

        match family {
            ContextFamily::Email => Self {
                artifact_kind: Email,
                formality: Professional,
                density: Balanced,
                markup: PlainText,
                list_behavior: NumberWhenExplicit,
                sentence_completeness: true,
                preserve_technical_tokens: true,
                forbidden_additions: vec![
                    crate::prompts::get("forbidden.subject_line"),
                    crate::prompts::get("forbidden.recipient_not_spoken"),
                ],
            },
            ContextFamily::WorkChat => Self {
                artifact_kind: Message,
                formality: Neutral,
                density: Compact,
                markup: PlainText,
                list_behavior: LineBreaks,
                sentence_completeness: false,
                preserve_technical_tokens: true,
                forbidden_additions: vec![
                    crate::prompts::get("forbidden.status_heading"),
                    crate::prompts::get("forbidden.greeting"),
                    crate::prompts::get("forbidden.sign_off"),
                ],
            },
            ContextFamily::PersonalChat => Self {
                artifact_kind: Message,
                formality: Casual,
                density: Compact,
                markup: PlainText,
                list_behavior: LineBreaks,
                sentence_completeness: false,
                preserve_technical_tokens: false,
                forbidden_additions: vec![
                    crate::prompts::get("forbidden.status_heading"),
                    crate::prompts::get("forbidden.business_framing"),
                    crate::prompts::get("forbidden.sign_off"),
                ],
            },
            ContextFamily::Document => Self {
                artifact_kind: Prose,
                formality: Neutral,
                density: Expanded,
                markup: Structured,
                list_behavior: NumberWhenExplicit,
                sentence_completeness: true,
                preserve_technical_tokens: true,
                forbidden_additions: vec![
                    crate::prompts::get("forbidden.title"),
                    crate::prompts::get("forbidden.executive_summary"),
                    crate::prompts::get("forbidden.citation"),
                ],
            },
            ContextFamily::ProjectManagement => Self {
                artifact_kind: TaskUpdate,
                formality: Neutral,
                density: Compact,
                markup: Light,
                list_behavior: Preserve,
                sentence_completeness: true,
                preserve_technical_tokens: true,
                forbidden_additions: vec![
                    crate::prompts::get("forbidden.assignee"),
                    crate::prompts::get("forbidden.deadline"),
                    crate::prompts::get("forbidden.ticket_field"),
                ],
            },
            ContextFamily::DeveloperCollaboration => Self {
                artifact_kind: DeveloperNote,
                formality: Neutral,
                density: Compact,
                markup: Light,
                list_behavior: Preserve,
                sentence_completeness: true,
                preserve_technical_tokens: true,
                forbidden_additions: vec![
                    crate::prompts::get("forbidden.code"),
                    crate::prompts::get("forbidden.commit_hash"),
                    crate::prompts::get("forbidden.implementation_detail"),
                ],
            },
            ContextFamily::PromptOrCode => Self {
                artifact_kind: Prompt,
                formality: Neutral,
                density: Balanced,
                markup: Structured,
                list_behavior: NumberWhenExplicit,
                sentence_completeness: true,
                preserve_technical_tokens: true,
                forbidden_additions: vec![
                    crate::prompts::get("forbidden.code"),
                    crate::prompts::get("forbidden.requirements"),
                    crate::prompts::get("forbidden.acceptance_criteria"),
                ],
            },
            ContextFamily::Support => Self {
                artifact_kind: SupportReply,
                formality: Professional,
                density: Balanced,
                markup: PlainText,
                list_behavior: NumberWhenExplicit,
                sentence_completeness: true,
                preserve_technical_tokens: true,
                forbidden_additions: vec![
                    crate::prompts::get("forbidden.policy"),
                    crate::prompts::get("forbidden.refund_promise"),
                    crate::prompts::get("forbidden.resolution_guarantee"),
                ],
            },
            ContextFamily::Social => Self {
                artifact_kind: SocialPost,
                formality: Casual,
                density: Compact,
                markup: PlainText,
                list_behavior: Preserve,
                sentence_completeness: true,
                preserve_technical_tokens: false,
                forbidden_additions: vec![
                    crate::prompts::get("forbidden.hashtag"),
                    crate::prompts::get("forbidden.emoji"),
                    crate::prompts::get("forbidden.call_to_action"),
                ],
            },
            ContextFamily::General => Self {
                artifact_kind: Prose,
                formality: Neutral,
                density: Balanced,
                markup: Light,
                list_behavior: NumberWhenExplicit,
                sentence_completeness: true,
                preserve_technical_tokens: true,
                forbidden_additions: vec![
                    crate::prompts::get("forbidden.greeting"),
                    crate::prompts::get("forbidden.heading"),
                    crate::prompts::get("forbidden.sign_off"),
                ],
            },
        }
    }

    pub fn with_override(mut self, value: AppStyleOverride) -> Self {
        self.artifact_kind = value.artifact_kind;
        self.formality = value.formality;
        self.density = value.density;
        self.markup = value.markup;
        self.list_behavior = value.list_behavior;
        self
    }

    pub fn render_family_rules(&self, family: ContextFamily) -> String {
        let family_rule = match family {
            ContextFamily::Email => crate::prompts::get("context.Email"),
            ContextFamily::WorkChat => crate::prompts::get("context.WorkChat"),
            ContextFamily::PersonalChat => crate::prompts::get("context.PersonalChat"),
            ContextFamily::Document => crate::prompts::get("context.Document"),
            ContextFamily::ProjectManagement => crate::prompts::get("context.ProjectManagement"),
            ContextFamily::DeveloperCollaboration => {
                crate::prompts::get("context.DeveloperCollaboration")
            }
            ContextFamily::PromptOrCode => crate::prompts::get("context.PromptOrCode"),
            ContextFamily::Support => crate::prompts::get("context.Support"),
            ContextFamily::Social => crate::prompts::get("context.Social"),
            ContextFamily::General => crate::prompts::get("context.General"),
        };
        crate::prompts::render(
            "context.family_template",
            &[
                ("rule", family_rule),
                (
                    "density",
                    crate::prompts::get(&format!("density.{:?}", self.density)),
                ),
                ("forbidden", &self.forbidden_additions.join("、")),
            ],
        )
    }

    pub fn render_override_rules(&self) -> String {
        crate::prompts::render(
            "context.override_template",
            &[
                (
                    "artifact",
                    crate::prompts::get(&format!("artifact.{:?}", self.artifact_kind)),
                ),
                (
                    "formality",
                    crate::prompts::get(&format!("formality.{:?}", self.formality)),
                ),
                (
                    "density",
                    crate::prompts::get(&format!("density.{:?}", self.density)),
                ),
                (
                    "markup",
                    crate::prompts::get(&format!("markup.{:?}", self.markup)),
                ),
                (
                    "list",
                    crate::prompts::get(&format!("list.{:?}", self.list_behavior)),
                ),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_policy_forbids_unspoken_social_and_support_content() {
        let social = ContextPolicy::for_family(ContextFamily::Social);
        assert!(social.forbidden_additions.contains(&"主題標籤"));
        assert!(social.forbidden_additions.contains(&"表情符號"));

        let support = ContextPolicy::for_family(ContextFamily::Support);
        assert!(support.forbidden_additions.contains(&"退款承諾"));
        assert!(support.forbidden_additions.contains(&"政策"));
    }
}

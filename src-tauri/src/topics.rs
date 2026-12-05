//! Photographer-facing topic candidates.
//!
//! This taxonomy is intentionally independent from Places365 scene leaves and
//! from subject detection. The bundled SigLIP 2 adapter is the single topic
//! candidate provider; prompts and selection rules are versioned separately
//! from the database contract.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TopicLabelDefinition {
    pub id: &'static str,
    pub display_name: &'static str,
    pub prompts: &'static [&'static str],
    pub threshold: f32,
}

pub const TAXONOMY_VERSION: &str = "photo-organizer-photography-topics-v7";
pub const SCORE_MARGIN: f32 = 0.035;
pub const MAX_RAW_CANDIDATES: usize = 16;
pub const PORTRAIT_SUBJECT_SCORE_THRESHOLD: f32 = 0.55;
pub const ACTIVE_TOPIC_IDS: [&str; 4] = [
    "photo_portrait",
    "photo_landscape",
    "photo_wildlife",
    "photo_still_life",
];

const PORTRAIT_PROMPTS: &[&str] = &[
    "a portrait photograph",
    "a headshot or half-length portrait",
    "a posed or candid portrait photograph",
];
const LANDSCAPE_PROMPTS: &[&str] = &[
    "a landscape photograph",
    "a scenic nature landscape photograph",
    "a mountain, coast, or open landscape photograph",
];
const ARCHITECTURE_PROMPTS: &[&str] = &[
    "architecture",
    "a building",
    "an interior or designed space",
];
const STILL_LIFE_PROMPTS: &[&str] = &[
    "a close-up still life photograph",
    "a close-up of an object",
    "a product detail photograph",
];
const WILDLIFE_PROMPTS: &[&str] = &[
    "wildlife photography",
    "an animal photograph",
    "a bird or other animal",
];
const MACRO_PROMPTS: &[&str] = &[
    "a close-up plant photograph",
    "a flower or plant",
    "botanical photography",
];
const ABSTRACT_PROMPTS: &[&str] = &[
    "an abstract image",
    "shapes, patterns, and textures",
    "experimental art",
];

/// The complete scoring bank stays stable for compatible historical evidence.
/// Only `ACTIVE_TOPIC_IDS` take part in the production primary decision.
pub const TOPIC_LABELS: &[TopicLabelDefinition] = &[
    TopicLabelDefinition {
        id: "photo_portrait",
        display_name: "人像",
        prompts: PORTRAIT_PROMPTS,
        threshold: 0.22,
    },
    TopicLabelDefinition {
        id: "photo_landscape",
        display_name: "风光",
        prompts: LANDSCAPE_PROMPTS,
        threshold: 0.18,
    },
    TopicLabelDefinition {
        id: "photo_architecture",
        display_name: "建筑",
        prompts: ARCHITECTURE_PROMPTS,
        threshold: 0.19,
    },
    TopicLabelDefinition {
        id: "photo_still_life",
        display_name: "静物特写",
        prompts: STILL_LIFE_PROMPTS,
        threshold: 0.21,
    },
    TopicLabelDefinition {
        id: "photo_wildlife",
        display_name: "动物",
        prompts: WILDLIFE_PROMPTS,
        threshold: 0.22,
    },
    TopicLabelDefinition {
        id: "photo_macro",
        display_name: "植物",
        prompts: MACRO_PROMPTS,
        threshold: 0.22,
    },
    TopicLabelDefinition {
        id: "photo_abstract",
        display_name: "抽象艺术",
        prompts: ABSTRACT_PROMPTS,
        threshold: 0.21,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PromptSpec {
    pub label_index: usize,
    pub prompt: &'static str,
}

pub fn prompt_specs() -> Vec<PromptSpec> {
    TOPIC_LABELS
        .iter()
        .enumerate()
        .flat_map(|(label_index, label)| {
            label.prompts.iter().map(move |prompt| PromptSpec {
                label_index,
                prompt,
            })
        })
        .collect()
}

pub fn aggregate_prompt_scores(prompt_scores: &[f32], prompt_label_indexes: &[usize]) -> Vec<f32> {
    let mut sums = vec![0.0_f32; TOPIC_LABELS.len()];
    let mut counts = vec![0_u32; TOPIC_LABELS.len()];
    for (score, label_index) in prompt_scores.iter().zip(prompt_label_indexes) {
        if let Some(sum) = sums.get_mut(*label_index) {
            *sum += *score;
        }
        if let Some(count) = counts.get_mut(*label_index) {
            *count += 1;
        }
    }
    sums.into_iter()
        .zip(counts)
        .map(
            |(sum, count)| {
                if count == 0 { 0.0 } else { sum / count as f32 }
            },
        )
        .collect()
}

pub fn select_primary(scores: &[f32]) -> Option<(usize, f32)> {
    let mut ranked = scores
        .iter()
        .enumerate()
        .filter_map(|(index, score)| TOPIC_LABELS.get(index).map(|label| (index, *score, label)))
        .collect::<Vec<_>>();
    ranked.sort_by(|left, right| right.1.total_cmp(&left.1).then(left.0.cmp(&right.0)));
    let (top_index, top_score, top_label) = ranked.first().copied()?;
    let second_score = ranked.get(1).map(|(_, score, _)| *score).unwrap_or(0.0);
    (top_score >= top_label.threshold && top_score - second_score >= SCORE_MARGIN)
        .then_some((top_index, top_score))
}

pub fn label_index(label_id: &str) -> Option<usize> {
    TOPIC_LABELS.iter().position(|label| label.id == label_id)
}

pub fn is_active_topic_id(label_id: &str) -> bool {
    ACTIVE_TOPIC_IDS.contains(&label_id)
}

pub fn active_topic_labels() -> impl Iterator<Item = &'static TopicLabelDefinition> {
    ACTIVE_TOPIC_IDS
        .iter()
        .filter_map(|id| TOPIC_LABELS.iter().find(|label| label.id == *id))
}

/// Select a single production topic from the active four while retaining the
/// original seven-topic score bank for inference and historical projection.
pub fn select_active_primary(scores: &[f32]) -> Option<(usize, f32)> {
    let mut ranked = scores
        .iter()
        .enumerate()
        .filter_map(|(index, score)| {
            TOPIC_LABELS
                .get(index)
                .filter(|label| is_active_topic_id(label.id))
                .map(|label| (index, *score, label))
        })
        .collect::<Vec<_>>();
    ranked.sort_by(|left, right| right.1.total_cmp(&left.1).then(left.0.cmp(&right.0)));
    let (top_index, top_score, top_label) = ranked.first().copied()?;
    let second_score = ranked.get(1).map(|(_, score, _)| *score).unwrap_or(0.0);
    (top_score >= top_label.threshold && top_score - second_score >= SCORE_MARGIN)
        .then_some((top_index, top_score))
}

pub fn portrait_gate_allows(subject_score: f32, crop_topic_score: f32, crop_margin: f32) -> bool {
    subject_score.is_finite()
        && crop_topic_score.is_finite()
        && crop_margin.is_finite()
        && subject_score >= PORTRAIT_SUBJECT_SCORE_THRESHOLD
        && crop_topic_score >= TOPIC_LABELS[label_index("photo_portrait").unwrap()].threshold
        && crop_margin >= SCORE_MARGIN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topic_ids_are_unique_and_have_prompt_ensembles() {
        let mut ids = TOPIC_LABELS
            .iter()
            .map(|label| label.id)
            .collect::<Vec<_>>();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), TOPIC_LABELS.len());
        assert!(TOPIC_LABELS.iter().all(|label| label.prompts.len() >= 3));
        assert_eq!(prompt_specs().len(), TOPIC_LABELS.len() * 3);
        assert_eq!(
            TOPIC_LABELS
                .iter()
                .find(|label| label.id == "photo_architecture")
                .unwrap()
                .display_name,
            "建筑"
        );
        assert_eq!(
            TOPIC_LABELS
                .iter()
                .map(|label| label.id)
                .collect::<Vec<_>>(),
            vec![
                "photo_portrait",
                "photo_landscape",
                "photo_architecture",
                "photo_still_life",
                "photo_wildlife",
                "photo_macro",
                "photo_abstract",
            ]
        );
        assert_eq!(
            TOPIC_LABELS
                .iter()
                .find(|label| label.id == "photo_landscape")
                .unwrap()
                .display_name,
            "风光"
        );
        assert_eq!(
            TOPIC_LABELS
                .iter()
                .find(|label| label.id == "photo_still_life")
                .unwrap()
                .display_name,
            "静物特写"
        );
        assert!(
            !TOPIC_LABELS
                .iter()
                .any(|label| label.id == "photo_documentary")
        );
        assert!(!TOPIC_LABELS.iter().any(|label| label.id == "photo_food"));
        assert!(
            !TOPIC_LABELS
                .iter()
                .any(|label| label.id == "photo_activity")
        );
        assert!(
            !TOPIC_LABELS
                .iter()
                .any(|label| label.id == "photo_document")
        );
    }

    #[test]
    fn seven_topic_scoring_bank_keeps_existing_thresholds_and_active_four() {
        let thresholds = TOPIC_LABELS
            .iter()
            .map(|label| (label.id, label.threshold))
            .collect::<Vec<_>>();

        assert_eq!(
            thresholds,
            vec![
                ("photo_portrait", 0.22),
                ("photo_landscape", 0.18),
                ("photo_architecture", 0.19),
                ("photo_still_life", 0.21),
                ("photo_wildlife", 0.22),
                ("photo_macro", 0.22),
                ("photo_abstract", 0.21),
            ]
        );
        assert_eq!(SCORE_MARGIN, 0.035);
        assert_eq!(
            active_topic_labels()
                .map(|label| label.id)
                .collect::<Vec<_>>(),
            vec![
                "photo_portrait",
                "photo_landscape",
                "photo_wildlife",
                "photo_still_life",
            ]
        );
        assert_eq!(label_index("photo_architecture"), Some(2));
        assert_eq!(label_index("photo_macro"), Some(5));
        assert_eq!(label_index("photo_abstract"), Some(6));
        assert_eq!(prompt_specs().len(), 21);
    }

    #[test]
    fn active_primary_ignores_retired_scores_and_keeps_threshold_and_margin() {
        let mut scores = vec![0.01; TOPIC_LABELS.len()];
        scores[label_index("photo_landscape").unwrap()] = 0.30;
        scores[label_index("photo_architecture").unwrap()] = 0.95;
        assert_eq!(
            select_active_primary(&scores),
            Some((label_index("photo_landscape").unwrap(), 0.30))
        );

        scores[label_index("photo_landscape").unwrap()] = 0.17;
        assert_eq!(select_active_primary(&scores), None);

        scores[label_index("photo_landscape").unwrap()] = 0.30;
        scores[label_index("photo_portrait").unwrap()] = 0.28;
        assert_eq!(select_active_primary(&scores), None);
    }

    #[test]
    fn portrait_gate_requires_detection_crop_score_and_margin() {
        assert!(portrait_gate_allows(0.80, 0.30, 0.08));
        assert!(!portrait_gate_allows(0.54, 0.30, 0.08));
        assert!(!portrait_gate_allows(0.80, 0.21, 0.08));
        assert!(!portrait_gate_allows(0.80, 0.30, 0.034));
    }

    #[test]
    fn prompt_scores_are_averaged_per_topic() {
        let specs = prompt_specs();
        let mut scores = vec![0.0; specs.len()];
        let portrait_count = specs.iter().filter(|spec| spec.label_index == 0).count();
        for (score, spec) in scores.iter_mut().zip(specs) {
            if spec.label_index == 0 {
                *score = 0.30;
            }
        }
        let label_indexes = prompt_specs()
            .iter()
            .map(|spec| spec.label_index)
            .collect::<Vec<_>>();
        let aggregated = aggregate_prompt_scores(&scores, &label_indexes);
        assert_eq!(aggregated[0], 0.30);
        assert_eq!(portrait_count, TOPIC_LABELS[0].prompts.len());
    }

    #[test]
    fn portrait_prompts_describe_photography_not_a_generic_person() {
        let portrait_prompts = TOPIC_LABELS
            .iter()
            .find(|label| label.id == "photo_portrait")
            .expect("portrait topic")
            .prompts;

        assert!(
            portrait_prompts
                .iter()
                .all(|prompt| prompt != &"a person" && prompt != &"people")
        );
        assert!(
            portrait_prompts
                .iter()
                .any(|prompt| prompt.contains("portrait photograph"))
        );
        assert!(
            portrait_prompts
                .iter()
                .any(|prompt| prompt.contains("headshot"))
        );
    }

    #[test]
    fn selection_requires_threshold_and_margin() {
        let portrait = label_index("photo_portrait").unwrap();
        let landscape = label_index("photo_landscape").unwrap();
        let mut scores = vec![0.0; TOPIC_LABELS.len()];
        scores[portrait] = 0.30;
        scores[landscape] = 0.20;
        assert_eq!(select_primary(&scores), Some((portrait, 0.30)));

        scores[landscape] = 0.28;
        assert_eq!(select_primary(&scores), None);

        scores[landscape] = 0.01;
        scores[portrait] = 0.10;
        assert_eq!(select_primary(&scores), None);
    }
}

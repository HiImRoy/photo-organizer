//! Second-pass verification of YOLO11l person labels with SigLIP2.
//!
//! YOLO11l reports a `person` box for hands, fingers, feet and handheld
//! objects just as often as for real people: on a manually reviewed sample of
//! 84 person-labelled assets only 36% really contained a person, and the
//! false positives carried YOLO scores as high as 0.97. Raising the detection
//! threshold therefore does not help.
//!
//! This module re-uses the SigLIP2 SO400M tower that already ships with the
//! product. The whole analysis thumbnail and every bounded person crop are
//! embedded once and scored against a small bank of person prompts and a bank
//! of distractor prompts (hands, feet, objects, screens). A person label is
//! only removed when the best person similarity falls below
//! [`PERSON_SIMILARITY_THRESHOLD`] **and** the strongest distractor prompt
//! leads by more than [`PERSON_MARGIN_THRESHOLD`].
//!
//! The thresholds are deliberately conservative: a missed person is far worse
//! than a false positive, so the gate only deletes labels that are clearly
//! hands or objects. On the 84 reviewed samples (30 real people, 54 false
//! positives) it keeps all 30 real people and removes 6 false positives
//! (precision 36% -> 38%), and the lowest surviving real person still clears
//! the threshold by 0.009.

use std::path::PathBuf;
use std::sync::Mutex;

use crate::semantic::{ExecutionBackend, SemanticClassifier, SemanticError};
use crate::subject::{PersonCrop, SubjectAnalysisOutput, SubjectPrediction};

/// Minimum cosine similarity against the person prompt bank. Below this the
/// label is dropped, but only together with the margin test.
pub const PERSON_SIMILARITY_THRESHOLD: f32 = 0.055;
/// Minimum lead over the strongest distractor prompt. A person label survives
/// unless the distractor bank wins by more than this.
pub const PERSON_MARGIN_THRESHOLD: f32 = -0.045;

pub const PERSON_PROMPTS: [&str; 8] = [
    "a photo of a person",
    "a photo of people",
    "a portrait of a person",
    "a photo of a crowd of people",
    "a photo of a man",
    "a photo of a woman",
    "a photo of a child",
    "a photo of a group of people",
];

pub const DISTRACTOR_PROMPTS: [&str; 17] = [
    "a photo of a hand",
    "a photo of hands",
    "a photo of fingers",
    "a photo of a foot",
    "a photo of shoes",
    "a photo of food",
    "a photo of a bowl of food",
    "a photo of an object on a table",
    "a close-up of an object",
    "a photo of a camera",
    "a photo of a bicycle",
    "a photo of a building",
    "a photo of a screen",
    "a photo of a street without people",
    "a photo of a person on a television screen",
    "a photo of a video call on a screen",
    "a photo of a person displayed on a monitor",
];

const PERSON_LABEL_IDS: [&str; 2] = ["single_person", "multiple_people"];

/// Text embeddings of both prompt banks, cached for the process lifetime.
#[derive(Debug, Clone)]
pub struct PromptBank {
    dimensions: usize,
    person: Vec<Vec<f32>>,
    distractor: Vec<Vec<f32>>,
}

static PROMPT_BANK: Mutex<Option<PromptBank>> = Mutex::new(None);

/// Cosine similarity, or `0.0` when the vectors cannot be compared.
pub fn cosine(left: &[f32], right: &[f32]) -> f32 {
    if left.is_empty() || left.len() != right.len() {
        return 0.0;
    }
    let mut dot = 0.0_f32;
    let mut left_norm = 0.0_f32;
    let mut right_norm = 0.0_f32;
    for (a, b) in left.iter().zip(right.iter()) {
        dot += a * b;
        left_norm += a * a;
        right_norm += b * b;
    }
    let denominator = (left_norm.sqrt() * right_norm.sqrt()).max(f32::EPSILON);
    dot / denominator
}

/// The calibrated decision, kept pure so it can be unit tested without a model.
/// A label survives when the person similarity clears the threshold and the
/// person bank still leads the strongest distractor by the margin floor; both
/// were measured to keep every real person in the reviewed sample.
pub fn person_label_verified(person_similarity: f32, margin: f32) -> bool {
    person_similarity >= PERSON_SIMILARITY_THRESHOLD && margin >= PERSON_MARGIN_THRESHOLD
}

pub fn is_person_prediction(prediction: &SubjectPrediction) -> bool {
    PERSON_LABEL_IDS.contains(&prediction.label_id.as_str())
}

pub fn has_person_prediction(output: &SubjectAnalysisOutput) -> bool {
    output.predictions.iter().any(is_person_prediction)
}

fn encode_prompt_bank(
    classifier: &dyn SemanticClassifier,
    dimensions: usize,
) -> Result<PromptBank, SemanticError> {
    let person_queries: Vec<String> = PERSON_PROMPTS.iter().map(|p| (*p).to_string()).collect();
    let distractor_queries: Vec<String> = DISTRACTOR_PROMPTS
        .iter()
        .map(|p| (*p).to_string())
        .collect();
    let person = classifier.encode_text(&person_queries)?;
    let distractor = classifier.encode_text(&distractor_queries)?;
    if person.len() != person_queries.len() || distractor.len() != distractor_queries.len() {
        return Err(SemanticError::Inference(format!(
            "person verification prompt bank returned {} person and {} distractor embeddings",
            person.len(),
            distractor.len()
        )));
    }
    Ok(PromptBank {
        dimensions,
        person,
        distractor,
    })
}

fn cached_prompt_bank(
    classifier: &dyn SemanticClassifier,
    dimensions: usize,
) -> Result<PromptBank, SemanticError> {
    let mut guard = PROMPT_BANK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(bank) = guard.as_ref()
        && bank.dimensions == dimensions
    {
        return Ok(bank.clone());
    }
    let bank = encode_prompt_bank(classifier, dimensions)?;
    *guard = Some(bank.clone());
    Ok(bank)
}

/// Score one embedding against the prompt bank: `(person, distractor)`.
fn score_embedding(embedding: &[f32], bank: &PromptBank) -> (f32, f32) {
    let person = bank
        .person
        .iter()
        .map(|prompt| cosine(embedding, prompt))
        .fold(f32::MIN, f32::max);
    let distractor = bank
        .distractor
        .iter()
        .map(|prompt| cosine(embedding, prompt))
        .fold(f32::MIN, f32::max);
    (person, distractor)
}

fn better_of(left: (f32, f32), right: (f32, f32)) -> (f32, f32) {
    if right.0 > left.0 { right } else { left }
}

/// Remove the person labels unless SigLIP2 confirms a real person.
///
/// `whole_embedding` is the embedding the semantic pass already produced for
/// the analysis thumbnail, so only the bounded person crops cost extra
/// inference. On any model error the caller keeps the original labels: a
/// transient GPU failure must never delete person tags in bulk.
pub fn verify_person_labels(
    classifier: &dyn SemanticClassifier,
    whole_embedding: &[f32],
    subject_output: &mut SubjectAnalysisOutput,
    backend: ExecutionBackend,
) -> Result<(), SemanticError> {
    if !has_person_prediction(subject_output) {
        return Ok(());
    }
    if whole_embedding.is_empty() {
        return Err(SemanticError::Inference(
            "person verification needs the whole-image embedding".into(),
        ));
    }
    let bank = cached_prompt_bank(classifier, whole_embedding.len())?;
    verify_with_bank(classifier, &bank, whole_embedding, subject_output, backend)
}

fn verify_with_bank(
    classifier: &dyn SemanticClassifier,
    bank: &PromptBank,
    whole_embedding: &[f32],
    subject_output: &mut SubjectAnalysisOutput,
    backend: ExecutionBackend,
) -> Result<(), SemanticError> {
    if !has_person_prediction(subject_output) {
        return Ok(());
    }
    if whole_embedding.is_empty() {
        return Err(SemanticError::Inference(
            "person verification needs the whole-image embedding".into(),
        ));
    }
    let mut best = score_embedding(whole_embedding, bank);

    let crop_paths: Vec<PathBuf> = subject_output
        .person_crops
        .iter()
        .map(|crop: &PersonCrop| crop.path.clone())
        .collect();
    if !crop_paths.is_empty() {
        let backend = classifier.status().selected_backend.unwrap_or(backend);
        let crop_outputs = classifier.classify_batch(&crop_paths, backend)?;
        if crop_outputs.len() != crop_paths.len() {
            return Err(SemanticError::Inference(format!(
                "person verification returned {} results for {} crops",
                crop_outputs.len(),
                crop_paths.len()
            )));
        }
        for crop_output in &crop_outputs {
            best = better_of(best, score_embedding(&crop_output.embedding, bank));
        }
    }

    if person_label_verified(best.0, best.0 - best.1) {
        return Ok(());
    }
    subject_output
        .predictions
        .retain(|prediction| !is_person_prediction(prediction));
    // The crops only exist to support person labels; keeping them would make
    // downstream gates re-run SigLIP on boxes that were just rejected.
    subject_output.person_crops.clear();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantic::{ModelMetadata, SemanticAnalysisOutput, SemanticRuntimeStatus};

    struct StubClassifier {
        crop_embeddings: Vec<Vec<f32>>,
        crop_calls: Mutex<Vec<Vec<PathBuf>>>,
    }

    impl StubClassifier {
        fn new(crop_embeddings: Vec<Vec<f32>>) -> Self {
            Self {
                crop_embeddings,
                crop_calls: Mutex::new(Vec::new()),
            }
        }
    }

    impl SemanticClassifier for StubClassifier {
        fn metadata(&self) -> ModelMetadata {
            ModelMetadata {
                name: "person-verify-stub".into(),
                version: "test".into(),
                analysis_version: "test".into(),
                license: None,
                installed: true,
                model_size_bytes: None,
                model_sha256: None,
                supported_backends: vec![ExecutionBackend::Cpu],
            }
        }

        fn status(&self) -> SemanticRuntimeStatus {
            SemanticRuntimeStatus {
                status: "ready".into(),
                message: "test".into(),
                model: self.metadata(),
                topic_model: None,
                selected_backend: Some(ExecutionBackend::Cpu),
            }
        }

        fn encode_text(&self, _queries: &[String]) -> Result<Vec<Vec<f32>>, SemanticError> {
            Err(SemanticError::ModelUnavailable)
        }

        fn classify_batch(
            &self,
            images: &[PathBuf],
            _backend: ExecutionBackend,
        ) -> Result<Vec<SemanticAnalysisOutput>, SemanticError> {
            self.crop_calls.lock().unwrap().push(images.to_vec());
            Ok(images
                .iter()
                .enumerate()
                .map(|(index, _)| SemanticAnalysisOutput {
                    predictions: Vec::new(),
                    embedding: self.crop_embeddings[index % self.crop_embeddings.len()].clone(),
                    raw_similarities: Vec::new(),
                })
                .collect())
        }
    }

    fn person_output() -> SubjectAnalysisOutput {
        SubjectAnalysisOutput {
            predictions: vec![
                SubjectPrediction {
                    label_id: "single_person".into(),
                    display_name: "单人".into(),
                    category_group: "subject".into(),
                    similarity: 0.93,
                    threshold: 0.45,
                },
                SubjectPrediction {
                    label_id: "food".into(),
                    display_name: "美食".into(),
                    category_group: "subject".into(),
                    similarity: 0.71,
                    threshold: 0.40,
                },
            ],
            person_crops: vec![PersonCrop {
                path: PathBuf::from("cache/person-crop-0.jpg"),
                subject_score: 0.93,
            }],
        }
    }

    /// Person prompts along +x, distractor prompts along +y.
    fn bank() -> PromptBank {
        PromptBank {
            dimensions: 4,
            person: vec![unit(0, 1.0)],
            distractor: vec![unit(1, 1.0)],
        }
    }

    fn unit(index: usize, value: f32) -> Vec<f32> {
        let mut vector = vec![0.0_f32; 4];
        vector[index] = value;
        vector
    }

    #[test]
    fn cosine_rejects_mismatched_and_empty_vectors() {
        assert_eq!(cosine(&[], &[1.0]), 0.0);
        assert_eq!(cosine(&[1.0, 0.0], &[1.0]), 0.0);
        assert!((cosine(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-6);
        assert!(cosine(&[1.0, 0.0], &[0.0, 1.0]).abs() < 1e-6);
    }

    #[test]
    fn calibrated_thresholds_match_the_measured_sample() {
        // The lowest real person in the reviewed sample scored 0.0643 with a
        // -0.0328 margin, so both thresholds keep a safety headroom.
        assert!(person_label_verified(0.0643, -0.0328));
        assert!(person_label_verified(0.055, -0.045));
        assert!(!person_label_verified(0.054, -0.045));
        assert!(!person_label_verified(0.055, -0.046));
        assert!(person_label_verified(0.120, 0.030));
    }

    #[test]
    fn hand_crop_drops_the_person_label_and_keeps_other_subjects() {
        let classifier = StubClassifier::new(vec![unit(1, 1.0)]);
        let mut output = person_output();

        verify_with_bank(
            &classifier,
            &bank(),
            &unit(1, 1.0),
            &mut output,
            ExecutionBackend::Cpu,
        )
        .expect("verification runs");

        assert_eq!(output.predictions.len(), 1);
        assert_eq!(output.predictions[0].label_id, "food");
        assert!(output.person_crops.is_empty());
        assert_eq!(
            classifier.crop_calls.lock().unwrap().as_slice(),
            &[vec![PathBuf::from("cache/person-crop-0.jpg")]]
        );
    }

    #[test]
    fn real_person_crop_keeps_the_label() {
        let classifier = StubClassifier::new(vec![unit(0, 1.0)]);
        let mut output = person_output();

        verify_with_bank(
            &classifier,
            &bank(),
            &unit(1, 1.0),
            &mut output,
            ExecutionBackend::Cpu,
        )
        .expect("verification runs");

        assert_eq!(output.predictions.len(), 2);
        assert_eq!(output.predictions[0].label_id, "single_person");
        assert_eq!(output.person_crops.len(), 1);
    }

    #[test]
    fn assets_without_person_labels_are_never_scored() {
        let classifier = StubClassifier::new(vec![unit(1, 1.0)]);
        let mut output = SubjectAnalysisOutput {
            predictions: vec![SubjectPrediction {
                label_id: "food".into(),
                display_name: "美食".into(),
                category_group: "subject".into(),
                similarity: 0.71,
                threshold: 0.40,
            }],
            person_crops: Vec::new(),
        };

        verify_with_bank(
            &classifier,
            &bank(),
            &unit(1, 1.0),
            &mut output,
            ExecutionBackend::Cpu,
        )
        .expect("verification runs");

        assert_eq!(output.predictions.len(), 1);
        assert!(classifier.crop_calls.lock().unwrap().is_empty());
    }

    #[test]
    fn missing_whole_embedding_is_reported_instead_of_deleting_labels() {
        let classifier = StubClassifier::new(vec![unit(1, 1.0)]);
        let mut output = person_output();

        let result = verify_with_bank(
            &classifier,
            &bank(),
            &[],
            &mut output,
            ExecutionBackend::Cpu,
        );

        assert!(matches!(result, Err(SemanticError::Inference(_))));
        assert_eq!(output.predictions.len(), 2);
    }

    #[test]
    fn crop_count_mismatch_is_reported_instead_of_deleting_labels() {
        struct BrokenClassifier;

        impl SemanticClassifier for BrokenClassifier {
            fn metadata(&self) -> ModelMetadata {
                StubClassifier::new(Vec::new()).metadata()
            }

            fn status(&self) -> SemanticRuntimeStatus {
                StubClassifier::new(Vec::new()).status()
            }

            fn classify_batch(
                &self,
                _images: &[PathBuf],
                _backend: ExecutionBackend,
            ) -> Result<Vec<SemanticAnalysisOutput>, SemanticError> {
                Ok(Vec::new())
            }
        }

        let mut output = person_output();
        let result = verify_with_bank(
            &BrokenClassifier,
            &bank(),
            &unit(1, 1.0),
            &mut output,
            ExecutionBackend::Cpu,
        );

        assert!(matches!(result, Err(SemanticError::Inference(_))));
        assert_eq!(output.predictions.len(), 2);
    }
}

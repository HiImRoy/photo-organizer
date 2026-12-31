use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::{OpenOptions, create_dir_all};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

use chrono::Utc;
use clap::{Parser, ValueEnum};
use photo_organizer_lib::semantic::{
    ExecutionBackend, ModelMetadata, OpenVocabularyClipClassifier, SIGLIP2_ANALYSIS_VERSION,
    SIGLIP2_MODEL_NAME, SIGLIP2_MODEL_SHA256, SIGLIP2_MODEL_VERSION, SIGLIP2_TOKENIZER_SHA256,
    SemanticClassifier, SemanticSimilarity, Siglip2PromptDiagnosticScore, TopicModelKind,
    semantic_catalog,
};
use photo_organizer_lib::topics::TOPIC_LABELS;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Parser)]
#[command(
    name = "semantic-evaluate",
    about = "Evaluate a bundled topic model against an explicit, locally licensed photography set",
    long_about = "Reads only the supplied evaluation directory. Each top-level folder is a stable topic label ID or a '+'-joined set with optional context/subject labels. Reports are created outside the dataset and never overwrite an existing file. The explicit --diagnostic-prompt-bank mode is a fixed, non-production execution path for the frozen 0095 A/B/C prompt comparison only; it requires the pinned 0094 input/split and 0095 fold/protocol manifests, SigLIP 2 Base INT8, CPU, and batch size 4. It does not change production prompts or thresholds and is not a general prompt-bank interface."
)]
struct Arguments {
    #[arg(long, default_value = "evaluation-data", value_name = "DIR")]
    data: PathBuf,

    #[arg(
        long,
        default_value = "benchmark-output/photo-evaluation.json",
        value_name = "REPORT.json"
    )]
    output: PathBuf,

    #[arg(long, default_value = "siglip2-base", value_name = "MODEL")]
    model: String,

    #[arg(long, value_name = "DIR")]
    model_dir: Option<PathBuf>,

    #[arg(long, value_name = "onnxruntime.dll")]
    runtime: Option<PathBuf>,

    #[arg(long, value_enum, default_value_t = BackendArgument::Cpu)]
    backend: BackendArgument,

    #[arg(long, default_value_t = 4)]
    batch_size: usize,

    #[arg(long, default_value_t = false)]
    calibrate: bool,

    #[arg(long, default_value_t = 0.85)]
    target_precision: f64,

    #[arg(long, default_value_t = 8)]
    minimum_samples_per_class: usize,

    #[arg(long, value_name = "JSON")]
    diagnostic_prompt_bank: Option<PathBuf>,

    #[arg(long, value_name = "A|B|C", requires = "diagnostic_prompt_bank")]
    diagnostic_bank_id: Option<String>,

    #[arg(long, value_name = "JSON")]
    diagnostic_samples: Option<PathBuf>,

    #[arg(long, value_name = "JSON")]
    diagnostic_fold_manifest: Option<PathBuf>,

    #[arg(long, value_name = "JSON")]
    diagnostic_protocol: Option<PathBuf>,

    #[arg(long, value_name = "JSON")]
    diagnostic_source_input_manifest: Option<PathBuf>,

    #[arg(long, value_name = "JSON")]
    diagnostic_source_split_manifest: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum BackendArgument {
    Auto,
    Cpu,
    Directml,
}

impl From<BackendArgument> for ExecutionBackend {
    fn from(value: BackendArgument) -> Self {
        match value {
            BackendArgument::Auto => Self::Auto,
            BackendArgument::Cpu => Self::Cpu,
            BackendArgument::Directml => Self::DirectMl,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct EvaluationInput {
    path: PathBuf,
    expected_labels: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PromptBankDocument {
    schema_version: u32,
    run_id: String,
    status: String,
    label_order: Vec<String>,
    banks: Vec<PromptBank>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PromptBank {
    bank_id: String,
    display_name: String,
    prompts: Vec<PromptBankPrompt>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct PromptBankPrompt {
    prompt_id: String,
    label_id: String,
    ordinal: u8,
    text: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DiagnosticSampleManifest {
    schema_version: u32,
    run_id: String,
    split: String,
    fold_seed: u64,
    source_run_id: String,
    source_input_manifest_sha256: String,
    source_split_manifest_sha256: String,
    protocol_sha256: String,
    fold_manifest_sha256: Option<String>,
    samples: Vec<DiagnosticSampleInput>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceInputManifest {
    run_id: String,
    sample_count: usize,
    samples: Vec<SourceInputSample>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceInputSample {
    id: String,
    group_id: String,
    expected_labels: Vec<String>,
    relative_image_path: String,
    sha256: String,
    unknown: bool,
    #[serde(rename = "width_px")]
    width_px: u32,
    #[serde(rename = "height_px")]
    height_px: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceSplitManifest {
    run_id: String,
    sample_count: usize,
    fit_sample_count: usize,
    holdout_sample_count: usize,
    input_manifest_sha256: String,
    split_seed: u64,
    fit_ids: Vec<String>,
    holdout_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PromptFoldManifest {
    run_id: String,
    status: String,
    seed: u64,
    fold_count: usize,
    source_split: PromptFoldSourceSplit,
    fit_sample_count: usize,
    fit_group_count: usize,
    samples: Vec<PromptFoldAssignment>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PromptFoldSourceSplit {
    sha256: String,
    source_fit_sample_count: usize,
    source_holdout_sample_count: usize,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PromptFoldAssignment {
    sample_id: String,
    group_id: String,
    fold_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DiagnosticSampleInput {
    sample_id: String,
    group_id: String,
    fold_id: Option<String>,
    expected_labels: Vec<String>,
    unknown: bool,
    relative_thumbnail_path: String,
    thumbnail_sha256: String,
    width_px: u32,
    height_px: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PromptDiagnosticReport {
    schema_version: u32,
    run_id: String,
    status: String,
    bank_id: String,
    bank_display_name: String,
    split: String,
    fold_seed: u64,
    protocol_sha256: String,
    model_weight_sha256: String,
    tokenizer_sha256: String,
    preprocessor_config_sha256: String,
    /// SHA-256 of this fixed 0095 fit/holdout sample-index file.
    input_manifest_sha256: String,
    input_manifest_path: String,
    model: PromptDiagnosticModel,
    backend: ExecutionBackend,
    batch_size: usize,
    prompt_bank_sha256: String,
    sample_manifest_sha256: String,
    sample_order_sha256: String,
    source_run_id: String,
    /// SHA-256 of the original 0094 437-sample source input manifest.
    source_input_manifest_sha256: String,
    source_split_manifest_sha256: String,
    fold_manifest_sha256: Option<String>,
    preprocessing: PromptDiagnosticPreprocessing,
    quantized_batching_note: &'static str,
    production_prompt_token_ids_match: Option<bool>,
    prompts: Vec<PromptBankPrompt>,
    sample_count: usize,
    successful_count: usize,
    failure_count: usize,
    failures: Vec<PromptDiagnosticFailure>,
    model_load_ms: f64,
    inference_ms: f64,
    executable_sha256: String,
    implementation_sha256: BTreeMap<String, String>,
    samples: Vec<PromptDiagnosticSample>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PromptDiagnosticModel {
    metadata: ModelMetadata,
    tokenizer_sha256: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PromptDiagnosticPreprocessing {
    color_space: &'static str,
    max_owned_input_dimension_px: u32,
    model_image_size: [u32; 2],
    resize: &'static str,
    tensor_layout: &'static str,
    mean: [f32; 3],
    std: [f32; 3],
    preprocessor_config_sha256: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PromptDiagnosticSample {
    sample_id: String,
    group_id: String,
    fold_id: Option<String>,
    expected_labels: Vec<String>,
    unknown: bool,
    relative_thumbnail_path: String,
    thumbnail_sha256: String,
    prompt_scores: Vec<PromptDiagnosticScore>,
    latency_ms: f64,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PromptDiagnosticScore {
    prompt_id: String,
    label_id: String,
    ordinal: u8,
    text: String,
    logit: f32,
    sigmoid: f32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PromptDiagnosticFailure {
    sample_id: String,
    error: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct EvaluatedSample {
    path: String,
    expected_labels: Vec<String>,
    predicted_labels: Vec<String>,
    top1: Option<String>,
    top3: Vec<String>,
    raw_similarities: Vec<SemanticSimilarity>,
    latency_ms: f64,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ClassMetrics {
    label_id: String,
    display_name: String,
    image_count: usize,
    predicted_count: usize,
    true_positive_count: usize,
    precision: Option<f64>,
    recall: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ConfusionCount {
    expected_label: String,
    predicted_top1: String,
    count: usize,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ProcessStats {
    peak_memory_bytes: Option<u64>,
    cpu_seconds: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CalibrationLabel {
    label_id: String,
    display_name: String,
    sample_count: usize,
    positive_count: usize,
    current_threshold: f32,
    recommended_threshold: Option<f32>,
    accepted_count: usize,
    true_positive_count: usize,
    false_positive_count: usize,
    precision: Option<f64>,
    recall: Option<f64>,
    eligible: bool,
    status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CalibrationMarginSummary {
    margin: f32,
    accepted_count: usize,
    true_positive_count: usize,
    precision: Option<f64>,
    macro_recall: Option<f64>,
    coverage: Option<f64>,
    meets_target_precision: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CalibrationReport {
    status: String,
    score_semantics: String,
    target_precision: f64,
    minimum_samples_per_class: usize,
    evaluated_sample_count: usize,
    eligible_label_count: usize,
    recommended_margin: Option<f32>,
    labels: Vec<CalibrationLabel>,
    margin_sweep: Vec<CalibrationMarginSummary>,
    notes: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct EvaluationReport {
    schema_version: u32,
    generated_at: String,
    status: String,
    dataset_root: String,
    label_convention: String,
    model: ModelMetadata,
    backend: ExecutionBackend,
    sample_count: usize,
    successful_count: usize,
    failure_count: usize,
    class_counts: BTreeMap<String, usize>,
    top1_accuracy: Option<f64>,
    top3_accuracy: Option<f64>,
    multilabel_micro_precision: Option<f64>,
    multilabel_micro_recall: Option<f64>,
    multilabel_macro_precision: Option<f64>,
    multilabel_macro_recall: Option<f64>,
    unknown_ratio: Option<f64>,
    per_class: Vec<ClassMetrics>,
    confusion: Vec<ConfusionCount>,
    model_load_ms: f64,
    inference_ms: f64,
    end_to_end_ms: f64,
    peak_memory_bytes: Option<u64>,
    process_cpu_seconds: Option<f64>,
    average_cpu_core_percent: Option<f64>,
    calibration: Option<CalibrationReport>,
    samples: Vec<EvaluatedSample>,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("semantic-evaluate: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let arguments = Arguments::parse();
    if arguments.diagnostic_prompt_bank.is_some()
        || arguments.diagnostic_bank_id.is_some()
        || arguments.diagnostic_samples.is_some()
        || arguments.diagnostic_fold_manifest.is_some()
        || arguments.diagnostic_protocol.is_some()
        || arguments.diagnostic_source_input_manifest.is_some()
        || arguments.diagnostic_source_split_manifest.is_some()
    {
        return run_prompt_diagnostic(arguments);
    }
    if !arguments.data.is_dir() {
        return Err(format!(
            "--data must name a readable evaluation directory: {}",
            arguments.data.display()
        )
        .into());
    }
    let inputs = discover_evaluation_inputs(&arguments.data)?;
    if inputs.is_empty() {
        return Err("the evaluation directory contains no supported images".into());
    }
    if !(1..=1024).contains(&arguments.batch_size) {
        return Err("--batch-size must be between 1 and 1024".into());
    }
    if !(0.0..=1.0).contains(&arguments.target_precision) {
        return Err("--target-precision must be between 0 and 1".into());
    }
    if arguments.minimum_samples_per_class == 0 {
        return Err("--minimum-samples-per-class must be greater than 0".into());
    }

    let topic_model = TopicModelKind::parse(&arguments.model).ok_or_else(|| {
        format!(
            "unsupported --model '{}'; use siglip2-base or siglip2-so400m-patch14-384",
            arguments.model
        )
    })?;

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let model_dir = arguments.model_dir.unwrap_or_else(|| {
        manifest_dir
            .join("resources")
            .join("models")
            .join(match topic_model {
                TopicModelKind::Siglip2Base => "siglip2-base-patch16-224",
                TopicModelKind::Siglip2So400m14_384 => "siglip2-so400m-patch14-384",
                _ => unreachable!("only the bundled SigLIP 2 topic models are accepted"),
            })
    });
    let runtime = arguments.runtime.unwrap_or_else(|| {
        manifest_dir
            .join("resources")
            .join("runtime")
            .join("onnxruntime.dll")
    });
    let requested_backend: ExecutionBackend = arguments.backend.into();
    let process_start = collect_process_stats();
    let overall_start = Instant::now();
    let load_start = Instant::now();
    let classifier: Box<dyn SemanticClassifier> =
        Box::new(OpenVocabularyClipClassifier::load_with_backend(
            topic_model,
            &model_dir,
            &runtime,
            requested_backend,
        )?);
    let model_load_ms = load_start.elapsed().as_secs_f64() * 1000.0;
    let metadata = classifier.metadata();
    let backend = requested_backend;
    let actual_backend = classifier.status().selected_backend.unwrap_or(backend);

    let inference_start = Instant::now();
    let mut samples = Vec::with_capacity(inputs.len());
    for batch in inputs.chunks(arguments.batch_size) {
        let paths = batch
            .iter()
            .map(|input| input.path.clone())
            .collect::<Vec<_>>();
        let batch_start = Instant::now();
        let result = classifier.classify_batch(&paths, backend);
        let batch_latency_ms = batch_start.elapsed().as_secs_f64() * 1000.0;
        let per_sample_latency_ms = batch_latency_ms / batch.len() as f64;
        match result {
            Ok(outputs) if outputs.len() == batch.len() => {
                for (input, output) in batch.iter().zip(outputs) {
                    let relative_path = input
                        .path
                        .strip_prefix(&arguments.data)
                        .unwrap_or(&input.path)
                        .to_string_lossy()
                        .replace('\\', "/");
                    samples.push(evaluated_sample(
                        input,
                        relative_path,
                        per_sample_latency_ms,
                        output,
                    ));
                }
            }
            Ok(outputs) => {
                let error = format!(
                    "classifier returned {} outputs for {} inputs",
                    outputs.len(),
                    batch.len()
                );
                for input in batch {
                    let relative_path = input
                        .path
                        .strip_prefix(&arguments.data)
                        .unwrap_or(&input.path)
                        .to_string_lossy()
                        .replace('\\', "/");
                    samples.push(failed_sample(
                        input,
                        relative_path,
                        per_sample_latency_ms,
                        error.clone(),
                    ));
                }
            }
            Err(error) => {
                for input in batch {
                    let relative_path = input
                        .path
                        .strip_prefix(&arguments.data)
                        .unwrap_or(&input.path)
                        .to_string_lossy()
                        .replace('\\', "/");
                    samples.push(failed_sample(
                        input,
                        relative_path,
                        per_sample_latency_ms,
                        error.to_string(),
                    ));
                }
            }
        }
    }
    let inference_ms = inference_start.elapsed().as_secs_f64() * 1000.0;
    let end_to_end_ms = overall_start.elapsed().as_secs_f64() * 1000.0;
    let process_stats = process_stats_delta(process_start, collect_process_stats());
    let mut report = build_report(
        &arguments.data,
        metadata,
        actual_backend,
        samples,
        model_load_ms,
        inference_ms,
        end_to_end_ms,
        process_stats,
    );
    if arguments.calibrate {
        report.calibration = Some(build_calibration_report(
            &report.samples,
            arguments.target_precision,
            arguments.minimum_samples_per_class,
            score_semantics(topic_model),
        ));
    }
    write_report(&arguments.output, &report)?;
    println!("wrote {}", arguments.output.display());
    Ok(())
}

fn run_prompt_diagnostic(arguments: Arguments) -> Result<(), Box<dyn std::error::Error>> {
    let bank_path = arguments
        .diagnostic_prompt_bank
        .as_deref()
        .ok_or("--diagnostic-prompt-bank is required for prompt-bank diagnostics")?;
    let bank_id = arguments
        .diagnostic_bank_id
        .as_deref()
        .ok_or("--diagnostic-bank-id is required for prompt-bank diagnostics")?;
    let samples_path = arguments
        .diagnostic_samples
        .as_deref()
        .ok_or("--diagnostic-samples is required for prompt-bank diagnostics")?;
    let fold_manifest_path = arguments
        .diagnostic_fold_manifest
        .as_deref()
        .ok_or("--diagnostic-fold-manifest is required for prompt-bank diagnostics")?;
    let protocol_path = arguments
        .diagnostic_protocol
        .as_deref()
        .ok_or("--diagnostic-protocol is required for prompt-bank diagnostics")?;
    let source_input_manifest_path = arguments
        .diagnostic_source_input_manifest
        .as_deref()
        .ok_or("--diagnostic-source-input-manifest is required for the fixed 0095 diagnostic")?;
    let source_split_manifest_path = arguments
        .diagnostic_source_split_manifest
        .as_deref()
        .ok_or("--diagnostic-source-split-manifest is required for the fixed 0095 diagnostic")?;
    if arguments.calibrate {
        return Err("--calibrate cannot be combined with prompt-bank diagnostics".into());
    }
    if !matches!(arguments.backend, BackendArgument::Cpu) {
        return Err("prompt-bank diagnostics require --backend cpu".into());
    }
    if arguments.batch_size != 4 {
        return Err("prompt-bank diagnostics require the frozen --batch-size 4".into());
    }
    if arguments.model_dir.is_some() || arguments.runtime.is_some() {
        return Err("prompt-bank diagnostics require the bundled model and runtime".into());
    }
    if TopicModelKind::parse(&arguments.model) != Some(TopicModelKind::Siglip2Base) {
        return Err("prompt-bank diagnostics require --model siglip2-base".into());
    }
    if !arguments.data.is_dir() {
        return Err(format!(
            "--data must name the run2 owned-thumbnail directory: {}",
            arguments.data.display()
        )
        .into());
    }

    let bank_bytes = std::fs::read(bank_path)?;
    let bank_sha256 = sha256_bytes(&bank_bytes);
    if bank_sha256 != "817f0ca6349af1c65d8c1685cb6ed308646fe18fec32a1a0b4f0414a287cf569" {
        return Err("prompt-bank.json SHA-256 differs from the frozen 0095 prompt bank".into());
    }
    let bank_document: PromptBankDocument = serde_json::from_slice(&bank_bytes)?;
    validate_prompt_bank_document(&bank_document).map_err(diagnostic_input_error)?;
    let bank = bank_document
        .banks
        .iter()
        .find(|bank| bank.bank_id == bank_id)
        .ok_or_else(|| format!("unknown frozen prompt bank '{bank_id}'"))?;

    let sample_manifest_bytes = std::fs::read(samples_path)?;
    let sample_manifest_sha256 = sha256_bytes(&sample_manifest_bytes);
    let sample_manifest: DiagnosticSampleManifest = serde_json::from_slice(&sample_manifest_bytes)?;
    let fold_manifest_sha256 = sha256_file(fold_manifest_path)?;
    let protocol_sha256 = sha256_file(protocol_path)?;
    let source_input_manifest_bytes = std::fs::read(source_input_manifest_path)?;
    let source_input_manifest_sha256 = sha256_bytes(&source_input_manifest_bytes);
    let source_input_manifest: SourceInputManifest =
        serde_json::from_slice(&source_input_manifest_bytes)?;
    let source_split_manifest_bytes = std::fs::read(source_split_manifest_path)?;
    let source_split_manifest_sha256 = sha256_bytes(&source_split_manifest_bytes);
    let source_split_manifest: SourceSplitManifest =
        serde_json::from_slice(&source_split_manifest_bytes)?;
    let fold_manifest_bytes = std::fs::read(fold_manifest_path)?;
    let fold_manifest: PromptFoldManifest = serde_json::from_slice(&fold_manifest_bytes)?;
    if fold_manifest_sha256
        != sample_manifest
            .fold_manifest_sha256
            .clone()
            .unwrap_or_default()
        || protocol_sha256 != sample_manifest.protocol_sha256
    {
        return Err(
            "fold manifest or evaluation protocol SHA-256 differs from the frozen sample index"
                .into(),
        );
    }
    if source_input_manifest_sha256 != sample_manifest.source_input_manifest_sha256
        || source_split_manifest_sha256 != sample_manifest.source_split_manifest_sha256
    {
        return Err(
            "source input or split manifest SHA-256 differs from the frozen sample index".into(),
        );
    }
    let data_root = arguments.data.canonicalize()?;
    let sample_paths = validate_diagnostic_sample_manifest(
        &sample_manifest,
        &data_root,
        &source_input_manifest,
        &source_split_manifest,
        &fold_manifest,
    )
    .map_err(diagnostic_input_error)?;
    let sample_order_sha256 = sample_order_sha256(&sample_manifest.samples);

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let model_dir = manifest_dir
        .join("resources")
        .join("models")
        .join("siglip2-base-patch16-224");
    let runtime = manifest_dir
        .join("resources")
        .join("runtime")
        .join("onnxruntime.dll");
    let preprocessor_config_sha256 = sha256_file(&model_dir.join("preprocessor_config.json"))?;
    let load_start = Instant::now();
    let classifier = OpenVocabularyClipClassifier::load_with_backend(
        TopicModelKind::Siglip2Base,
        &model_dir,
        &runtime,
        ExecutionBackend::Cpu,
    )?;
    let model_load_ms = load_start.elapsed().as_secs_f64() * 1000.0;
    let metadata = classifier.metadata();
    if metadata.name != SIGLIP2_MODEL_NAME
        || metadata.version != SIGLIP2_MODEL_VERSION
        || metadata.analysis_version != SIGLIP2_ANALYSIS_VERSION
        || metadata.model_sha256.as_deref() != Some(SIGLIP2_MODEL_SHA256)
    {
        return Err("loaded model metadata does not match the frozen SigLIP 2 Base profile".into());
    }
    if classifier.status().selected_backend != Some(ExecutionBackend::Cpu) {
        return Err("loaded prompt diagnostic classifier did not select CPU".into());
    }

    let production_prompt_token_ids_match = if bank_id == "A" {
        let matches = classifier.diagnostic_siglip2_prompts_match_production(
            &bank
                .prompts
                .iter()
                .map(|prompt| prompt.text.clone())
                .collect::<Vec<_>>(),
        )?;
        if !matches {
            return Err(
                "frozen bank A token IDs differ from production SigLIP 2 Base prompts".into(),
            );
        }
        Some(matches)
    } else {
        None
    };

    let prompt_texts = bank
        .prompts
        .iter()
        .map(|prompt| prompt.text.clone())
        .collect::<Vec<_>>();
    let inference_start = Instant::now();
    let mut samples = Vec::with_capacity(sample_manifest.samples.len());
    for (batch_index, input_batch) in sample_manifest.samples.chunks(4).enumerate() {
        let start_index = batch_index * 4;
        let path_batch = &sample_paths[start_index..start_index + input_batch.len()];
        let batch_start = Instant::now();
        let result = classifier.diagnostic_siglip2_prompt_scores(path_batch, &prompt_texts);
        let batch_latency_ms = batch_start.elapsed().as_secs_f64() * 1000.0;
        let per_sample_latency_ms = batch_latency_ms / input_batch.len() as f64;
        match result {
            Ok(score_rows) if score_rows.len() == input_batch.len() => {
                for (input, row) in input_batch.iter().zip(score_rows) {
                    match prompt_diagnostic_sample(input, per_sample_latency_ms, &bank.prompts, row)
                    {
                        Ok(sample) => samples.push(sample),
                        Err(error) => samples.push(failed_prompt_diagnostic_sample(
                            input,
                            per_sample_latency_ms,
                            error,
                        )),
                    }
                }
            }
            Ok(score_rows) => {
                let error = format!(
                    "classifier returned {} rows for {} thumbnail inputs",
                    score_rows.len(),
                    input_batch.len()
                );
                for input in input_batch {
                    samples.push(failed_prompt_diagnostic_sample(
                        input,
                        per_sample_latency_ms,
                        error.clone(),
                    ));
                }
            }
            Err(error) => {
                for input in input_batch {
                    samples.push(failed_prompt_diagnostic_sample(
                        input,
                        per_sample_latency_ms,
                        error.to_string(),
                    ));
                }
            }
        }
    }
    let inference_ms = inference_start.elapsed().as_secs_f64() * 1000.0;
    let failures = samples
        .iter()
        .filter_map(|sample| {
            sample.error.as_ref().map(|error| PromptDiagnosticFailure {
                sample_id: sample.sample_id.clone(),
                error: error.clone(),
            })
        })
        .collect::<Vec<_>>();
    let successful_count = samples.len().saturating_sub(failures.len());
    let executable_sha256 = sha256_file(&std::env::current_exe()?)?;
    let implementation_sha256 = BTreeMap::from([
        (
            "src/bin/semantic-evaluate.rs".to_string(),
            sha256_file(&manifest_dir.join("src/bin/semantic-evaluate.rs"))?,
        ),
        (
            "src/semantic.rs".to_string(),
            sha256_file(&manifest_dir.join("src/semantic.rs"))?,
        ),
        (
            "src/topics.rs".to_string(),
            sha256_file(&manifest_dir.join("src/topics.rs"))?,
        ),
    ]);
    let report = PromptDiagnosticReport {
        schema_version: 1,
        run_id: sample_manifest.run_id.clone(),
        status: if failures.is_empty() {
            "completed"
        } else {
            "completed_with_errors"
        }
        .into(),
        bank_id: bank.bank_id.clone(),
        bank_display_name: bank.display_name.clone(),
        split: sample_manifest.split.clone(),
        fold_seed: sample_manifest.fold_seed,
        protocol_sha256: sample_manifest.protocol_sha256.clone(),
        model_weight_sha256: SIGLIP2_MODEL_SHA256.into(),
        tokenizer_sha256: SIGLIP2_TOKENIZER_SHA256.into(),
        preprocessor_config_sha256: preprocessor_config_sha256.clone(),
        input_manifest_sha256: sample_manifest_sha256.clone(),
        input_manifest_path: format!(
            "evaluation-data/prompt-comparison-2026-10-23-run1/inputs/{}-samples.json",
            sample_manifest.split
        ),
        model: PromptDiagnosticModel {
            metadata,
            tokenizer_sha256: SIGLIP2_TOKENIZER_SHA256,
        },
        backend: ExecutionBackend::Cpu,
        batch_size: 4,
        prompt_bank_sha256: bank_sha256,
        sample_manifest_sha256,
        sample_order_sha256,
        source_run_id: sample_manifest.source_run_id,
        source_input_manifest_sha256: sample_manifest.source_input_manifest_sha256,
        source_split_manifest_sha256: sample_manifest.source_split_manifest_sha256,
        fold_manifest_sha256: sample_manifest.fold_manifest_sha256,
        preprocessing: PromptDiagnosticPreprocessing {
            color_space: "RGB",
            max_owned_input_dimension_px: 640,
            model_image_size: [224, 224],
            resize: "image::imageops::FilterType::Triangle (linear-kernel Pillow BILINEAR-compatible approximation)",
            tensor_layout: "NCHW",
            mean: [0.5, 0.5, 0.5],
            std: [0.5, 0.5, 0.5],
            preprocessor_config_sha256,
        },
        quantized_batching_note: "Each prompt bank is run alone with the same ordered image batches of four. INT8 quantized inference may be sensitive to prompt/image batch composition; scores are comparable only under this frozen per-bank batching protocol.",
        production_prompt_token_ids_match,
        prompts: bank.prompts.clone(),
        sample_count: samples.len(),
        successful_count,
        failure_count: failures.len(),
        failures,
        model_load_ms,
        inference_ms,
        executable_sha256,
        implementation_sha256,
        samples,
    };
    write_prompt_diagnostic_report(&arguments.output, &report)?;
    println!(
        "completed fixed 0095 bank {} on {} samples: {} successful, {} failed; wrote {}",
        report.bank_id,
        report.sample_count,
        report.successful_count,
        report.failure_count,
        arguments.output.display()
    );
    if report.failure_count > 0 {
        return Err(format!(
            "prompt-bank inference finished with {} failed samples; failure details were saved",
            report.failure_count
        )
        .into());
    }
    Ok(())
}

fn validate_prompt_bank_document(document: &PromptBankDocument) -> Result<(), String> {
    const BANK_IDS: [&str; 3] = ["A", "B", "C"];
    if document.schema_version != 1
        || document.run_id != "prompt-comparison-2026-10-23-run1"
        || document.status != "frozen_before_scoring"
    {
        return Err("prompt bank must be the frozen schema-1 0095 document".into());
    }
    let expected_labels = TOPIC_LABELS
        .iter()
        .map(|label| label.id.to_string())
        .collect::<Vec<_>>();
    if document.label_order != expected_labels {
        return Err("prompt bank labelOrder differs from the frozen active topic order".into());
    }
    if document.banks.len() != BANK_IDS.len()
        || document
            .banks
            .iter()
            .zip(BANK_IDS)
            .any(|(bank, expected)| bank.bank_id != expected)
    {
        return Err("prompt bank must contain exactly A, B, and C in that order".into());
    }
    for bank in &document.banks {
        if bank.prompts.len() != expected_labels.len() * 3 {
            return Err(format!(
                "bank {} must contain exactly 21 prompts",
                bank.bank_id
            ));
        }
        for (index, prompt) in bank.prompts.iter().enumerate() {
            let label_index = index / 3;
            let ordinal = (index % 3 + 1) as u8;
            let label_id = &expected_labels[label_index];
            let expected_prompt_id =
                format!("{}.{}.{}", bank.bank_id, label_id, ordinal_string(ordinal));
            if prompt.prompt_id != expected_prompt_id
                || prompt.label_id != *label_id
                || prompt.ordinal != ordinal
                || prompt.text.trim().is_empty()
            {
                return Err(format!(
                    "bank {} prompt {} must follow the frozen 7x3 label/ordinal order and use non-empty text",
                    bank.bank_id,
                    index + 1
                ));
            }
        }
    }
    let production_prompts = TOPIC_LABELS
        .iter()
        .flat_map(|label| {
            label
                .prompts
                .iter()
                .map(|prompt| format!("This is a photo of {prompt}."))
        })
        .collect::<Vec<_>>();
    if document.banks[0]
        .prompts
        .iter()
        .map(|prompt| &prompt.text)
        .ne(production_prompts.iter())
    {
        return Err("bank A text must exactly match the current production prompt strings".into());
    }
    Ok(())
}

fn ordinal_string(ordinal: u8) -> String {
    format!("{ordinal:02}")
}

fn validate_diagnostic_sample_manifest(
    manifest: &DiagnosticSampleManifest,
    data_root: &Path,
    source_input: &SourceInputManifest,
    source_split: &SourceSplitManifest,
    fold_manifest: &PromptFoldManifest,
) -> Result<Vec<PathBuf>, String> {
    const RUN_ID: &str = "prompt-comparison-2026-10-23-run1";
    const SOURCE_RUN_ID: &str = "preprocess-calibration-2026-10-23-run2";
    const INPUT_SHA256: &str = "9eb756572762a7efd05b0fa440d994568493b6d74877b5ca2d08fcdcb0f0d85b";
    const SPLIT_SHA256: &str = "7c72638f418daf0160f2e76077520bf2a3e39114af1c0d516012e3de6a11f337";
    const FOLD_SHA256: &str = "7f73676f7c6949a63050d1e8cb1ec181f6c38c211c73c89d9b21aee1618489a7";
    const PROTOCOL_SHA256: &str =
        "622bcac9a95e17ace2b1b6a1cee122a878fe056ec1f39a9af6af865ee762d311";
    let (expected_split, expected_count) = match manifest.split.as_str() {
        "fit" => ("fit", 306),
        "holdout" => ("holdout", 131),
        _ => return Err("sample manifest split must be fit or holdout".into()),
    };
    if manifest.schema_version != 1
        || manifest.run_id != RUN_ID
        || manifest.fold_seed != 20261023095
        || manifest.source_run_id != SOURCE_RUN_ID
        || manifest.source_input_manifest_sha256 != INPUT_SHA256
        || manifest.source_split_manifest_sha256 != SPLIT_SHA256
        || manifest.protocol_sha256 != PROTOCOL_SHA256
        || manifest.fold_manifest_sha256.as_deref() != Some(FOLD_SHA256)
    {
        return Err(
            "sample manifest does not match the frozen 0094/0095 input and split hashes".into(),
        );
    }
    if source_input.run_id != SOURCE_RUN_ID
        || source_input.sample_count != 437
        || source_input.samples.len() != 437
        || source_split.run_id != SOURCE_RUN_ID
        || source_split.sample_count != 437
        || source_split.fit_sample_count != 306
        || source_split.holdout_sample_count != 131
        || source_split.input_manifest_sha256 != INPUT_SHA256
        || source_split.split_seed != 20261023094
    {
        return Err(
            "source manifests do not describe the frozen 437-sample 0094 run2 split".into(),
        );
    }
    if fold_manifest.run_id != RUN_ID
        || fold_manifest.status != "folds_frozen_before_scoring"
        || fold_manifest.seed != 20261023095
        || fold_manifest.fold_count != 3
        || fold_manifest.source_split.sha256 != SPLIT_SHA256
        || fold_manifest.source_split.source_fit_sample_count != 306
        || fold_manifest.source_split.source_holdout_sample_count != 131
        || fold_manifest.fit_sample_count != 306
        || fold_manifest.fit_group_count != 306
    {
        return Err(
            "fold manifest metadata differs from the frozen 0095 three-fold protocol".into(),
        );
    }

    let source_by_id = source_input
        .samples
        .iter()
        .map(|sample| (sample.id.as_str(), sample))
        .collect::<BTreeMap<_, _>>();
    if source_by_id.len() != source_input.samples.len() {
        return Err("source input manifest contains duplicate sample IDs".into());
    }
    let source_ids = source_by_id.keys().copied().collect::<BTreeSet<_>>();
    let fit_ids = source_split
        .fit_ids
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let holdout_ids = source_split
        .holdout_ids
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    if fit_ids.len() != source_split.fit_ids.len()
        || holdout_ids.len() != source_split.holdout_ids.len()
        || !fit_ids.is_disjoint(&holdout_ids)
        || fit_ids
            .union(&holdout_ids)
            .copied()
            .collect::<BTreeSet<_>>()
            != source_ids
        || fit_ids.len() != 306
        || holdout_ids.len() != 131
    {
        return Err("source split membership is duplicate, overlapping, or incomplete".into());
    }

    let mut fold_by_id = BTreeMap::<&str, (&str, &str)>::new();
    let mut fold_group_counts = BTreeMap::<&str, usize>::new();
    for assignment in &fold_manifest.samples {
        if !fit_ids.contains(assignment.sample_id.as_str())
            || !matches!(assignment.fold_id.as_str(), "fold-1" | "fold-2" | "fold-3")
            || fold_by_id
                .insert(
                    assignment.sample_id.as_str(),
                    (assignment.group_id.as_str(), assignment.fold_id.as_str()),
                )
                .is_some()
        {
            return Err("fold manifest contains an invalid or duplicate fit assignment".into());
        }
        let source = source_by_id
            .get(assignment.sample_id.as_str())
            .ok_or_else(|| {
                format!(
                    "fold sample {} is absent from source inputs",
                    assignment.sample_id
                )
            })?;
        if source.group_id != assignment.group_id {
            return Err(format!(
                "fold group for sample {} differs from the source input manifest",
                assignment.sample_id
            ));
        }
        *fold_group_counts
            .entry(assignment.fold_id.as_str())
            .or_default() += 1;
    }
    if fold_by_id.len() != 306
        || fold_by_id.keys().copied().collect::<BTreeSet<_>>() != fit_ids
        || ["fold-1", "fold-2", "fold-3"]
            .iter()
            .any(|fold| fold_group_counts.get(*fold).copied() != Some(102))
    {
        return Err(
            "fold manifest does not cover the exact 306 fit IDs with 102 assignments per fold"
                .into(),
        );
    }

    let mut ordered_groups = Vec::with_capacity(306);
    let mut fit_group_ids = HashSet::new();
    for sample_id in &source_split.fit_ids {
        let sample = source_by_id
            .get(sample_id.as_str())
            .ok_or_else(|| format!("fit sample {sample_id} is absent from source inputs"))?;
        if !fit_group_ids.insert(sample.group_id.as_str()) {
            return Err(format!(
                "fit source group {} is duplicated",
                sample.group_id
            ));
        }
        let sort_key = sha256_bytes(format!("20261023095\0{}", sample.group_id).as_bytes());
        ordered_groups.push((sort_key, sample.group_id.as_str(), sample.id.as_str()));
    }
    ordered_groups.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(right.1)));
    for (index, (_, group_id, sample_id)) in ordered_groups.iter().enumerate() {
        let expected_fold = format!("fold-{}", index % 3 + 1);
        let (actual_group_id, actual_fold_id) = fold_by_id
            .get(sample_id)
            .ok_or_else(|| format!("fit sample {sample_id} is absent from fold assignments"))?;
        if actual_group_id != group_id || actual_fold_id != &expected_fold {
            return Err(format!(
                "fold assignment for sample {sample_id} differs from the frozen seed-and-group algorithm"
            ));
        }
    }

    if manifest.samples.len() != expected_count {
        return Err(format!(
            "{expected_split} sample manifest must contain {expected_count} samples, got {}",
            manifest.samples.len()
        ));
    }
    let expected_labels = TOPIC_LABELS
        .iter()
        .map(|label| label.id.to_string())
        .collect::<HashSet<_>>();
    let mut sample_ids = HashSet::new();
    let mut group_ids = HashSet::new();
    let mut previous_path: Option<&str> = None;
    let mut fold_counts = BTreeMap::<String, usize>::new();
    let mut resolved_paths = Vec::with_capacity(manifest.samples.len());
    for sample in &manifest.samples {
        if sample.sample_id.trim().is_empty()
            || sample.group_id.trim().is_empty()
            || !sample_ids.insert(sample.sample_id.as_str())
            || !group_ids.insert(sample.group_id.as_str())
        {
            return Err("sample manifest contains an empty or duplicate sample/group ID".into());
        }
        if previous_path.is_some_and(|previous| previous >= sample.relative_thumbnail_path.as_str())
        {
            return Err("sample manifest must be sorted by relative thumbnail path".into());
        }
        previous_path = Some(&sample.relative_thumbnail_path);
        if !valid_diagnostic_expected_labels(
            &sample.expected_labels,
            sample.unknown,
            &expected_labels,
        ) {
            return Err(format!(
                "sample {} has an invalid expected label",
                sample.sample_id
            ));
        }
        let source = source_by_id.get(sample.sample_id.as_str()).ok_or_else(|| {
            format!(
                "sample {} is absent from the source input manifest",
                sample.sample_id
            )
        })?;
        if source.group_id != sample.group_id
            || source.expected_labels != sample.expected_labels
            || source.unknown != sample.unknown
            || source.sha256 != sample.thumbnail_sha256
            || source.width_px != sample.width_px
            || source.height_px != sample.height_px
            || source.relative_image_path.strip_prefix("images/")
                != Some(sample.relative_thumbnail_path.as_str())
        {
            return Err(format!(
                "sample {} metadata differs from the frozen 0094 source input row",
                sample.sample_id
            ));
        }
        match (expected_split, sample.fold_id.as_deref()) {
            ("fit", Some(fold @ ("fold-1" | "fold-2" | "fold-3"))) => {
                let (source_group, source_fold) =
                    fold_by_id.get(sample.sample_id.as_str()).ok_or_else(|| {
                        format!(
                            "sample {} is absent from frozen fold assignments",
                            sample.sample_id
                        )
                    })?;
                if *source_group != sample.group_id || *source_fold != fold {
                    return Err(format!(
                        "sample {} fold assignment differs from the frozen fold manifest",
                        sample.sample_id
                    ));
                }
                *fold_counts.entry(fold.to_string()).or_default() += 1;
            }
            ("holdout", None) if holdout_ids.contains(sample.sample_id.as_str()) => {}
            _ => {
                return Err(format!(
                    "sample {} has an invalid fold assignment",
                    sample.sample_id
                ));
            }
        }
        if sample.width_px == 0
            || sample.height_px == 0
            || sample.width_px > 640
            || sample.height_px > 640
        {
            return Err(format!(
                "sample {} is not a bounded <=640 thumbnail",
                sample.sample_id
            ));
        }
        let relative_path = Path::new(&sample.relative_thumbnail_path);
        if relative_path.is_absolute()
            || relative_path
                .components()
                .any(|component| !matches!(component, std::path::Component::Normal(_)))
        {
            return Err(format!(
                "sample {} has an unsafe relative thumbnail path",
                sample.sample_id
            ));
        }
        let path = data_root
            .join(relative_path)
            .canonicalize()
            .map_err(|error| {
                format!(
                    "sample {} thumbnail path is unavailable: {error}",
                    sample.sample_id
                )
            })?;
        if !path.starts_with(data_root)
            || !photo_organizer_lib::imaging::is_analysis_thumbnail_path(&path)
        {
            return Err(format!(
                "sample {} is not an application-owned analysis thumbnail",
                sample.sample_id
            ));
        }
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("sample {} thumbnail filename is invalid", sample.sample_id))?;
        let actual_sample_id = filename
            .strip_suffix("-grid-640-v1.jpg")
            .ok_or_else(|| format!("sample {} does not use grid-640-v1", sample.sample_id))?;
        if actual_sample_id != sample.sample_id {
            return Err(format!(
                "sample ID does not match thumbnail filename: {}",
                sample.sample_id
            ));
        }
        let actual_sha256 = sha256_file(&path).map_err(|error| {
            format!("sample {} thumbnail hash failed: {error}", sample.sample_id)
        })?;
        if actual_sha256 != sample.thumbnail_sha256.to_ascii_lowercase() {
            return Err(format!(
                "sample {} thumbnail SHA-256 differs from its frozen manifest",
                sample.sample_id
            ));
        }
        resolved_paths.push(path);
    }
    let selected_ids = manifest
        .samples
        .iter()
        .map(|sample| sample.sample_id.as_str())
        .collect::<BTreeSet<_>>();
    let expected_ids = if expected_split == "fit" {
        &fit_ids
    } else {
        &holdout_ids
    };
    if selected_ids != *expected_ids {
        return Err(format!(
            "{} sample manifest IDs do not exactly match frozen source split membership",
            expected_split
        ));
    }
    if expected_split == "fit"
        && ["fold-1", "fold-2", "fold-3"]
            .iter()
            .any(|fold| fold_counts.get(*fold).copied() != Some(102))
    {
        return Err("fit sample manifest must contain 102 groups in each frozen fold".into());
    }
    Ok(resolved_paths)
}

fn valid_diagnostic_expected_labels(
    labels: &[String],
    unknown: bool,
    allowed_labels: &HashSet<String>,
) -> bool {
    unknown == labels.is_empty()
        && labels.iter().all(|label| allowed_labels.contains(label))
        && labels.iter().collect::<HashSet<_>>().len() == labels.len()
}

fn prompt_diagnostic_sample(
    input: &DiagnosticSampleInput,
    latency_ms: f64,
    prompts: &[PromptBankPrompt],
    scores: Vec<Siglip2PromptDiagnosticScore>,
) -> Result<PromptDiagnosticSample, String> {
    if scores.len() != prompts.len() {
        return Err(format!(
            "sample {} produced {} prompt scores for {} frozen prompts",
            input.sample_id,
            scores.len(),
            prompts.len()
        ));
    }
    if scores.iter().any(|score| {
        !score.logit.is_finite()
            || !score.sigmoid.is_finite()
            || !(0.0..=1.0).contains(&score.sigmoid)
    }) {
        return Err(format!(
            "sample {} produced a non-finite prompt logit or sigmoid score",
            input.sample_id
        ));
    }
    let prompt_scores = prompts
        .iter()
        .zip(scores)
        .map(|(prompt, score)| PromptDiagnosticScore {
            prompt_id: prompt.prompt_id.clone(),
            label_id: prompt.label_id.clone(),
            ordinal: prompt.ordinal,
            text: prompt.text.clone(),
            logit: score.logit,
            sigmoid: score.sigmoid,
        })
        .collect();
    Ok(PromptDiagnosticSample {
        sample_id: input.sample_id.clone(),
        group_id: input.group_id.clone(),
        fold_id: input.fold_id.clone(),
        expected_labels: input.expected_labels.clone(),
        unknown: input.unknown,
        relative_thumbnail_path: input.relative_thumbnail_path.clone(),
        thumbnail_sha256: input.thumbnail_sha256.clone(),
        prompt_scores,
        latency_ms,
        error: None,
    })
}

fn failed_prompt_diagnostic_sample(
    input: &DiagnosticSampleInput,
    latency_ms: f64,
    error: String,
) -> PromptDiagnosticSample {
    PromptDiagnosticSample {
        sample_id: input.sample_id.clone(),
        group_id: input.group_id.clone(),
        fold_id: input.fold_id.clone(),
        expected_labels: input.expected_labels.clone(),
        unknown: input.unknown,
        relative_thumbnail_path: input.relative_thumbnail_path.clone(),
        thumbnail_sha256: input.thumbnail_sha256.clone(),
        prompt_scores: Vec::new(),
        latency_ms,
        error: Some(error),
    }
}

fn sample_order_sha256(samples: &[DiagnosticSampleInput]) -> String {
    let mut hasher = Sha256::new();
    for sample in samples {
        hasher.update(sample.sample_id.as_bytes());
        hasher.update(b"\n");
    }
    format!("{:x}", hasher.finalize())
}

fn sha256_bytes(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn sha256_file(path: &Path) -> Result<String, std::io::Error> {
    std::fs::read(path).map(|bytes| sha256_bytes(&bytes))
}

fn write_prompt_diagnostic_report(
    path: &Path,
    report: &PromptDiagnosticReport,
) -> Result<(), Box<dyn std::error::Error>> {
    if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
        return Err("--output must use a .json extension".into());
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        create_dir_all(parent)?;
    }
    let content = serde_json::to_vec_pretty(report)?;
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(&content)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    Ok(())
}

fn diagnostic_input_error(message: String) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, message)
}

fn evaluated_sample(
    input: &EvaluationInput,
    relative_path: String,
    latency_ms: f64,
    output: photo_organizer_lib::semantic::SemanticAnalysisOutput,
) -> EvaluatedSample {
    let top3 = output
        .raw_similarities
        .iter()
        .take(3)
        .map(|score| score.label_id.clone())
        .collect::<Vec<_>>();
    let top1 = top3.first().cloned();
    let mut predicted_labels = output
        .predictions
        .iter()
        .map(|prediction| prediction.label_id.clone())
        .collect::<Vec<_>>();
    if predicted_labels.is_empty() {
        predicted_labels.push("unknown".into());
    }
    EvaluatedSample {
        path: relative_path,
        expected_labels: input.expected_labels.clone(),
        predicted_labels,
        top1,
        top3,
        raw_similarities: output.raw_similarities,
        latency_ms,
        error: None,
    }
}

fn failed_sample(
    input: &EvaluationInput,
    relative_path: String,
    latency_ms: f64,
    error: String,
) -> EvaluatedSample {
    EvaluatedSample {
        path: relative_path,
        expected_labels: input.expected_labels.clone(),
        predicted_labels: Vec::new(),
        top1: None,
        top3: Vec::new(),
        raw_similarities: Vec::new(),
        latency_ms,
        error: Some(error),
    }
}

fn discover_evaluation_inputs(
    root: &Path,
) -> Result<Vec<EvaluationInput>, Box<dyn std::error::Error>> {
    let known_labels = semantic_catalog()
        .into_iter()
        .map(|label| label.id)
        // The seven-topic scoring bank keeps scoring retired topics that are no
        // longer offered as catalog choices; evaluation folders may still use
        // those ids because the raw score bank still reports them.
        .chain(
            photo_organizer_lib::topics::TOPIC_LABELS
                .iter()
                .map(|label| label.id.to_owned()),
        )
        .chain(std::iter::once("unknown".into()))
        .collect::<HashSet<_>>();
    let mut inputs = Vec::new();
    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let folder_name = entry.file_name().to_string_lossy().into_owned();
        if folder_name.starts_with('.') {
            continue;
        }
        let mut expected_labels = folder_name
            .split('+')
            .map(str::trim)
            .filter(|label| !label.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        expected_labels.sort();
        expected_labels.dedup();
        if expected_labels.is_empty()
            || expected_labels
                .iter()
                .any(|label| !known_labels.contains(label))
        {
            return Err(format!(
                "invalid evaluation label folder '{folder_name}'; use stable label IDs joined with '+'"
            )
            .into());
        }
        for candidate in walkdir::WalkDir::new(entry.path()).follow_links(false) {
            let candidate = candidate?;
            if candidate.file_type().is_file() && is_supported_image(candidate.path()) {
                inputs.push(EvaluationInput {
                    path: candidate.into_path(),
                    expected_labels: expected_labels.clone(),
                });
            }
        }
    }
    inputs.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(inputs)
}

fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "jpg" | "jpeg" | "png" | "webp"
            )
        })
}

#[allow(clippy::too_many_arguments)]
fn build_report(
    dataset_root: &Path,
    model: ModelMetadata,
    backend: ExecutionBackend,
    samples: Vec<EvaluatedSample>,
    model_load_ms: f64,
    inference_ms: f64,
    end_to_end_ms: f64,
    process_stats: ProcessStats,
) -> EvaluationReport {
    let sample_count = samples.len();
    let successful_count = samples
        .iter()
        .filter(|sample| sample.error.is_none())
        .count();
    let failure_count = sample_count - successful_count;
    let mut class_counts = BTreeMap::<String, usize>::new();
    let mut predicted_counts = BTreeMap::<String, usize>::new();
    let mut true_positives = BTreeMap::<String, usize>::new();
    let mut confusion = BTreeMap::<(String, String), usize>::new();
    let mut top1_hits = 0_usize;
    let mut top3_hits = 0_usize;
    let mut unknown_count = 0_usize;
    let mut micro_true_positive = 0_usize;
    let mut micro_false_positive = 0_usize;
    let mut micro_false_negative = 0_usize;

    for sample in &samples {
        let expected_all = sample
            .expected_labels
            .iter()
            .cloned()
            .collect::<BTreeSet<_>>();
        let predicted_all = sample
            .predicted_labels
            .iter()
            .cloned()
            .collect::<BTreeSet<_>>();
        let expected = expected_all
            .iter()
            .filter(|label| label.as_str() != "unknown")
            .cloned()
            .collect::<BTreeSet<_>>();
        let predicted = predicted_all
            .iter()
            .filter(|label| label.as_str() != "unknown")
            .cloned()
            .collect::<BTreeSet<_>>();
        for label in &sample.expected_labels {
            *class_counts.entry(label.clone()).or_default() += 1;
        }
        for label in &sample.predicted_labels {
            *predicted_counts.entry(label.clone()).or_default() += 1;
        }
        for label in expected_all.intersection(&predicted_all) {
            *true_positives.entry(label.clone()).or_default() += 1;
        }
        micro_true_positive += expected.intersection(&predicted).count();
        micro_false_positive += predicted.difference(&expected).count();
        micro_false_negative += expected.difference(&predicted).count();
        if sample
            .top1
            .as_ref()
            .is_some_and(|label| sample.expected_labels.contains(label))
        {
            top1_hits += 1;
        }
        if sample
            .top3
            .iter()
            .any(|label| sample.expected_labels.contains(label))
        {
            top3_hits += 1;
        }
        if sample
            .predicted_labels
            .iter()
            .any(|label| label == "unknown")
        {
            unknown_count += 1;
        }
        let predicted_top1 = sample
            .top1
            .clone()
            .unwrap_or_else(|| "inference_error".into());
        for expected_label in &sample.expected_labels {
            *confusion
                .entry((expected_label.clone(), predicted_top1.clone()))
                .or_default() += 1;
        }
    }

    let catalog = semantic_catalog();
    let per_class = catalog
        .iter()
        .map(|label| {
            let image_count = class_counts.get(&label.id).copied().unwrap_or(0);
            let predicted_count = predicted_counts.get(&label.id).copied().unwrap_or(0);
            let true_positive_count = true_positives.get(&label.id).copied().unwrap_or(0);
            ClassMetrics {
                label_id: label.id.clone(),
                display_name: label.display_name.clone(),
                image_count,
                predicted_count,
                true_positive_count,
                precision: ratio(true_positive_count, predicted_count),
                recall: ratio(true_positive_count, image_count),
            }
        })
        .collect::<Vec<_>>();
    let evaluated_classes = per_class
        .iter()
        .filter(|metrics| metrics.label_id != "unknown" && metrics.image_count > 0)
        .collect::<Vec<_>>();
    let macro_precision = average(
        evaluated_classes
            .iter()
            .map(|metrics| metrics.precision.unwrap_or(0.0)),
    );
    let macro_recall = average(
        evaluated_classes
            .iter()
            .map(|metrics| metrics.recall.unwrap_or(0.0)),
    );
    let confusion = confusion
        .into_iter()
        .map(|((expected_label, predicted_top1), count)| ConfusionCount {
            expected_label,
            predicted_top1,
            count,
        })
        .collect();
    let process_cpu_seconds = process_stats.cpu_seconds;
    let average_cpu_core_percent = process_cpu_seconds.and_then(|seconds| {
        (end_to_end_ms > 0.0).then_some(seconds / (end_to_end_ms / 1000.0) * 100.0)
    });

    EvaluationReport {
        schema_version: 2,
        generated_at: Utc::now().to_rfc3339(),
        status: if failure_count == 0 {
            "completed"
        } else {
            "completed_with_errors"
        }
        .into(),
        dataset_root: dataset_root.to_string_lossy().replace('\\', "/"),
        label_convention: "top-level folder uses stable label IDs joined with '+'".into(),
        model,
        backend,
        sample_count,
        successful_count,
        failure_count,
        class_counts,
        top1_accuracy: ratio(top1_hits, sample_count),
        top3_accuracy: ratio(top3_hits, sample_count),
        multilabel_micro_precision: ratio(
            micro_true_positive,
            micro_true_positive + micro_false_positive,
        ),
        multilabel_micro_recall: ratio(
            micro_true_positive,
            micro_true_positive + micro_false_negative,
        ),
        multilabel_macro_precision: macro_precision,
        multilabel_macro_recall: macro_recall,
        unknown_ratio: ratio(unknown_count, sample_count),
        per_class,
        confusion,
        model_load_ms,
        inference_ms,
        end_to_end_ms,
        peak_memory_bytes: process_stats.peak_memory_bytes,
        process_cpu_seconds,
        average_cpu_core_percent,
        calibration: None,
        samples,
    }
}

fn build_calibration_report(
    samples: &[EvaluatedSample],
    target_precision: f64,
    minimum_samples_per_class: usize,
    score_semantics: &str,
) -> CalibrationReport {
    const MARGIN_SWEEP: &[f32] = &[0.0, 0.01, 0.02, 0.03, 0.04, 0.05, 0.06, 0.08, 0.10];
    let successful_samples = samples
        .iter()
        .filter(|sample| sample.error.is_none() && !sample.raw_similarities.is_empty())
        .collect::<Vec<_>>();
    let catalog = semantic_catalog();
    let mut labels = Vec::new();
    let mut eligible_label_count = 0;
    for label in catalog
        .iter()
        .filter(|label| label.category_group == "scene")
    {
        let positives = successful_samples
            .iter()
            .filter(|sample| sample.expected_labels.contains(&label.id))
            .count();
        let sample_count = successful_samples.len();
        let eligible = positives >= minimum_samples_per_class
            && sample_count.saturating_sub(positives) >= minimum_samples_per_class;
        if eligible {
            eligible_label_count += 1;
        }
        let candidates = successful_samples
            .iter()
            .filter_map(|sample| candidate_score(sample, &label.id))
            .collect::<Vec<_>>();
        let recommended = if eligible {
            recommend_label_threshold(
                &successful_samples,
                &label.id,
                target_precision,
                label.threshold,
            )
        } else {
            None
        };
        let threshold = recommended.unwrap_or(label.threshold);
        let accepted_count = candidates
            .iter()
            .filter(|score| **score >= threshold)
            .count();
        let true_positive = successful_samples
            .iter()
            .filter(|sample| {
                sample.expected_labels.contains(&label.id)
                    && candidate_score(sample, &label.id).is_some_and(|score| score >= threshold)
            })
            .count();
        labels.push(CalibrationLabel {
            label_id: label.id.clone(),
            display_name: label.display_name.clone(),
            sample_count,
            positive_count: positives,
            current_threshold: label.threshold,
            recommended_threshold: recommended,
            accepted_count,
            true_positive_count: true_positive,
            false_positive_count: accepted_count.saturating_sub(true_positive),
            precision: ratio(true_positive, accepted_count),
            recall: ratio(true_positive, positives),
            eligible,
            status: if eligible {
                "calibrated_candidate"
            } else {
                "insufficient_labeled_samples"
            }
            .into(),
        });
    }

    let margin_sweep = MARGIN_SWEEP
        .iter()
        .map(|margin| {
            let accepted = successful_samples
                .iter()
                .filter(|sample| accepted_by_margin(sample, *margin, &labels))
                .collect::<Vec<_>>();
            let true_positive = accepted
                .iter()
                .filter(|sample| {
                    sample
                        .top1
                        .as_ref()
                        .is_some_and(|label| sample.expected_labels.contains(label))
                })
                .count();
            let macro_recall = if eligible_label_count == 0 {
                None
            } else {
                average(
                    labels
                        .iter()
                        .filter(|label| label.eligible && label.recommended_threshold.is_some())
                        .map(|label| {
                            accepted
                                .iter()
                                .filter(|sample| {
                                    sample.top1.as_deref() == Some(label.label_id.as_str())
                                        && sample.expected_labels.contains(&label.label_id)
                                        && candidate_score(sample, &label.label_id).is_some_and(
                                            |score| score >= label.recommended_threshold.unwrap(),
                                        )
                                })
                                .count() as f64
                                / label.positive_count.max(1) as f64
                        }),
                )
            };
            CalibrationMarginSummary {
                margin: *margin,
                accepted_count: accepted.len(),
                true_positive_count: true_positive,
                precision: ratio(true_positive, accepted.len()),
                macro_recall,
                coverage: ratio(accepted.len(), successful_samples.len()),
                meets_target_precision: ratio(true_positive, accepted.len())
                    .is_some_and(|precision| precision >= target_precision),
            }
        })
        .collect::<Vec<_>>();
    let recommended_margin = (eligible_label_count > 0)
        .then(|| {
            margin_sweep
                .iter()
                .filter(|summary| summary.meets_target_precision)
                .max_by(|left, right| {
                    left.macro_recall
                        .unwrap_or(0.0)
                        .total_cmp(&right.macro_recall.unwrap_or(0.0))
                        .then(right.margin.total_cmp(&left.margin))
                })
                .map(|summary| summary.margin)
        })
        .flatten();

    let mut notes = vec![
        format!("本次校准使用 {score_semantics}；不同模型不得共用阈值。"),
        "每类阈值只在正负样本数达到最低要求时给出建议，不会用小样本覆盖运行时默认值。".into(),
        "margin 只用于互斥主题拒识；它不把多标签主体或环境属性变成互斥类别。".into(),
    ];
    if successful_samples.is_empty() {
        notes.push("没有可用于校准的成功推理样本。".into());
    }
    CalibrationReport {
        status: if eligible_label_count > 0 {
            "candidate_thresholds_ready"
        } else {
            "insufficient_labeled_samples"
        }
        .into(),
        score_semantics: score_semantics.into(),
        target_precision,
        minimum_samples_per_class,
        evaluated_sample_count: successful_samples.len(),
        eligible_label_count,
        recommended_margin,
        labels,
        margin_sweep,
        notes,
    }
}

fn score_semantics(topic_model: TopicModelKind) -> &'static str {
    match topic_model {
        TopicModelKind::Siglip2Base => {
            "SigLIP 2 sigmoid(logits_per_image), per-label independent score"
        }
        // The SO400M profile ships split vision/text towers, so the production
        // score is the raw cosine between the two embeddings.
        TopicModelKind::Siglip2So400m14_384 => {
            "SigLIP 2 SO400M cosine(image embedding, prompt embedding), per-label independent score"
        }
        _ => unreachable!("only the bundled SigLIP 2 topic models are accepted"),
    }
}

fn candidate_score(sample: &EvaluatedSample, label_id: &str) -> Option<f32> {
    sample
        .raw_similarities
        .iter()
        .find(|candidate| candidate.label_id == label_id)
        .map(|candidate| candidate.similarity)
}

fn recommend_label_threshold(
    samples: &[&EvaluatedSample],
    label_id: &str,
    target_precision: f64,
    current_threshold: f32,
) -> Option<f32> {
    let mut candidates = samples
        .iter()
        .filter_map(|sample| candidate_score(sample, label_id))
        .collect::<Vec<_>>();
    candidates.push(current_threshold);
    candidates.sort_by(|left, right| left.total_cmp(right));
    candidates.dedup_by(|left, right| (*left - *right).abs() < f32::EPSILON);
    candidates
        .into_iter()
        .filter_map(|threshold| {
            let accepted = samples
                .iter()
                .filter(|sample| {
                    candidate_score(sample, label_id).is_some_and(|score| score >= threshold)
                })
                .collect::<Vec<_>>();
            let true_positive = accepted
                .iter()
                .filter(|sample| {
                    sample
                        .expected_labels
                        .iter()
                        .any(|expected| expected == label_id)
                })
                .count();
            let precision = ratio(true_positive, accepted.len())?;
            (precision >= target_precision).then_some((threshold, accepted.len(), true_positive))
        })
        .max_by(|left, right| {
            let left_recall = left.2 as f64
                / samples
                    .iter()
                    .filter(|sample| {
                        sample
                            .expected_labels
                            .iter()
                            .any(|expected| expected == label_id)
                    })
                    .count()
                    .max(1) as f64;
            let right_recall = right.2 as f64
                / samples
                    .iter()
                    .filter(|sample| {
                        sample
                            .expected_labels
                            .iter()
                            .any(|expected| expected == label_id)
                    })
                    .count()
                    .max(1) as f64;
            left_recall
                .total_cmp(&right_recall)
                .then(right.0.total_cmp(&left.0))
        })
        .map(|(threshold, _, _)| threshold)
}

fn accepted_by_margin(sample: &EvaluatedSample, margin: f32, labels: &[CalibrationLabel]) -> bool {
    let Some(top1) = sample.raw_similarities.first() else {
        return false;
    };
    let threshold = labels
        .iter()
        .find(|label| label.label_id == top1.label_id)
        .map(|label| {
            label
                .recommended_threshold
                .unwrap_or(label.current_threshold)
        })
        .unwrap_or(top1.threshold);
    let second = sample
        .raw_similarities
        .get(1)
        .map(|candidate| candidate.similarity)
        .unwrap_or(0.0);
    top1.similarity >= threshold && top1.similarity - second >= margin
}

fn ratio(numerator: usize, denominator: usize) -> Option<f64> {
    (denominator > 0).then_some(numerator as f64 / denominator as f64)
}

fn average(values: impl Iterator<Item = f64>) -> Option<f64> {
    let values = values.collect::<Vec<_>>();
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

fn process_stats_delta(start: ProcessStats, end: ProcessStats) -> ProcessStats {
    ProcessStats {
        peak_memory_bytes: end.peak_memory_bytes,
        cpu_seconds: match (start.cpu_seconds, end.cpu_seconds) {
            (Some(start), Some(end)) => Some((end - start).max(0.0)),
            _ => None,
        },
    }
}

fn write_report(path: &Path, report: &EvaluationReport) -> Result<(), Box<dyn std::error::Error>> {
    if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
        return Err("--output must use a .json extension".into());
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        create_dir_all(parent)?;
    }
    let content = serde_json::to_vec_pretty(report)?;
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(&content)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    Ok(())
}

#[cfg(windows)]
fn collect_process_stats() -> ProcessStats {
    let command = format!(
        "$p=Get-Process -Id {}; [pscustomobject]@{{PeakMemoryBytes=[uint64]$p.PeakWorkingSet64;CpuSeconds=[double]$p.CPU}} | ConvertTo-Json -Compress",
        std::process::id()
    );
    Command::new("powershell.exe")
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &command,
        ])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| serde_json::from_slice(&output.stdout).ok())
        .unwrap_or_default()
}

#[cfg(not(windows))]
fn collect_process_stats() -> ProcessStats {
    let _ = Command::new("true");
    ProcessStats::default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use photo_organizer_lib::semantic::MODEL_NAME;
    use tempfile::tempdir;

    #[test]
    fn discovers_single_and_multi_label_directories() {
        let temporary = tempdir().expect("temp dir");
        let portrait = temporary.path().join("photo_portrait");
        let landscape_outdoor = temporary.path().join("photo_landscape+outdoor");
        std::fs::create_dir_all(&portrait).expect("portrait dir");
        std::fs::create_dir_all(&landscape_outdoor).expect("landscape outdoor dir");
        std::fs::write(portrait.join("one.jpg"), b"fixture").expect("portrait fixture");
        std::fs::write(landscape_outdoor.join("two.webp"), b"fixture").expect("landscape fixture");

        let discovered = discover_evaluation_inputs(temporary.path()).expect("discover inputs");
        assert_eq!(discovered.len(), 2);
        assert!(
            discovered
                .iter()
                .any(|input| input.expected_labels == ["outdoor", "photo_landscape"])
        );
        assert!(
            discovered
                .iter()
                .any(|input| input.expected_labels == ["photo_portrait"])
        );
    }

    #[test]
    fn computes_accuracy_multilabel_unknown_and_confusion() {
        let samples = vec![
            evaluated_sample("portrait/one.jpg", &["portrait"], &["portrait"], "portrait"),
            evaluated_sample("group/two.jpg", &["group"], &["unknown"], "unknown"),
        ];
        let report = build_report(
            Path::new("evaluation-data"),
            ModelMetadata {
                name: MODEL_NAME.into(),
                version: "test".into(),
                analysis_version: "test".into(),
                license: Some("MIT".into()),
                installed: true,
                model_size_bytes: Some(1),
                model_sha256: None,
                supported_backends: vec![ExecutionBackend::Cpu],
            },
            ExecutionBackend::Cpu,
            samples,
            1.0,
            2.0,
            3.0,
            ProcessStats::default(),
        );
        assert_eq!(report.top1_accuracy, Some(0.5));
        assert_eq!(report.top3_accuracy, Some(0.5));
        assert_eq!(report.multilabel_micro_precision, Some(1.0));
        assert_eq!(report.multilabel_micro_recall, Some(0.5));
        assert_eq!(report.unknown_ratio, Some(0.5));
        assert!(report.confusion.iter().any(|item| {
            item.expected_label == "group" && item.predicted_top1 == "unknown" && item.count == 1
        }));
    }

    #[test]
    fn calibration_applies_per_label_threshold_before_margin() {
        let samples = vec![
            calibration_sample(
                "portrait/positive.jpg",
                "photo_portrait",
                0.40,
                "photo_landscape",
                0.20,
            ),
            calibration_sample(
                "landscape/negative-for-portrait.jpg",
                "photo_landscape",
                0.10,
                "photo_landscape",
                0.35,
            ),
            calibration_sample(
                "landscape/low-score-negative.jpg",
                "photo_landscape",
                0.10,
                "photo_landscape",
                0.00,
            ),
            calibration_sample(
                "landscape/false-positive-for-portrait.jpg",
                "photo_landscape",
                0.25,
                "photo_landscape",
                0.35,
            ),
        ];
        let report = build_calibration_report(&samples, 0.85, 1, "test score");
        let portrait = report
            .labels
            .iter()
            .find(|label| label.label_id == "photo_portrait")
            .expect("portrait calibration");
        assert_eq!(portrait.recommended_threshold, Some(0.40));
        assert_eq!(portrait.accepted_count, 1);
        assert_eq!(portrait.false_positive_count, 0);
        assert!(report.recommended_margin.is_some());
        assert_eq!(report.margin_sweep[0].accepted_count, 3);
    }

    #[test]
    fn diagnostic_unknown_records_keep_empty_labels_and_reject_non_finite_scores() {
        let allowed = HashSet::from(["photo_portrait".to_string(), "photo_landscape".to_string()]);
        assert!(valid_diagnostic_expected_labels(&[], true, &allowed));
        assert!(!valid_diagnostic_expected_labels(&[], false, &allowed));
        assert!(!valid_diagnostic_expected_labels(
            &["photo_portrait".into()],
            true,
            &allowed
        ));
        assert!(valid_diagnostic_expected_labels(
            &["photo_portrait".into()],
            false,
            &allowed
        ));

        let sample = DiagnosticSampleInput {
            sample_id: "synthetic-unknown".into(),
            group_id: "synthetic-group".into(),
            fold_id: Some("fold-1".into()),
            expected_labels: Vec::new(),
            unknown: true,
            relative_thumbnail_path: "synthetic/thumbnail-grid-640-v1.jpg".into(),
            thumbnail_sha256: "0".repeat(64),
            width_px: 1,
            height_px: 1,
        };
        let prompt = PromptBankPrompt {
            prompt_id: "A.photo_portrait.01".into(),
            label_id: "photo_portrait".into(),
            ordinal: 1,
            text: "synthetic prompt".into(),
        };
        let scores = vec![Siglip2PromptDiagnosticScore {
            logit: f32::NAN,
            sigmoid: f32::NAN,
        }];
        assert!(prompt_diagnostic_sample(&sample, 0.0, &[prompt], scores).is_err());
    }

    fn calibration_sample(
        path: &str,
        expected_label: &str,
        portrait_score: f32,
        second_label: &str,
        second_score: f32,
    ) -> EvaluatedSample {
        let mut raw_similarities = vec![
            SemanticSimilarity {
                label_id: "photo_portrait".into(),
                display_name: "人像".into(),
                category_group: "topic_candidate".into(),
                similarity: portrait_score,
                threshold: 0.22,
            },
            SemanticSimilarity {
                label_id: second_label.into(),
                display_name: "第二候选".into(),
                category_group: "topic_candidate".into(),
                similarity: second_score,
                threshold: 0.18,
            },
        ];
        raw_similarities.sort_by(|left, right| right.similarity.total_cmp(&left.similarity));
        let top1 = raw_similarities[0].label_id.clone();
        EvaluatedSample {
            path: path.into(),
            expected_labels: vec![expected_label.into()],
            predicted_labels: vec![top1.clone()],
            top1: Some(top1),
            top3: raw_similarities
                .iter()
                .map(|candidate| candidate.label_id.clone())
                .collect(),
            raw_similarities,
            latency_ms: 1.0,
            error: None,
        }
    }

    fn evaluated_sample(
        path: &str,
        expected: &[&str],
        predicted: &[&str],
        top1: &str,
    ) -> EvaluatedSample {
        EvaluatedSample {
            path: path.into(),
            expected_labels: expected.iter().map(|label| (*label).into()).collect(),
            predicted_labels: predicted.iter().map(|label| (*label).into()).collect(),
            top1: Some(top1.into()),
            top3: vec![top1.into()],
            raw_similarities: vec![SemanticSimilarity {
                label_id: top1.into(),
                display_name: top1.into(),
                category_group: "scene".into(),
                similarity: 0.3,
                threshold: 0.16,
            }],
            latency_ms: 1.0,
            error: None,
        }
    }
}

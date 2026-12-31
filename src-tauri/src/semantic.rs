use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use image::imageops::FilterType;
use ort::session::Session;
use ort::session::builder::{GraphOptimizationLevel, SessionBuilder};
use ort::value::Tensor;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokenizers::{PaddingParams, PaddingStrategy, Tokenizer, TruncationParams};

use crate::{places365, topics};

pub const MODEL_NAME: &str = "Places365-ResNet18";
pub const MODEL_VERSION: &str = "onnx-2026-08-11";
pub const ANALYSIS_VERSION: &str = "photo-organizer-semantic-topic-candidates-tinyclip-v3";
pub const TAXONOMY_VERSION: &str = topics::TAXONOMY_VERSION;
pub const MODEL_FILE: &str = "resnet18_places365.onnx";
pub const TOKENIZER_FILE: &str = "categories_places365.txt";
pub const IO_FILE: &str = "IO_places365.txt";
pub const MODEL_SHA256: &str = "3c3cd0d42693e2957fcaa0bc365ce78e169a2e1162356742adfbd11077e8f7bf";
pub const TOKENIZER_SHA256: &str =
    "2affba635eb657e7ca95f4e6cc69bd9fac29ef4c32aeb83cafdfcd06ec6a1ea6";
pub const IO_SHA256: &str = "0a65ceb7264413a15bb069a87be7ecf9ebb572a6803d48de2827a1d25fe287ba";
pub const TINYCLIP_MODEL_NAME: &str = "TinyCLIP-ViT-8M-16-Text-3M-YFCC15M";
pub const TINYCLIP_MODEL_VERSION: &str = "onnx-int8-2025-08-06";
pub const TINYCLIP_MODEL_FILE: &str = "model-int8.onnx";
pub const TINYCLIP_TOKENIZER_FILE: &str = "tokenizer.json";
pub const TINYCLIP_MODEL_SHA256: &str =
    "10921310ddef06557ec1598d1260470a0a4db53f70ffe0deb60b946dcad6d27a";
pub const TINYCLIP_TOKENIZER_SHA256: &str =
    "6d9109cc838977f3ca94a379eec36aecc7c807e1785cd729660ca2fc0171fb35";
pub const SIGLIP2_MODEL_NAME: &str = "SigLIP2-Base-Patch16-224";
pub const SIGLIP2_MODEL_VERSION: &str = "onnx-int8-2026-08-11";
pub const SIGLIP2_ANALYSIS_VERSION: &str = "photo-organizer-semantic-topic-candidates-siglip2-v7";
pub const SIGLIP2_LEGACY_ANALYSIS_VERSION_V6: &str =
    "photo-organizer-semantic-topic-candidates-siglip2-v6";
pub const SIGLIP2_LEGACY_TAXONOMY_VERSION_V6: &str = "photo-organizer-photography-topics-v6";
pub const SIGLIP2_MODEL_FILE: &str = "model_int8.onnx";
pub const SIGLIP2_TOKENIZER_FILE: &str = "tokenizer.json";
pub const SIGLIP2_MODEL_SHA256: &str =
    "bfe28fe2ccdb685874586648035ea349593e487ce33bd0939b28813681a8f167";
pub const SIGLIP2_TOKENIZER_SHA256: &str =
    "cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322";
pub const SIGLIP2_SO400M14_384_MODEL_NAME: &str = "SigLIP2-SO400M-Patch14-384";
pub const SIGLIP2_SO400M14_384_MODEL_VERSION: &str = "onnx-int8-onnx-community-52dd3f8";
pub const SIGLIP2_SO400M14_384_ANALYSIS_VERSION: &str =
    "photo-organizer-semantic-topic-candidates-siglip2-so400m14-384-v2";
pub const SIGLIP2_SO400M14_384_RESOURCE_DIR: &str = "siglip2-so400m-patch14-384";
pub const SIGLIP2_SO400M14_384_VISION_FILE: &str = "vision_model_int8.onnx";
pub const SIGLIP2_SO400M14_384_TEXT_FILE: &str = "text_model_int8.onnx";
pub const SIGLIP2_SO400M14_384_TOKENIZER_FILE: &str = "tokenizer.json";
pub const SIGLIP2_SO400M14_384_VISION_SHA256: &str =
    "75aafa7f17d15cf3c7ab9335ac87832f7e01b7391fdfa33263d4b1e80eff51ce";
pub const SIGLIP2_SO400M14_384_TEXT_SHA256: &str =
    "3423f71ad99e102bf3c389fb0ebafd181faec6dedef9e28ddf17ecc6852e0397";
// The So400M export ships the same SigLIP sentencepiece tokenizer as Base;
// its digest is pinned from the bundled file.
pub const SIGLIP2_SO400M14_384_TOKENIZER_SHA256: &str =
    "cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322";
pub const SIGLIP2_SO400M14_384_SOURCE_URL: &str =
    "https://huggingface.co/onnx-community/siglip2-so400m-patch14-384-ONNX";
pub const MOBILECLIP_MODEL_NAME: &str = "MobileCLIP-S0";
pub const MOBILECLIP_MODEL_VERSION: &str = "onnx-int8-2026-08-11";
pub const MOBILECLIP_ANALYSIS_VERSION: &str =
    "photo-organizer-semantic-topic-candidates-mobileclip-s0-v2";
pub const MOBILECLIP_VISION_FILE: &str = "vision_model_int8.onnx";
pub const MOBILECLIP_TEXT_FILE: &str = "text_model_int8.onnx";
pub const MOBILECLIP_TOKENIZER_FILE: &str = "tokenizer.json";
pub const MOBILECLIP_VISION_SHA256: &str =
    "7a1b45f57fb9f3cde9d325759883e9451d7281336caeb9c576ae918e72080f0b";
pub const MOBILECLIP_TEXT_SHA256: &str =
    "fc8d87978623385c17a46331ffb9cb5ab7fe8b61c513c094602b85f08edd0a0b";
pub const MOBILECLIP_TOKENIZER_SHA256: &str =
    "72ed5c96db5729294468543e4bc75fce14ca63f58e37300290189ba1c1e52b85";
pub const RUNTIME_SHA256: &str = "03bd80df147fcbbec55fea8bc6f7bdd02b84878992adb04f6ddca03cd5342fad";
pub const RUNTIME_SHARED_SHA256: &str =
    "534b5ebdd6d78aae96b33cfc9b44444e4b424645417f0b58faebae2c004d5982";
pub const EMBEDDING_DIMENSIONS: usize = 512;

const IMAGE_SIZE: usize = 224;
const PLACES365_IMAGE_SIZE: usize = 224;
const TOKEN_LENGTH: usize = 77;
const PAD_TOKEN_ID: u32 = 49_407;
const MAX_PLACES365_RAW_CANDIDATES: usize = 8;
const IMAGE_MEAN: [f32; 3] = [0.481_454_66, 0.457_827_5, 0.408_210_73];
const IMAGE_STD: [f32; 3] = [0.268_629_54, 0.261_302_6, 0.275_777_1];
const PLACES365_IMAGE_MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const PLACES365_IMAGE_STD: [f32; 3] = [0.229, 0.224, 0.225];

const SIGLIP_IMAGE_SIZE: usize = 224;
const SIGLIP_TOKEN_LENGTH: usize = 64;
const SIGLIP_PAD_TOKEN_ID: u32 = 0;
const MOBILECLIP_IMAGE_SIZE: usize = 256;
const MOBILECLIP_TOKEN_LENGTH: usize = 77;
const MOBILECLIP_PAD_TOKEN_ID: u32 = 0;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TopicModelKind {
    Tinyclip,
    Siglip2Base,
    Siglip2So400m14_384,
    MobileclipS0,
}

pub const DEFAULT_TOPIC_MODEL: TopicModelKind = TopicModelKind::Siglip2Base;

impl TopicModelKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "siglip2" | "siglip2-base" | "siglip2-base-patch16-224" => Some(Self::Siglip2Base),
            "siglip2-so400m-14-384"
            | "siglip2-so400m-patch14-384"
            | "siglip2-so400m-patch14-384-onnx"
            | "siglip2-so400m14-384" => Some(Self::Siglip2So400m14_384),
            _ => None,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Tinyclip => "tinyclip",
            Self::Siglip2Base => "siglip2-base",
            Self::Siglip2So400m14_384 => "siglip2-so400m-patch14-384",
            Self::MobileclipS0 => "mobileclip-s0",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Tinyclip => "TinyCLIP INT8",
            Self::Siglip2Base => "SigLIP 2 Base INT8",
            Self::Siglip2So400m14_384 => "SigLIP 2 SO400M/14-384 INT8",
            Self::MobileclipS0 => "MobileCLIP-S0 INT8",
        }
    }

    pub const fn model_name(self) -> &'static str {
        match self {
            Self::Tinyclip => TINYCLIP_MODEL_NAME,
            Self::Siglip2Base => SIGLIP2_MODEL_NAME,
            Self::Siglip2So400m14_384 => SIGLIP2_SO400M14_384_MODEL_NAME,
            Self::MobileclipS0 => MOBILECLIP_MODEL_NAME,
        }
    }

    pub const fn analysis_version(self) -> &'static str {
        match self {
            Self::Tinyclip => ANALYSIS_VERSION,
            Self::Siglip2Base => SIGLIP2_ANALYSIS_VERSION,
            Self::Siglip2So400m14_384 => SIGLIP2_SO400M14_384_ANALYSIS_VERSION,
            Self::MobileclipS0 => MOBILECLIP_ANALYSIS_VERSION,
        }
    }

    pub const fn version(self) -> &'static str {
        match self {
            Self::Tinyclip => TINYCLIP_MODEL_VERSION,
            Self::Siglip2Base => SIGLIP2_MODEL_VERSION,
            Self::Siglip2So400m14_384 => SIGLIP2_SO400M14_384_MODEL_VERSION,
            Self::MobileclipS0 => MOBILECLIP_MODEL_VERSION,
        }
    }

    pub fn from_model_metadata(name: &str, version: &str, analysis_version: &str) -> Option<Self> {
        [Self::Siglip2Base, Self::Siglip2So400m14_384]
            .into_iter()
            .find(|profile| {
                profile.model_name() == name
                    && profile.version() == version
                    && profile.analysis_version() == analysis_version
            })
    }

    pub const fn manifest(self) -> Option<&'static TopicModelManifest> {
        match self {
            Self::Siglip2Base => Some(&SIGLIP2_BASE_MANIFEST),
            Self::Siglip2So400m14_384 => Some(&SIGLIP2_SO400M14_384_MANIFEST),
            Self::Tinyclip | Self::MobileclipS0 => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopicModelGraph {
    Joint,
    Split,
}

/// Immutable resource and ONNX contract for one selectable topic profile.
///
/// A manifest is configuration only: it never downloads a model and it never
/// treats a missing file as installed. The So400M profile intentionally keeps
/// primary labels disabled until a separately versioned photography
/// calibration record exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopicModelManifest {
    pub profile_id: &'static str,
    pub display_name: &'static str,
    pub model_name: &'static str,
    pub version: &'static str,
    pub analysis_version: &'static str,
    pub resource_dir_name: &'static str,
    pub graph: TopicModelGraph,
    pub vision_file: &'static str,
    pub text_file: Option<&'static str>,
    pub tokenizer_file: &'static str,
    pub vision_sha256: Option<&'static str>,
    pub text_sha256: Option<&'static str>,
    pub tokenizer_sha256: Option<&'static str>,
    pub source_url: &'static str,
    pub license: &'static str,
    pub image_size: usize,
    pub token_length: usize,
    pub pad_token_id: u32,
    pub pad_token: &'static str,
    pub embedding_dimensions: usize,
    pub primary_labels_enabled: bool,
}

const SIGLIP2_BASE_MANIFEST: TopicModelManifest = TopicModelManifest {
    profile_id: "siglip2-base",
    display_name: "SigLIP 2 Base INT8",
    model_name: SIGLIP2_MODEL_NAME,
    version: SIGLIP2_MODEL_VERSION,
    analysis_version: SIGLIP2_ANALYSIS_VERSION,
    resource_dir_name: "siglip2-base-patch16-224",
    graph: TopicModelGraph::Joint,
    vision_file: SIGLIP2_MODEL_FILE,
    text_file: None,
    tokenizer_file: SIGLIP2_TOKENIZER_FILE,
    vision_sha256: Some(SIGLIP2_MODEL_SHA256),
    text_sha256: None,
    tokenizer_sha256: Some(SIGLIP2_TOKENIZER_SHA256),
    source_url: "https://huggingface.co/onnx-community/siglip2-base-patch16-224-ONNX",
    license: "Apache-2.0",
    image_size: 224,
    token_length: 64,
    pad_token_id: 0,
    pad_token: "<pad>",
    embedding_dimensions: 768,
    primary_labels_enabled: true,
};

const SIGLIP2_SO400M14_384_MANIFEST: TopicModelManifest = TopicModelManifest {
    profile_id: "siglip2-so400m-patch14-384",
    display_name: "SigLIP 2 SO400M/14-384 INT8",
    model_name: SIGLIP2_SO400M14_384_MODEL_NAME,
    version: SIGLIP2_SO400M14_384_MODEL_VERSION,
    analysis_version: SIGLIP2_SO400M14_384_ANALYSIS_VERSION,
    resource_dir_name: SIGLIP2_SO400M14_384_RESOURCE_DIR,
    graph: TopicModelGraph::Split,
    vision_file: SIGLIP2_SO400M14_384_VISION_FILE,
    text_file: Some(SIGLIP2_SO400M14_384_TEXT_FILE),
    tokenizer_file: SIGLIP2_SO400M14_384_TOKENIZER_FILE,
    vision_sha256: Some(SIGLIP2_SO400M14_384_VISION_SHA256),
    text_sha256: Some(SIGLIP2_SO400M14_384_TEXT_SHA256),
    tokenizer_sha256: Some(SIGLIP2_SO400M14_384_TOKENIZER_SHA256),
    source_url: SIGLIP2_SO400M14_384_SOURCE_URL,
    license: "Apache-2.0",
    image_size: 384,
    token_length: 64,
    pad_token_id: 0,
    pad_token: "<pad>",
    embedding_dimensions: 1152,
    primary_labels_enabled: false,
};

pub const TOPIC_MODEL_MANIFESTS: &[TopicModelManifest] =
    &[SIGLIP2_BASE_MANIFEST, SIGLIP2_SO400M14_384_MANIFEST];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SemanticModelProfile {
    pub id: String,
    pub display_name: String,
    pub model_name: String,
    pub version: String,
    pub analysis_version: String,
    pub source_url: String,
    pub license: String,
    pub graph: String,
    pub image_size: u32,
    pub embedding_dimensions: u32,
    pub installed: bool,
    pub primary_labels_enabled: bool,
    pub diagnostic: Option<String>,
}

pub fn topic_model_resource_dir(base_dir: &Path, topic_model: TopicModelKind) -> PathBuf {
    let Some(manifest) = topic_model.manifest() else {
        return base_dir.to_path_buf();
    };
    if manifest.resource_dir_name == SIGLIP2_BASE_MANIFEST.resource_dir_name {
        return base_dir.to_path_buf();
    }
    base_dir
        .parent()
        .map(|parent| parent.join(manifest.resource_dir_name))
        .unwrap_or_else(|| PathBuf::from(manifest.resource_dir_name))
}

pub fn topic_model_registration_paths(
    base_dir: &Path,
    topic_model: TopicModelKind,
) -> Option<(PathBuf, PathBuf)> {
    let manifest = topic_model.manifest()?;
    let resource_dir = topic_model_resource_dir(base_dir, topic_model);
    Some((
        resource_dir.join(manifest.vision_file),
        resource_dir.join(manifest.tokenizer_file),
    ))
}

pub fn list_topic_model_profiles(base_dir: &Path) -> Vec<SemanticModelProfile> {
    TOPIC_MODEL_MANIFESTS
        .iter()
        .map(|manifest| {
            let profile = if manifest.profile_id == SIGLIP2_BASE_MANIFEST.profile_id {
                TopicModelKind::Siglip2Base
            } else {
                TopicModelKind::Siglip2So400m14_384
            };
            let resource_dir = topic_model_resource_dir(base_dir, profile);
            let mut missing = Vec::new();
            let vision_path = resource_dir.join(manifest.vision_file);
            if !vision_path.is_file() {
                missing.push(manifest.vision_file);
            }
            if let Some(text_file) = manifest.text_file
                && !resource_dir.join(text_file).is_file()
            {
                missing.push(text_file);
            }
            if !resource_dir.join(manifest.tokenizer_file).is_file() {
                missing.push(manifest.tokenizer_file);
            }
            let diagnostic = if missing.is_empty() {
                (!manifest.primary_labels_enabled).then(|| {
                    "profile 已安装，但尚未登记摄影题材校准；仅提供候选证据，不生成主题标签。"
                        .into()
                })
            } else {
                Some(format!(
                    "profile 资源未安装；缺少 {}。应用不会下载或伪造权重。",
                    missing.join(", ")
                ))
            };
            SemanticModelProfile {
                id: manifest.profile_id.into(),
                display_name: manifest.display_name.into(),
                model_name: manifest.model_name.into(),
                version: manifest.version.into(),
                analysis_version: manifest.analysis_version.into(),
                source_url: manifest.source_url.into(),
                license: manifest.license.into(),
                graph: match manifest.graph {
                    TopicModelGraph::Joint => "joint",
                    TopicModelGraph::Split => "split",
                }
                .into(),
                image_size: manifest.image_size as u32,
                embedding_dimensions: manifest.embedding_dimensions as u32,
                installed: missing.is_empty(),
                primary_labels_enabled: manifest.primary_labels_enabled && missing.is_empty(),
                diagnostic,
            }
        })
        .collect()
}

static ORT_RUNTIME: OnceLock<Result<PathBuf, String>> = OnceLock::new();

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionBackend {
    Auto,
    Cpu,
    DirectMl,
    Cuda,
    CoreMl,
    Npu,
}

impl ExecutionBackend {
    pub fn parse(value: Option<&str>) -> Self {
        match value
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "direct_ml" | "directml" | "dml" => Self::DirectMl,
            "cpu" => Self::Cpu,
            _ => Self::Cpu,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Cpu => "cpu",
            Self::DirectMl => "direct_ml",
            Self::Cuda => "cuda",
            Self::CoreMl => "core_ml",
            Self::Npu => "npu",
        }
    }

    pub const fn is_gpu(self) -> bool {
        matches!(self, Self::DirectMl)
    }
}

fn model_backends() -> Vec<ExecutionBackend> {
    vec![ExecutionBackend::Cpu, ExecutionBackend::DirectMl]
}

pub(crate) fn backend_matches(selected: ExecutionBackend, requested: ExecutionBackend) -> bool {
    matches!(requested, ExecutionBackend::Auto) || selected == requested
}

pub(crate) fn build_session_builder(
    model_name: &str,
    backend: ExecutionBackend,
) -> Result<SessionBuilder, SemanticError> {
    let builder = Session::builder().map_err(|error| {
        SemanticError::Inference(format!(
            "could not create {model_name} ONNX session: {error}"
        ))
    })?;
    let builder = builder
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|error| {
            SemanticError::Inference(format!(
                "could not optimize {model_name} ONNX graph: {error}"
            ))
        })?;

    match backend {
        ExecutionBackend::Auto | ExecutionBackend::Cpu => builder
            .with_intra_threads(cpu_thread_count())
            .map_err(|error| {
                SemanticError::Inference(format!(
                    "could not configure {model_name} CPU threads: {error}"
                ))
            }),
        ExecutionBackend::DirectMl => {
            #[cfg(not(windows))]
            {
                let _ = builder;
                Err(SemanticError::BackendUnavailable(backend))
            }
            #[cfg(windows)]
            {
                builder
                    // DirectML sessions must not keep a memory pattern: the
                    // pattern sizes its cached intermediate buffers to the
                    // largest batch the process has ever run and never gives
                    // them back, so lowering the batch size afterwards still
                    // leaves the whole card allocated. Buffers are therefore
                    // sized to the batch actually running.
                    .with_memory_pattern(false)
                    .map_err(|error| {
                        SemanticError::Inference(format!(
                            "could not disable the {model_name} memory pattern: {error}"
                        ))
                    })?
                    .with_execution_providers([ort::ep::DirectML::default()
                        .with_device_filter(ort::ep::directml::DeviceFilter::Gpu)
                        .with_performance_preference(
                            ort::ep::directml::PerformancePreference::HighPerformance,
                        )
                        .build()
                        .error_on_failure()])
                    .map_err(|error| {
                        SemanticError::Inference(format!(
                            "could not register DirectML for {model_name}: {error}"
                        ))
                    })
            }
        }
        unsupported => Err(SemanticError::BackendUnavailable(unsupported)),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModelMetadata {
    pub name: String,
    pub version: String,
    pub analysis_version: String,
    pub license: Option<String>,
    pub installed: bool,
    pub model_size_bytes: Option<u64>,
    pub model_sha256: Option<String>,
    pub supported_backends: Vec<ExecutionBackend>,
}

pub fn default_topic_model_metadata() -> ModelMetadata {
    // Fallback identity for callers that do not know which model is loaded
    // (mostly tests and un-migrated databases). Production analysis always
    // passes the loaded classifier's metadata explicitly, and the read-side
    // SQL prefers the registered active model row over this default.
    ModelMetadata {
        name: SIGLIP2_MODEL_NAME.into(),
        version: SIGLIP2_MODEL_VERSION.into(),
        analysis_version: SIGLIP2_ANALYSIS_VERSION.into(),
        license: Some("Apache-2.0".into()),
        installed: true,
        model_size_bytes: None,
        model_sha256: Some(SIGLIP2_MODEL_SHA256.into()),
        supported_backends: model_backends(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SemanticPrediction {
    pub label_id: String,
    pub display_name: String,
    pub category_group: String,
    pub similarity: f32,
    pub threshold: f32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SemanticSimilarity {
    pub label_id: String,
    pub display_name: String,
    pub category_group: String,
    pub similarity: f32,
    pub threshold: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SemanticAnalysisOutput {
    pub predictions: Vec<SemanticPrediction>,
    pub embedding: Vec<f32>,
    pub raw_similarities: Vec<SemanticSimilarity>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Siglip2PromptDiagnosticScore {
    pub logit: f32,
    pub sigmoid: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SemanticRuntimeStatus {
    pub status: String,
    pub message: String,
    pub model: ModelMetadata,
    #[serde(default)]
    pub topic_model: Option<ModelMetadata>,
    pub selected_backend: Option<ExecutionBackend>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SemanticLabelDescriptor {
    pub id: String,
    pub display_name: String,
    pub category_group: String,
    pub threshold: f32,
    pub is_primary_category: bool,
    pub taxonomy_version: String,
}

const CONTEXT_LABELS: [(&str, &str, f32); 2] =
    [("indoor", "室内", 0.55), ("outdoor", "室外", 0.55)];

#[derive(Debug, thiserror::Error)]
pub enum SemanticError {
    #[error("semantic model is not installed or enabled")]
    ModelUnavailable,
    #[error("execution backend is unavailable: {0:?}")]
    BackendUnavailable(ExecutionBackend),
    #[error("semantic model integrity check failed: {0}")]
    Integrity(String),
    #[error("semantic input is invalid: {0}")]
    InvalidInput(String),
    #[error("semantic inference failed: {0}")]
    Inference(String),
    #[error("semantic GPU batch capacity exceeded: {0}")]
    BatchCapacity(String),
}

pub trait SemanticClassifier: Send + Sync {
    fn metadata(&self) -> ModelMetadata;
    fn status(&self) -> SemanticRuntimeStatus;
    /// Metadata for the model whose labels and embeddings are persisted.
    ///
    /// The Places365 adapter is a composite classifier: it owns the scene
    /// model, but its persisted topic results come from the selected topic
    /// model. Standalone adapters simply return their own metadata.
    fn result_metadata(&self) -> ModelMetadata {
        self.metadata()
    }
    fn encode_text(&self, _queries: &[String]) -> Result<Vec<Vec<f32>>, SemanticError> {
        Err(SemanticError::ModelUnavailable)
    }
    fn classify_batch(
        &self,
        images: &[PathBuf],
        backend: ExecutionBackend,
    ) -> Result<Vec<SemanticAnalysisOutput>, SemanticError>;
}

pub fn semantic_catalog() -> Vec<SemanticLabelDescriptor> {
    let mut catalog = topics::active_topic_labels()
        .map(|label| SemanticLabelDescriptor {
            id: label.id.into(),
            display_name: label.display_name.into(),
            category_group: "scene".into(),
            threshold: label.threshold,
            is_primary_category: true,
            taxonomy_version: TAXONOMY_VERSION.into(),
        })
        .collect::<Vec<_>>();
    catalog.push(SemanticLabelDescriptor {
        id: "photo_other".into(),
        display_name: "其他（含抽象）".into(),
        category_group: "scene".into(),
        threshold: 0.0,
        is_primary_category: true,
        taxonomy_version: TAXONOMY_VERSION.into(),
    });
    catalog.extend(CONTEXT_LABELS.iter().map(|(id, display_name, threshold)| {
        SemanticLabelDescriptor {
            id: (*id).into(),
            display_name: (*display_name).into(),
            category_group: "context".into(),
            threshold: *threshold,
            is_primary_category: false,
            taxonomy_version: TAXONOMY_VERSION.into(),
        }
    }));
    catalog.extend(crate::subject::subject_catalog());
    catalog
}

/// Canonicalize a stored value only when it is being read as a photography
/// topic. Topic and subject ids intentionally overlap (for example `vehicle`)
/// but must never be normalized through one global map.
pub fn canonical_topic_id(label_id: &str) -> Option<&'static str> {
    match label_id {
        "photo_portrait" => Some("photo_portrait"),
        "photo_landscape" => Some("photo_landscape"),
        "photo_other" => Some("photo_other"),
        // Retired canonical topics and aliases remain readable for historic
        // records. New predictions are separately restricted to active IDs.
        "photo_street" => Some("photo_street"),
        "photo_architecture" => Some("photo_architecture"),
        "photo_still_life" => Some("photo_still_life"),
        "photo_wildlife" => Some("photo_wildlife"),
        "photo_macro" => Some("photo_macro"),
        "photo_vehicle" => Some("photo_vehicle"),
        "photo_abstract" => Some("photo_abstract"),
        "person" | "portrait" => Some("photo_portrait"),
        "landscape" => Some("photo_landscape"),
        "street" | "photo_urban" => Some("photo_street"),
        "architecture" => Some("photo_architecture"),
        "product" | "still_life" | "photo_food" | "photo_commercial" => Some("photo_still_life"),
        "animal" => Some("photo_wildlife"),
        "vehicle" | "photo_transport" => Some("photo_vehicle"),
        "plant" | "photo_plant" => Some("photo_macro"),
        "abstract" => Some("photo_abstract"),
        // Unknown, documentary, event, and document are historical or
        // rejected topic values. They are deliberately not abstract art.
        _ => None,
    }
}

/// Canonicalize a stored value only when it is being read as a subject tag.
pub fn canonical_subject_id(label_id: &str) -> Option<&'static str> {
    match label_id {
        "single_person" => Some("single_person"),
        "multiple_people" => Some("multiple_people"),
        "cat" => Some("cat"),
        "dog" => Some("dog"),
        "bird" => Some("bird"),
        "other_animal" => Some("other_animal"),
        "car" => Some("car"),
        "bicycle" => Some("bicycle"),
        "other_vehicle" => Some("other_vehicle"),
        "food" => Some("food"),
        "plant" => Some("plant"),
        // Retired 10-tag ids stay canonical for their own layer so pre-migration
        // rows remain readable until re-analysis replaces them. They are never
        // produced by the 12-tag taxonomy and are not offered as new choices.
        "animal" => Some("animal"),
        "vehicle" => Some("vehicle"),
        "potted_plant" => Some("potted_plant"),
        "person" | "portrait" => Some("single_person"),
        "group" => Some("multiple_people"),
        "pet" => Some("animal"),
        // `scenery` was a derived topic label, never a detector subject.
        _ => None,
    }
}

pub fn canonical_context_id(label_id: &str) -> Option<&'static str> {
    match label_id {
        "indoor" => Some("indoor"),
        "outdoor" => Some("outdoor"),
        // These ids were emitted by the former context taxonomy. They remain
        // context evidence with their original ids; they must not become a
        // photography topic or a detector subject merely because the same
        // words have meanings in other layers.
        "night" => Some("night"),
        "sunset" => Some("sunset"),
        "street" => Some("street"),
        _ => None,
    }
}

pub fn canonical_stored_label_id(
    label_id: &str,
    category_group: &str,
    is_primary: bool,
) -> Option<&'static str> {
    match (category_group, is_primary) {
        ("scene", true) => canonical_topic_id(label_id),
        ("subject", false) => canonical_subject_id(label_id),
        ("context", false) => canonical_context_id(label_id),
        _ => None,
    }
}

pub fn known_display_name_for_label_id(label_id: &str) -> Option<&'static str> {
    let legacy_name = match label_id {
        "photo_other" => Some("其他（含抽象）"),
        "unknown" => Some("未分类（历史标签）"),
        "photo_documentary" => Some("纪实（历史标签）"),
        "photo_event" => Some("运动（历史标签）"),
        "photo_document" => Some("文档（历史标签）"),
        "photo_street" => Some("街拍（历史题材）"),
        "photo_vehicle" => Some("交通工具（历史题材）"),
        "photo_food" => Some("美食（历史标签）"),
        "photo_commercial" => Some("商业与静物（历史标签）"),
        "scenery" => Some("风景（历史派生）"),
        "landscape" => Some("风光（历史标签）"),
        "person" | "portrait" => Some("人物（历史主体）"),
        "group" => Some("多人（历史主体）"),
        "pet" => Some("动物（历史主体）"),
        "screenshot" => Some("截图（历史标签）"),
        "document" => Some("文档（历史标签）"),
        "abstract" => Some("抽象（历史标签）"),
        "flower" => Some("花卉（历史标签）"),
        "mountain" => Some("山（历史标签）"),
        "water" => Some("水体（历史标签）"),
        "forest" => Some("森林（历史标签）"),
        "street" => Some("街道（历史标签）"),
        "night" => Some("夜景（历史标签）"),
        "sunset" => Some("日落（历史标签）"),
        _ => None,
    };
    if legacy_name.is_some() {
        return legacy_name;
    }
    topics::TOPIC_LABELS
        .iter()
        .find(|label| label.id == label_id)
        .map(|label| label.display_name)
        .or(match label_id {
            "single_person" => Some("单人"),
            "multiple_people" => Some("多人"),
            "animal" => Some("动物"),
            "vehicle" => Some("车辆"),
            "food" => Some("食物"),
            "plant" => Some("植物"),
            "cat" => Some("猫"),
            "dog" => Some("狗"),
            "bicycle" => Some("自行车"),
            "potted_plant" => Some("花盆植物"),
            _ => None,
        })
        .or_else(|| {
            CONTEXT_LABELS
                .iter()
                .find(|(id, _, _)| *id == label_id)
                .map(|(_, display_name, _)| *display_name)
        })
}

#[derive(Debug, Default)]
pub struct UnavailableClassifier {
    message: Option<String>,
}

impl UnavailableClassifier {
    pub fn with_message(message: impl Into<String>) -> Self {
        Self {
            message: Some(message.into()),
        }
    }
}

impl SemanticClassifier for UnavailableClassifier {
    fn metadata(&self) -> ModelMetadata {
        ModelMetadata {
            name: MODEL_NAME.into(),
            version: MODEL_VERSION.into(),
            analysis_version: ANALYSIS_VERSION.into(),
            license: Some("MIT".into()),
            installed: false,
            model_size_bytes: None,
            model_sha256: Some(MODEL_SHA256.into()),
            supported_backends: model_backends(),
        }
    }

    fn status(&self) -> SemanticRuntimeStatus {
        SemanticRuntimeStatus {
            status: "model_unavailable".into(),
            message: self.message.clone().unwrap_or_else(|| {
                "本地语义模型不可用；基础图库、缩略图和影调色彩分析仍可正常使用。".into()
            }),
            model: self.metadata(),
            topic_model: None,
            selected_backend: None,
        }
    }

    fn classify_batch(
        &self,
        _images: &[PathBuf],
        _backend: ExecutionBackend,
    ) -> Result<Vec<SemanticAnalysisOutput>, SemanticError> {
        Err(SemanticError::ModelUnavailable)
    }
}

pub struct Places365Classifier {
    runtime: Mutex<Places365Runtime>,
    input_name: String,
    output_name: String,
    categories: Vec<String>,
    leaf_cluster_indexes: Vec<usize>,
    outdoor_by_leaf: Vec<bool>,
    model_size_bytes: u64,
    model_dir: PathBuf,
    topic_model_dir: PathBuf,
    runtime_path: PathBuf,
    topic_model: TopicModelKind,
}

struct Places365Runtime {
    session: Option<Session>,
    topic_classifier: Option<Box<dyn SemanticClassifier>>,
    topic_diagnostic: Option<String>,
    backend: ExecutionBackend,
    error: Option<String>,
}

impl std::fmt::Debug for Places365Classifier {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let runtime = self.runtime.lock();
        formatter
            .debug_struct("Places365Classifier")
            .field("model", &MODEL_NAME)
            .field("version", &MODEL_VERSION)
            .field("categories", &self.categories.len())
            .field("has_topic_classifier", &runtime.topic_classifier.is_some())
            .field("backend", &runtime.backend)
            .field("error", &runtime.error)
            .finish_non_exhaustive()
    }
}

impl Places365Classifier {
    pub fn load(
        model_dir: &Path,
        embedding_model_dir: &Path,
        runtime_path: &Path,
    ) -> Result<Self, SemanticError> {
        Self::load_with_topic_model_with_backend(
            model_dir,
            embedding_model_dir,
            runtime_path,
            DEFAULT_TOPIC_MODEL,
            ExecutionBackend::Cpu,
        )
    }

    pub fn load_with_topic_model(
        model_dir: &Path,
        topic_model_dir: &Path,
        runtime_path: &Path,
        topic_model: TopicModelKind,
    ) -> Result<Self, SemanticError> {
        Self::load_with_topic_model_with_backend(
            model_dir,
            topic_model_dir,
            runtime_path,
            topic_model,
            ExecutionBackend::Cpu,
        )
    }

    pub fn load_with_topic_model_with_backend(
        model_dir: &Path,
        topic_model_dir: &Path,
        runtime_path: &Path,
        topic_model: TopicModelKind,
        backend: ExecutionBackend,
    ) -> Result<Self, SemanticError> {
        let model_path = model_dir.join(MODEL_FILE);
        let categories_path = model_dir.join(TOKENIZER_FILE);
        let io_path = model_dir.join(IO_FILE);
        verify_sha256(&model_path, MODEL_SHA256)?;
        verify_sha256(&categories_path, TOKENIZER_SHA256)?;
        verify_sha256(&io_path, IO_SHA256)?;
        verify_sha256(runtime_path, RUNTIME_SHA256)?;
        initialize_ort(runtime_path)?;

        let mut builder = build_session_builder("Places365", backend)?;
        let session = builder.commit_from_file(&model_path).map_err(|error| {
            SemanticError::Inference(format!("could not load Places365 ONNX graph: {error}"))
        })?;
        let (input_name, output_name) = validate_places365_model_contract(&session)?;
        let categories = load_places365_categories(&categories_path)?;
        let outdoor_by_leaf = load_places365_io(&io_path)?;
        if categories.len() != places365::PLACES365_LEAF_COUNT
            || outdoor_by_leaf.len() != categories.len()
        {
            return Err(SemanticError::Inference(format!(
                "Places365 resource contract mismatch: categories={}, indoor/outdoor={}",
                categories.len(),
                outdoor_by_leaf.len()
            )));
        }
        let leaf_cluster_indexes = categories
            .iter()
            .map(|label| {
                places365::scene_cluster_index_for_leaf(label).ok_or_else(|| {
                    SemanticError::Inference(format!(
                        "Places365 leaf is not mapped to a product scene cluster: {label}"
                    ))
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        let (topic_classifier, topic_diagnostic) =
            match load_topic_classifier(topic_model, topic_model_dir, runtime_path, backend) {
                Ok(classifier) => (Some(classifier), None),
                Err(error) if backend.is_gpu() => {
                    return Err(error);
                }
                Err(error) => {
                    let diagnostic = format!(
                        "{} topic adapter unavailable: {error}",
                        topic_model.display_name()
                    );
                    log::warn!("{diagnostic}");
                    (None, Some(diagnostic))
                }
            };

        Ok(Self {
            runtime: Mutex::new(Places365Runtime {
                session: Some(session),
                topic_classifier,
                topic_diagnostic,
                backend,
                error: None,
            }),
            input_name,
            output_name,
            categories,
            leaf_cluster_indexes,
            outdoor_by_leaf,
            model_size_bytes: std::fs::metadata(model_path)
                .map_err(|error| SemanticError::Inference(error.to_string()))?
                .len(),
            model_dir: model_dir.to_path_buf(),
            topic_model_dir: topic_model_dir.to_path_buf(),
            runtime_path: runtime_path.to_path_buf(),
            topic_model,
        })
    }

    pub fn model_contract(&self) -> (String, String) {
        (self.input_name.clone(), self.output_name.clone())
    }

    fn rebuild_cpu_runtime(
        &self,
        require_topic_classifier: bool,
    ) -> Result<Places365Runtime, SemanticError> {
        let rebuilt = Self::load_with_topic_model_with_backend(
            &self.model_dir,
            &self.topic_model_dir,
            &self.runtime_path,
            self.topic_model,
            ExecutionBackend::Cpu,
        )?;
        let runtime = rebuilt.runtime.into_inner();
        if require_topic_classifier && runtime.topic_classifier.is_none() {
            return Err(SemanticError::Inference(
                runtime.topic_diagnostic.unwrap_or_else(|| {
                    "topic model could not be rebuilt on CPU after DirectML failure".into()
                }),
            ));
        }
        Ok(runtime)
    }

    fn classify_with_runtime(
        &self,
        runtime: &mut Places365Runtime,
        images: &[PathBuf],
    ) -> Result<Vec<SemanticAnalysisOutput>, SemanticError> {
        if let Some(error) = runtime.error.as_ref() {
            return Err(SemanticError::Inference(error.clone()));
        }
        let session = runtime
            .session
            .as_mut()
            .ok_or_else(|| SemanticError::Inference("Places365 runtime is unavailable".into()))?;
        let image_count = images.len();
        let leaf_count = self.categories.len();
        let mut probability_rows = Vec::with_capacity(image_count);
        for image in images {
            let pixel_values = preprocess_places365_images(std::slice::from_ref(image))?;
            let pixel_values = Tensor::from_array((
                [1_usize, 3, PLACES365_IMAGE_SIZE, PLACES365_IMAGE_SIZE],
                pixel_values.into_boxed_slice(),
            ))
            .map_err(inference_error)?;
            let outputs = session
                .run(ort::inputs![self.input_name.as_str() => pixel_values])
                .map_err(inference_error)?;
            let (shape, data) = outputs[self.output_name.as_str()]
                .try_extract_tensor::<f32>()
                .map_err(inference_error)?;
            let shape_description = format!("{shape:?}");
            let data = data.to_vec();
            if data.len() != leaf_count {
                return Err(SemanticError::Inference(format!(
                    "unexpected Places365 logits shape: {shape_description}; values={}",
                    data.len()
                )));
            }
            probability_rows.push(softmax(&data));
        }

        let embedding_outputs = match runtime.topic_classifier.as_ref() {
            Some(classifier) => Some(topic_outputs_for_batch(
                classifier.classify_batch(images, runtime.backend),
                image_count,
            )?),
            None => None,
        };
        let mut results = Vec::with_capacity(image_count);
        for (image_index, probabilities) in probability_rows.into_iter().enumerate() {
            let topic_output = embedding_outputs
                .as_ref()
                .and_then(|outputs| outputs.get(image_index));
            let predictions = merge_topic_and_environment_predictions(
                topic_output,
                select_places365_environment(&probabilities, &self.outdoor_by_leaf),
            );
            let raw_similarities = merge_raw_similarities(
                topic_output,
                places365_raw_similarities(
                    &probabilities,
                    &self.categories,
                    &self.leaf_cluster_indexes,
                ),
            );
            let embedding = topic_output
                .map(|output| output.embedding.clone())
                .unwrap_or_default();
            results.push(SemanticAnalysisOutput {
                predictions,
                embedding,
                raw_similarities,
            });
        }
        Ok(results)
    }
}

fn cpu_fallback_backend(
    backend: ExecutionBackend,
    error: &SemanticError,
    image_count: usize,
) -> Option<ExecutionBackend> {
    if !backend.is_gpu() {
        return None;
    }
    match error {
        SemanticError::Inference(_) => Some(ExecutionBackend::Cpu),
        SemanticError::BatchCapacity(_) if image_count <= 1 => Some(ExecutionBackend::Cpu),
        _ => None,
    }
}

fn batched_ort_inference_error(error: ort::Error, backend: ExecutionBackend) -> SemanticError {
    classify_batched_ort_failure(error.code(), error.to_string(), backend)
}

fn classify_batched_ort_failure(
    error_code: ort::ErrorCode,
    message: String,
    backend: ExecutionBackend,
) -> SemanticError {
    let provider_runtime_error = matches!(
        error_code,
        ort::ErrorCode::GenericFailure
            | ort::ErrorCode::RuntimeException
            | ort::ErrorCode::ExecutionProviderFailure
    );
    if backend.is_gpu() && provider_runtime_error && is_gpu_capacity_failure_text(&message) {
        SemanticError::BatchCapacity(message)
    } else {
        SemanticError::Inference(message)
    }
}

fn is_gpu_capacity_failure_text(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    [
        "e_outofmemory",
        "0x8007000e",
        "0xc0000017",
        "out of memory",
        "outofmemory",
        "insufficient memory",
        "not enough memory",
        "memory allocation failed",
        "failed to allocate",
        "allocation failed",
        "resource exhausted",
    ]
    .iter()
    .any(|marker| message.contains(marker))
}

fn topic_outputs_for_batch(
    outputs: Result<Vec<SemanticAnalysisOutput>, SemanticError>,
    image_count: usize,
) -> Result<Vec<SemanticAnalysisOutput>, SemanticError> {
    let outputs = outputs?;
    if outputs.len() != image_count {
        return Err(SemanticError::Inference(format!(
            "topic model returned {} embeddings for {} images",
            outputs.len(),
            image_count
        )));
    }
    Ok(outputs)
}

impl SemanticClassifier for Places365Classifier {
    fn metadata(&self) -> ModelMetadata {
        ModelMetadata {
            name: MODEL_NAME.into(),
            version: MODEL_VERSION.into(),
            analysis_version: ANALYSIS_VERSION.into(),
            license: Some("MIT".into()),
            installed: true,
            model_size_bytes: Some(self.model_size_bytes),
            model_sha256: Some(MODEL_SHA256.into()),
            supported_backends: model_backends(),
        }
    }

    fn status(&self) -> SemanticRuntimeStatus {
        let runtime = self.runtime.lock();
        let message = if let Some(error) = runtime.error.as_ref() {
            format!("Places365 semantic runtime unavailable after CPU fallback: {error}")
        } else if runtime.topic_classifier.is_some() {
            format!(
                "Places365 ResNet-18 已就绪；环境证据与摄影题材候选已启用 {}。",
                runtime
                    .topic_classifier
                    .as_ref()
                    .map(|classifier| classifier.metadata().name)
                    .unwrap_or_default()
            )
        } else {
            format!(
                "Places365 ResNet-18 已就绪；环境证据可用，但题材候选模型未就绪。{}",
                runtime
                    .topic_diagnostic
                    .as_deref()
                    .map(|diagnostic| format!(" 诊断：{diagnostic}"))
                    .unwrap_or_default()
            )
        };
        SemanticRuntimeStatus {
            status: if runtime.error.is_some() {
                "runtime_unavailable"
            } else {
                "ready"
            }
            .into(),
            message,
            model: self.metadata(),
            topic_model: runtime
                .topic_classifier
                .as_ref()
                .map(|classifier| classifier.metadata()),
            selected_backend: Some(runtime.backend),
        }
    }

    fn result_metadata(&self) -> ModelMetadata {
        self.runtime
            .lock()
            .topic_classifier
            .as_ref()
            .map(|classifier| classifier.metadata())
            .unwrap_or_else(|| self.metadata())
    }

    fn encode_text(&self, queries: &[String]) -> Result<Vec<Vec<f32>>, SemanticError> {
        self.runtime
            .lock()
            .topic_classifier
            .as_ref()
            .ok_or(SemanticError::ModelUnavailable)?
            .encode_text(queries)
    }

    fn classify_batch(
        &self,
        images: &[PathBuf],
        backend: ExecutionBackend,
    ) -> Result<Vec<SemanticAnalysisOutput>, SemanticError> {
        let mut runtime = self.runtime.lock();
        if !backend_matches(runtime.backend, backend) {
            return Err(SemanticError::BackendUnavailable(backend));
        }
        if images.is_empty() {
            return Ok(Vec::new());
        }

        let first_result = self.classify_with_runtime(&mut runtime, images);
        if let Err(error) = first_result {
            let Some(cpu_backend) = cpu_fallback_backend(runtime.backend, &error, images.len())
            else {
                return Err(error);
            };

            let require_topic_classifier = runtime.topic_classifier.is_some();
            let original_error = error.to_string();
            // Disable DirectML before rebuilding so later calls cannot retry a
            // failed GPU runtime if the CPU rebuild itself is unsuccessful.
            runtime.backend = cpu_backend;
            runtime.session = None;
            runtime.topic_classifier = None;
            runtime.error = Some("CPU fallback rebuild is in progress".into());
            match self.rebuild_cpu_runtime(require_topic_classifier) {
                Ok(cpu_runtime) => *runtime = cpu_runtime,
                Err(rebuild_error) => {
                    let message = format!(
                        "DirectML inference failed: {original_error}; CPU runtime rebuild failed: {rebuild_error}"
                    );
                    runtime.error = Some(message.clone());
                    return Err(SemanticError::Inference(message));
                }
            }
            let mut outputs = Vec::with_capacity(images.len());
            for image_batch in images.chunks(crate::gpu::CPU_ANALYSIS_BATCH_LIMIT) {
                match self.classify_with_runtime(&mut runtime, image_batch) {
                    Ok(mut batch_outputs) => outputs.append(&mut batch_outputs),
                    Err(retry_error) => {
                        return Err(SemanticError::Inference(format!(
                            "DirectML inference failed: {original_error}; CPU retry failed: {retry_error}"
                        )));
                    }
                }
            }
            return Ok(outputs);
        }
        first_result
    }
}

pub struct TinyClipClassifier {
    session: Mutex<Session>,
    tokenizer: Tokenizer,
    prompt_input_ids: Vec<i64>,
    prompt_attention_mask: Vec<i64>,
    prompt_label_indexes: Vec<usize>,
    model_size_bytes: u64,
    backend: ExecutionBackend,
}

impl std::fmt::Debug for TinyClipClassifier {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TinyClipClassifier")
            .field("model", &TINYCLIP_MODEL_NAME)
            .field("version", &TINYCLIP_MODEL_VERSION)
            .finish_non_exhaustive()
    }
}

impl TinyClipClassifier {
    pub fn load(model_dir: &Path, runtime_path: &Path) -> Result<Self, SemanticError> {
        Self::load_with_backend(model_dir, runtime_path, ExecutionBackend::Cpu)
    }

    pub fn load_with_backend(
        model_dir: &Path,
        runtime_path: &Path,
        backend: ExecutionBackend,
    ) -> Result<Self, SemanticError> {
        let model_path = model_dir.join(TINYCLIP_MODEL_FILE);
        let tokenizer_path = model_dir.join(TINYCLIP_TOKENIZER_FILE);
        verify_sha256(&model_path, TINYCLIP_MODEL_SHA256)?;
        verify_sha256(&tokenizer_path, TINYCLIP_TOKENIZER_SHA256)?;
        verify_sha256(runtime_path, RUNTIME_SHA256)?;
        initialize_ort(runtime_path)?;

        let mut tokenizer = Tokenizer::from_file(&tokenizer_path).map_err(|error| {
            SemanticError::Inference(format!("could not load tokenizer: {error}"))
        })?;
        tokenizer
            .with_truncation(Some(TruncationParams {
                max_length: TOKEN_LENGTH,
                ..TruncationParams::default()
            }))
            .map_err(|error| {
                SemanticError::Inference(format!("could not configure tokenizer: {error}"))
            })?;
        tokenizer.with_padding(Some(PaddingParams {
            strategy: PaddingStrategy::Fixed(TOKEN_LENGTH),
            pad_id: PAD_TOKEN_ID,
            pad_token: "<|endoftext|>".into(),
            ..PaddingParams::default()
        }));

        let mut builder = build_session_builder("TinyCLIP", backend)?;
        let session = builder.commit_from_file(&model_path).map_err(|error| {
            SemanticError::Inference(format!("could not load ONNX graph: {error}"))
        })?;
        validate_model_contract(&session)?;
        let (prompt_input_ids, prompt_attention_mask, prompt_label_indexes) =
            tokenize_topic_prompts(&tokenizer)?;

        Ok(Self {
            session: Mutex::new(session),
            tokenizer,
            prompt_input_ids,
            prompt_attention_mask,
            prompt_label_indexes,
            model_size_bytes: std::fs::metadata(model_path)
                .map_err(|error| SemanticError::Inference(error.to_string()))?
                .len(),
            backend,
        })
    }

    pub fn model_contract(&self) -> (Vec<String>, Vec<String>) {
        let session = self.session.lock();
        (
            session
                .inputs()
                .iter()
                .map(|outlet| outlet.name().into())
                .collect(),
            session
                .outputs()
                .iter()
                .map(|outlet| outlet.name().into())
                .collect(),
        )
    }
}

impl SemanticClassifier for TinyClipClassifier {
    fn metadata(&self) -> ModelMetadata {
        ModelMetadata {
            name: TINYCLIP_MODEL_NAME.into(),
            version: TINYCLIP_MODEL_VERSION.into(),
            analysis_version: ANALYSIS_VERSION.into(),
            license: Some("MIT".into()),
            installed: true,
            model_size_bytes: Some(self.model_size_bytes),
            model_sha256: Some(TINYCLIP_MODEL_SHA256.into()),
            supported_backends: model_backends(),
        }
    }

    fn status(&self) -> SemanticRuntimeStatus {
        SemanticRuntimeStatus {
            status: "ready".into(),
            message: "TinyCLIP INT8 已通过完整性校验，可用于题材候选和本地文本/相似搜索。".into(),
            model: self.metadata(),
            topic_model: Some(self.metadata()),
            selected_backend: Some(self.backend),
        }
    }

    fn encode_text(&self, queries: &[String]) -> Result<Vec<Vec<f32>>, SemanticError> {
        if queries.is_empty() {
            return Ok(Vec::new());
        }
        let prompts = queries
            .iter()
            .map(|query| format!("a photo of {query}"))
            .collect::<Vec<_>>();
        let (input_ids, attention_mask) = tokenize_texts(&self.tokenizer, &prompts)?;
        let query_count = prompts.len();
        let input_ids =
            Tensor::from_array(([query_count, TOKEN_LENGTH], input_ids.into_boxed_slice()))
                .map_err(inference_error)?;
        let attention_mask = Tensor::from_array((
            [query_count, TOKEN_LENGTH],
            attention_mask.into_boxed_slice(),
        ))
        .map_err(inference_error)?;
        // The exported graph has a combined image/text contract. Text output is
        // independent from this placeholder image tensor, but the input remains
        // required by ONNX Runtime.
        let pixel_values = Tensor::from_array((
            [1_usize, 3, IMAGE_SIZE, IMAGE_SIZE],
            vec![0_f32; 3 * IMAGE_SIZE * IMAGE_SIZE].into_boxed_slice(),
        ))
        .map_err(inference_error)?;
        let mut session = self.session.lock();
        let outputs = session
            .run(ort::inputs! {
                "input_ids" => input_ids,
                "pixel_values" => pixel_values,
                "attention_mask" => attention_mask,
            })
            .map_err(inference_error)?;
        let (shape, data) = outputs["text_embeds"]
            .try_extract_tensor::<f32>()
            .map_err(inference_error)?;
        if shape.as_ref() != [query_count as i64, EMBEDDING_DIMENSIONS as i64] {
            return Err(SemanticError::Inference(format!(
                "unexpected text embedding shape: {shape:?}"
            )));
        }
        Ok(data
            .chunks_exact(EMBEDDING_DIMENSIONS)
            .map(|embedding| embedding.to_vec())
            .collect())
    }

    fn classify_batch(
        &self,
        images: &[PathBuf],
        backend: ExecutionBackend,
    ) -> Result<Vec<SemanticAnalysisOutput>, SemanticError> {
        if !backend_matches(self.backend, backend) {
            return Err(SemanticError::BackendUnavailable(backend));
        }
        if images.is_empty() {
            return Ok(Vec::new());
        }

        // The label prompts never change for a classifier instance. Reuse the
        // tokenized tensors across batches; the ONNX graph still requires the
        // text inputs, but tokenization no longer runs once per batch.
        let input_ids = self.prompt_input_ids.clone();
        let attention_mask = self.prompt_attention_mask.clone();
        let pixel_values = preprocess_images(images)?;
        let prompt_count = self.prompt_label_indexes.len();
        let image_count = images.len();

        let input_ids =
            Tensor::from_array(([prompt_count, TOKEN_LENGTH], input_ids.into_boxed_slice()))
                .map_err(inference_error)?;
        let attention_mask = Tensor::from_array((
            [prompt_count, TOKEN_LENGTH],
            attention_mask.into_boxed_slice(),
        ))
        .map_err(inference_error)?;
        let pixel_values = Tensor::from_array((
            [image_count, 3, IMAGE_SIZE, IMAGE_SIZE],
            pixel_values.into_boxed_slice(),
        ))
        .map_err(inference_error)?;

        let mut session = self.session.lock();
        let outputs = session
            .run(ort::inputs! {
                "input_ids" => input_ids,
                "pixel_values" => pixel_values,
                "attention_mask" => attention_mask,
            })
            .map_err(inference_error)?;
        let (image_shape, image_data) = outputs["image_embeds"]
            .try_extract_tensor::<f32>()
            .map_err(inference_error)?;
        let (text_shape, text_data) = outputs["text_embeds"]
            .try_extract_tensor::<f32>()
            .map_err(inference_error)?;

        if image_shape.as_ref() != [image_count as i64, EMBEDDING_DIMENSIONS as i64]
            || text_shape.as_ref() != [prompt_count as i64, EMBEDDING_DIMENSIONS as i64]
        {
            return Err(SemanticError::Inference(format!(
                "unexpected embedding shapes: image={image_shape:?}, text={text_shape:?}"
            )));
        }

        let mut results = Vec::with_capacity(image_count);
        for image_index in 0..image_count {
            let start = image_index * EMBEDDING_DIMENSIONS;
            let embedding = image_data[start..start + EMBEDDING_DIMENSIONS].to_vec();
            let mut prompt_scores = Vec::with_capacity(prompt_count);
            for prompt_index in 0..prompt_count {
                let text_start = prompt_index * EMBEDDING_DIMENSIONS;
                let similarity = cosine_similarity(
                    &embedding,
                    &text_data[text_start..text_start + EMBEDDING_DIMENSIONS],
                );
                prompt_scores.push(similarity);
            }
            let scores =
                topics::aggregate_prompt_scores(&prompt_scores, &self.prompt_label_indexes);
            results.push(SemanticAnalysisOutput {
                predictions: select_topic_predictions(&scores),
                embedding,
                raw_similarities: rank_topic_similarities(&scores),
            });
        }
        Ok(results)
    }
}

#[derive(Debug, Clone, Copy)]
enum OpenClipVariant {
    Siglip2Base,
    Siglip2So400m14_384,
    MobileclipS0,
}

impl OpenClipVariant {
    const fn topic_model(self) -> TopicModelKind {
        match self {
            Self::Siglip2Base => TopicModelKind::Siglip2Base,
            Self::Siglip2So400m14_384 => TopicModelKind::Siglip2So400m14_384,
            Self::MobileclipS0 => TopicModelKind::MobileclipS0,
        }
    }

    const fn image_size(self) -> usize {
        match self {
            Self::Siglip2Base => SIGLIP_IMAGE_SIZE,
            Self::Siglip2So400m14_384 => 384,
            Self::MobileclipS0 => MOBILECLIP_IMAGE_SIZE,
        }
    }

    const fn token_length(self) -> usize {
        match self {
            Self::Siglip2Base | Self::Siglip2So400m14_384 => SIGLIP_TOKEN_LENGTH,
            Self::MobileclipS0 => MOBILECLIP_TOKEN_LENGTH,
        }
    }

    const fn pad_token_id(self) -> u32 {
        match self {
            Self::Siglip2Base | Self::Siglip2So400m14_384 => SIGLIP_PAD_TOKEN_ID,
            Self::MobileclipS0 => MOBILECLIP_PAD_TOKEN_ID,
        }
    }

    const fn pad_token(self) -> &'static str {
        match self {
            Self::Siglip2Base | Self::Siglip2So400m14_384 => "<pad>",
            Self::MobileclipS0 => "!",
        }
    }

    const fn embedding_dimensions(self) -> usize {
        match self {
            Self::Siglip2Base => 768,
            Self::Siglip2So400m14_384 => 1152,
            Self::MobileclipS0 => 512,
        }
    }

    const fn manifest(self) -> Option<&'static TopicModelManifest> {
        self.topic_model().manifest()
    }

    const fn primary_labels_enabled(self) -> bool {
        match self.manifest() {
            Some(manifest) => manifest.primary_labels_enabled,
            None => true,
        }
    }
}

enum OpenClipGraph {
    Joint(Mutex<Session>),
    Split {
        vision: Mutex<Session>,
        text: Mutex<Session>,
    },
}

struct OpenClipImageBatch {
    embeddings: Vec<f32>,
    siglip_logits: Option<Vec<f32>>,
}

pub struct OpenVocabularyClipClassifier {
    variant: OpenClipVariant,
    graph: OpenClipGraph,
    tokenizer: Tokenizer,
    prompt_input_ids: Vec<i64>,
    prompt_label_indexes: Vec<usize>,
    prompt_text_embeddings: Vec<f32>,
    embedding_dimensions: usize,
    model_size_bytes: u64,
    backend: ExecutionBackend,
}

impl std::fmt::Debug for OpenVocabularyClipClassifier {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpenVocabularyClipClassifier")
            .field("model", &self.variant.topic_model().model_name())
            .field("version", &self.variant.topic_model().analysis_version())
            .field("embedding_dimensions", &self.embedding_dimensions)
            .finish_non_exhaustive()
    }
}

impl OpenVocabularyClipClassifier {
    pub fn load(
        topic_model: TopicModelKind,
        model_dir: &Path,
        runtime_path: &Path,
    ) -> Result<Self, SemanticError> {
        Self::load_with_backend(topic_model, model_dir, runtime_path, ExecutionBackend::Cpu)
    }

    pub fn load_with_backend(
        topic_model: TopicModelKind,
        model_dir: &Path,
        runtime_path: &Path,
        backend: ExecutionBackend,
    ) -> Result<Self, SemanticError> {
        let variant = match topic_model {
            TopicModelKind::Siglip2Base => OpenClipVariant::Siglip2Base,
            TopicModelKind::Siglip2So400m14_384 => OpenClipVariant::Siglip2So400m14_384,
            TopicModelKind::MobileclipS0 => OpenClipVariant::MobileclipS0,
            TopicModelKind::Tinyclip => {
                return Err(SemanticError::Inference(
                    "TinyCLIP must use its combined graph adapter".into(),
                ));
            }
        };
        verify_sha256(runtime_path, RUNTIME_SHA256)?;
        initialize_ort(runtime_path)?;

        let tokenizer_path = model_dir.join(match variant {
            OpenClipVariant::Siglip2Base => SIGLIP2_TOKENIZER_FILE,
            OpenClipVariant::Siglip2So400m14_384 => SIGLIP2_SO400M14_384_TOKENIZER_FILE,
            OpenClipVariant::MobileclipS0 => MOBILECLIP_TOKENIZER_FILE,
        });
        let model_size_bytes = match variant {
            OpenClipVariant::Siglip2Base => {
                let model_path = model_dir.join(SIGLIP2_MODEL_FILE);
                verify_sha256(&model_path, SIGLIP2_MODEL_SHA256)?;
                std::fs::metadata(&model_path)
                    .map_err(|error| SemanticError::Integrity(error.to_string()))?
                    .len()
            }
            OpenClipVariant::Siglip2So400m14_384 => {
                let vision_path = model_dir.join(SIGLIP2_SO400M14_384_VISION_FILE);
                let text_path = model_dir.join(SIGLIP2_SO400M14_384_TEXT_FILE);
                verify_sha256(&vision_path, SIGLIP2_SO400M14_384_VISION_SHA256)?;
                verify_sha256(&text_path, SIGLIP2_SO400M14_384_TEXT_SHA256)?;
                std::fs::metadata(&vision_path)
                    .and_then(|vision| {
                        std::fs::metadata(&text_path).map(|text| vision.len() + text.len())
                    })
                    .map_err(|error| SemanticError::Integrity(error.to_string()))?
            }
            OpenClipVariant::MobileclipS0 => {
                let vision_path = model_dir.join(MOBILECLIP_VISION_FILE);
                let text_path = model_dir.join(MOBILECLIP_TEXT_FILE);
                verify_sha256(&vision_path, MOBILECLIP_VISION_SHA256)?;
                verify_sha256(&text_path, MOBILECLIP_TEXT_SHA256)?;
                std::fs::metadata(&vision_path)
                    .and_then(|vision| {
                        std::fs::metadata(&text_path).map(|text| vision.len() + text.len())
                    })
                    .map_err(|error| SemanticError::Integrity(error.to_string()))?
            }
        };
        verify_optional_sha256(
            &tokenizer_path,
            match variant {
                OpenClipVariant::Siglip2Base => Some(SIGLIP2_TOKENIZER_SHA256),
                OpenClipVariant::Siglip2So400m14_384 => Some(SIGLIP2_SO400M14_384_TOKENIZER_SHA256),
                OpenClipVariant::MobileclipS0 => Some(MOBILECLIP_TOKENIZER_SHA256),
            },
        )?;

        let mut tokenizer = Tokenizer::from_file(&tokenizer_path).map_err(|error| {
            SemanticError::Inference(format!("could not load tokenizer: {error}"))
        })?;
        let token_length = variant.token_length();
        tokenizer
            .with_truncation(Some(TruncationParams {
                max_length: token_length,
                ..TruncationParams::default()
            }))
            .map_err(|error| {
                SemanticError::Inference(format!("could not configure tokenizer: {error}"))
            })?;
        tokenizer.with_padding(Some(PaddingParams {
            strategy: PaddingStrategy::Fixed(token_length),
            pad_id: variant.pad_token_id(),
            pad_token: variant.pad_token().into(),
            ..PaddingParams::default()
        }));

        let graph = match variant {
            OpenClipVariant::Siglip2Base => {
                let model_path = model_dir.join(SIGLIP2_MODEL_FILE);
                let session = build_optimized_session(&model_path, "SigLIP 2", backend)?;
                validate_siglip2_model_contract(&session)?;
                OpenClipGraph::Joint(Mutex::new(session))
            }
            OpenClipVariant::Siglip2So400m14_384 => {
                let vision_path = model_dir.join(SIGLIP2_SO400M14_384_VISION_FILE);
                let text_path = model_dir.join(SIGLIP2_SO400M14_384_TEXT_FILE);
                let vision =
                    build_optimized_session(&vision_path, "SigLIP 2 SO400M vision", backend)?;
                let text = build_optimized_session(&text_path, "SigLIP 2 SO400M text", backend)?;
                validate_siglip2_split_vision_contract(&vision)?;
                validate_siglip2_split_text_contract(&text)?;
                OpenClipGraph::Split {
                    vision: Mutex::new(vision),
                    text: Mutex::new(text),
                }
            }
            OpenClipVariant::MobileclipS0 => {
                let vision_path = model_dir.join(MOBILECLIP_VISION_FILE);
                let text_path = model_dir.join(MOBILECLIP_TEXT_FILE);
                let vision = build_optimized_session(&vision_path, "MobileCLIP vision", backend)?;
                let text = build_optimized_session(&text_path, "MobileCLIP text", backend)?;
                validate_mobileclip_vision_contract(&vision)?;
                validate_mobileclip_text_contract(&text)?;
                OpenClipGraph::Split {
                    vision: Mutex::new(vision),
                    text: Mutex::new(text),
                }
            }
        };

        let (prompt_input_ids, _, prompt_label_indexes) =
            tokenize_topic_prompts_for_variant(&tokenizer, variant)?;
        let mut classifier = Self {
            variant,
            graph,
            tokenizer,
            prompt_input_ids,
            prompt_label_indexes,
            prompt_text_embeddings: Vec::new(),
            embedding_dimensions: variant.embedding_dimensions(),
            model_size_bytes,
            backend,
        };
        classifier.prompt_text_embeddings = classifier.run_text_embeddings(
            &classifier.prompt_input_ids,
            classifier.prompt_label_indexes.len(),
        )?;
        if classifier.prompt_text_embeddings.len()
            != classifier.prompt_label_indexes.len() * classifier.embedding_dimensions
        {
            return Err(SemanticError::Inference(format!(
                "unexpected topic prompt embedding size: {}",
                classifier.prompt_text_embeddings.len()
            )));
        }
        Ok(classifier)
    }

    fn run_text_embeddings(
        &self,
        input_ids: &[i64],
        batch_size: usize,
    ) -> Result<Vec<f32>, SemanticError> {
        let token_length = self.variant.token_length();
        let input_ids = Tensor::from_array((
            [batch_size, token_length],
            input_ids.to_vec().into_boxed_slice(),
        ))
        .map_err(inference_error)?;
        let data = match &self.graph {
            OpenClipGraph::Joint(session) => {
                let pixel_values = Tensor::from_array((
                    [1_usize, 3, SIGLIP_IMAGE_SIZE, SIGLIP_IMAGE_SIZE],
                    vec![0_f32; 3 * SIGLIP_IMAGE_SIZE * SIGLIP_IMAGE_SIZE].into_boxed_slice(),
                ))
                .map_err(inference_error)?;
                let mut session = session.lock();
                let outputs = session
                    .run(ort::inputs! {
                        "input_ids" => input_ids,
                        "pixel_values" => pixel_values,
                    })
                    .map_err(inference_error)?;
                outputs["text_embeds"]
                    .try_extract_tensor::<f32>()
                    .map_err(inference_error)
                    .map(|(_, data)| data.to_vec())?
            }
            OpenClipGraph::Split { text, .. } => {
                let mut session = text.lock();
                let output_name =
                    split_embedding_output_name(&session, "text_embeds").ok_or_else(|| {
                        SemanticError::Inference(
                            "SigLIP 2 SO400M text graph must expose text_embeds or pooler_output"
                                .into(),
                        )
                    })?;
                let outputs = session
                    .run(ort::inputs! { "input_ids" => input_ids })
                    .map_err(inference_error)?;
                outputs[output_name]
                    .try_extract_tensor::<f32>()
                    .map_err(inference_error)
                    .map(|(_, data)| data.to_vec())?
            }
        };
        if data.len() != batch_size * self.embedding_dimensions {
            return Err(SemanticError::Inference(format!(
                "unexpected text embedding size: {}; expected {}",
                data.len(),
                batch_size * self.embedding_dimensions
            )));
        }
        Ok(data)
    }

    fn run_image_embeddings(
        &self,
        images: &[PathBuf],
    ) -> Result<OpenClipImageBatch, SemanticError> {
        self.run_image_embeddings_with_prompt_ids(
            images,
            &self.prompt_input_ids,
            self.prompt_label_indexes.len(),
        )
    }

    fn run_image_embeddings_with_prompt_ids(
        &self,
        images: &[PathBuf],
        prompt_input_ids: &[i64],
        prompt_count: usize,
    ) -> Result<OpenClipImageBatch, SemanticError> {
        if prompt_count == 0 || prompt_input_ids.len() != prompt_count * self.variant.token_length()
        {
            return Err(SemanticError::InvalidInput(format!(
                "diagnostic prompt IDs have {} values for {prompt_count} prompts; expected {}",
                prompt_input_ids.len(),
                prompt_count * self.variant.token_length()
            )));
        }
        let image_count = images.len();
        let pixel_values = preprocess_open_clip_images(images, self.variant)?;
        let pixel_values = Tensor::from_array((
            [
                image_count,
                3,
                self.variant.image_size(),
                self.variant.image_size(),
            ],
            pixel_values.into_boxed_slice(),
        ))
        .map_err(inference_error)?;
        let (data, siglip_logits) = match &self.graph {
            OpenClipGraph::Joint(session) => {
                let input_ids = Tensor::from_array((
                    [prompt_count, self.variant.token_length()],
                    prompt_input_ids.to_vec().into_boxed_slice(),
                ))
                .map_err(inference_error)?;
                let mut session = session.lock();
                let outputs = session
                    .run(ort::inputs! {
                        "input_ids" => input_ids,
                        "pixel_values" => pixel_values,
                    })
                    .map_err(|error| batched_ort_inference_error(error, self.backend))?;
                let image_data = outputs["image_embeds"]
                    .try_extract_tensor::<f32>()
                    .map_err(inference_error)
                    .map(|(_, data)| data.to_vec())?;
                let (logit_shape, logits) = outputs["logits_per_image"]
                    .try_extract_tensor::<f32>()
                    .map_err(inference_error)?;
                if logit_shape.as_ref() != [image_count as i64, prompt_count as i64] {
                    return Err(SemanticError::Inference(format!(
                        "unexpected SigLIP 2 logit shape: {logit_shape:?}"
                    )));
                }
                (image_data, Some(logits.to_vec()))
            }
            OpenClipGraph::Split { vision, .. } => {
                let mut session = vision.lock();
                let output_name = split_embedding_output_name(&session, "image_embeds")
                    .ok_or_else(|| {
                        SemanticError::Inference(
                            "SigLIP 2 SO400M vision graph must expose image_embeds or pooler_output"
                                .into(),
                        )
                    })?;
                let outputs = session
                    .run(ort::inputs! { "pixel_values" => pixel_values })
                    .map_err(|error| batched_ort_inference_error(error, self.backend))?;
                let image_data = outputs[output_name]
                    .try_extract_tensor::<f32>()
                    .map_err(inference_error)
                    .map(|(_, data)| data.to_vec())?;
                (image_data, None)
            }
        };
        if data.len() != image_count * self.embedding_dimensions {
            return Err(SemanticError::Inference(format!(
                "unexpected image embedding size: {}; expected {}",
                data.len(),
                image_count * self.embedding_dimensions
            )));
        }
        Ok(OpenClipImageBatch {
            embeddings: data,
            siglip_logits,
        })
    }

    /// Score exact prompt text with the bundled SigLIP 2 Base joint graph.
    /// This diagnostic path is CPU-only and does not alter the production
    /// prompt ensemble used by `classify_batch`.
    pub fn diagnostic_siglip2_prompt_scores(
        &self,
        images: &[PathBuf],
        prompt_texts: &[String],
    ) -> Result<Vec<Vec<Siglip2PromptDiagnosticScore>>, SemanticError> {
        if !matches!(self.variant, OpenClipVariant::Siglip2Base) {
            return Err(SemanticError::InvalidInput(
                "prompt-bank diagnostics require SigLIP 2 Base".into(),
            ));
        }
        if self.backend != ExecutionBackend::Cpu {
            return Err(SemanticError::BackendUnavailable(self.backend));
        }
        if images.is_empty() {
            return Ok(Vec::new());
        }
        if prompt_texts.is_empty() || prompt_texts.iter().any(|prompt| prompt.trim().is_empty()) {
            return Err(SemanticError::InvalidInput(
                "prompt-bank diagnostics require non-empty exact prompt text".into(),
            ));
        }

        let (prompt_input_ids, _) =
            tokenize_texts_with_length(&self.tokenizer, prompt_texts, self.variant.token_length())?;
        let image_batch = self.run_image_embeddings_with_prompt_ids(
            images,
            &prompt_input_ids,
            prompt_texts.len(),
        )?;
        let logits = image_batch.siglip_logits.ok_or_else(|| {
            SemanticError::Inference(
                "SigLIP 2 Base prompt-bank diagnostic requires logits_per_image".into(),
            )
        })?;
        Ok(logits
            .chunks_exact(prompt_texts.len())
            .map(|row| {
                row.iter()
                    .map(|logit| Siglip2PromptDiagnosticScore {
                        logit: *logit,
                        sigmoid: sigmoid(*logit),
                    })
                    .collect()
            })
            .collect())
    }

    /// Verify that exact diagnostic prompt text tokenizes to the same input
    /// IDs as the current production SigLIP 2 Base prompt ensemble.
    pub fn diagnostic_siglip2_prompts_match_production(
        &self,
        prompt_texts: &[String],
    ) -> Result<bool, SemanticError> {
        if !matches!(self.variant, OpenClipVariant::Siglip2Base) {
            return Err(SemanticError::InvalidInput(
                "production prompt comparison requires SigLIP 2 Base".into(),
            ));
        }
        let (production_input_ids, _, _) =
            tokenize_topic_prompts_for_variant(&self.tokenizer, self.variant)?;
        let (diagnostic_input_ids, _) =
            tokenize_texts_with_length(&self.tokenizer, prompt_texts, self.variant.token_length())?;
        Ok(production_input_ids == diagnostic_input_ids)
    }
}

impl SemanticClassifier for OpenVocabularyClipClassifier {
    fn metadata(&self) -> ModelMetadata {
        let topic_model = self.variant.topic_model();
        let (model_sha256, license) = match self.variant {
            OpenClipVariant::Siglip2Base => (SIGLIP2_MODEL_SHA256, "Apache-2.0"),
            OpenClipVariant::Siglip2So400m14_384 => {
                (SIGLIP2_SO400M14_384_VISION_SHA256, "Apache-2.0")
            }
            OpenClipVariant::MobileclipS0 => (MOBILECLIP_VISION_SHA256, "Apple AMLR 2.0"),
        };
        ModelMetadata {
            name: topic_model.model_name().into(),
            version: topic_model.version().into(),
            analysis_version: topic_model.analysis_version().into(),
            license: Some(license.into()),
            installed: true,
            model_size_bytes: Some(self.model_size_bytes),
            model_sha256: Some(model_sha256.into()),
            supported_backends: model_backends(),
        }
    }

    fn status(&self) -> SemanticRuntimeStatus {
        let metadata = self.metadata();
        let message = if self.variant.primary_labels_enabled() {
            format!(
                "{} 已通过完整性校验，可用于摄影题材候选和本地文本/相似搜索。",
                self.variant.topic_model().display_name()
            )
        } else {
            format!(
                "{} 已通过完整性校验；当前 profile 仅提供向量与候选证据，未启用主主题标签（需摄影校准）。",
                self.variant.topic_model().display_name()
            )
        };
        SemanticRuntimeStatus {
            status: "ready".into(),
            message,
            model: metadata.clone(),
            topic_model: Some(metadata),
            selected_backend: Some(self.backend),
        }
    }

    fn encode_text(&self, queries: &[String]) -> Result<Vec<Vec<f32>>, SemanticError> {
        if queries.is_empty() {
            return Ok(Vec::new());
        }
        let prompts = queries
            .iter()
            .map(|query| match self.variant {
                OpenClipVariant::Siglip2Base | OpenClipVariant::Siglip2So400m14_384 => {
                    format!("This is a photo of {query}.")
                }
                OpenClipVariant::MobileclipS0 => format!("a photo of {query}"),
            })
            .collect::<Vec<_>>();
        let (input_ids, _) =
            tokenize_texts_with_length(&self.tokenizer, &prompts, self.variant.token_length())?;
        let data = self.run_text_embeddings(&input_ids, prompts.len())?;
        Ok(data
            .chunks_exact(self.embedding_dimensions)
            .map(|embedding| embedding.to_vec())
            .collect())
    }

    fn classify_batch(
        &self,
        images: &[PathBuf],
        backend: ExecutionBackend,
    ) -> Result<Vec<SemanticAnalysisOutput>, SemanticError> {
        if !backend_matches(self.backend, backend) {
            return Err(SemanticError::BackendUnavailable(backend));
        }
        if images.is_empty() {
            return Ok(Vec::new());
        }
        let image_batch = self.run_image_embeddings(images)?;
        let prompt_count = self.prompt_label_indexes.len();
        let mut results = Vec::with_capacity(images.len());
        for image_index in 0..images.len() {
            let start = image_index * self.embedding_dimensions;
            let embedding =
                image_batch.embeddings[start..start + self.embedding_dimensions].to_vec();
            let prompt_scores = if let Some(logits) = image_batch.siglip_logits.as_ref() {
                logits[image_index * prompt_count..(image_index + 1) * prompt_count]
                    .iter()
                    .map(|logit| sigmoid(*logit))
                    .collect::<Vec<_>>()
            } else {
                let cosine_scores = (0..prompt_count)
                    .map(|prompt_index| {
                        let text_start = prompt_index * self.embedding_dimensions;
                        cosine_similarity(
                            &embedding,
                            &self.prompt_text_embeddings
                                [text_start..text_start + self.embedding_dimensions],
                        )
                    })
                    .collect::<Vec<_>>();
                match self.variant {
                    OpenClipVariant::MobileclipS0 => softmax(
                        &cosine_scores
                            .iter()
                            .map(|score| score * 100.0)
                            .collect::<Vec<_>>(),
                    ),
                    OpenClipVariant::Siglip2Base | OpenClipVariant::Siglip2So400m14_384 => {
                        cosine_scores
                    }
                }
            };
            let scores =
                topics::aggregate_prompt_scores(&prompt_scores, &self.prompt_label_indexes);
            results.push(SemanticAnalysisOutput {
                predictions: if self.variant.primary_labels_enabled() {
                    select_topic_predictions(&scores)
                } else {
                    Vec::new()
                },
                embedding,
                raw_similarities: rank_topic_similarities(&scores),
            });
        }
        Ok(results)
    }
}

fn load_topic_classifier(
    topic_model: TopicModelKind,
    model_dir: &Path,
    runtime_path: &Path,
    backend: ExecutionBackend,
) -> Result<Box<dyn SemanticClassifier>, SemanticError> {
    match topic_model {
        TopicModelKind::Tinyclip => Ok(Box::new(TinyClipClassifier::load_with_backend(
            model_dir,
            runtime_path,
            backend,
        )?)),
        TopicModelKind::Siglip2Base
        | TopicModelKind::Siglip2So400m14_384
        | TopicModelKind::MobileclipS0 => {
            // Each profile lives in its own sibling directory next to the
            // bundled Base directory; never read another profile's weights.
            let topic_model_dir = topic_model_resource_dir(model_dir, topic_model);
            Ok(Box::new(OpenVocabularyClipClassifier::load_with_backend(
                topic_model,
                &topic_model_dir,
                runtime_path,
                backend,
            )?))
        }
    }
}

fn build_optimized_session(
    model_path: &Path,
    model_name: &str,
    backend: ExecutionBackend,
) -> Result<Session, SemanticError> {
    let mut builder = build_session_builder(model_name, backend)?;
    builder.commit_from_file(model_path).map_err(|error| {
        SemanticError::Inference(format!("could not load {model_name} ONNX graph: {error}"))
    })
}

fn validate_siglip2_model_contract(session: &Session) -> Result<(), SemanticError> {
    let input_names = session
        .inputs()
        .iter()
        .map(|input| input.name())
        .collect::<Vec<_>>();
    let output_names = session
        .outputs()
        .iter()
        .map(|output| output.name())
        .collect::<Vec<_>>();
    for name in ["input_ids", "pixel_values"] {
        if !input_names.contains(&name) {
            return Err(SemanticError::Inference(format!(
                "SigLIP 2 model input is missing: {name}"
            )));
        }
    }
    for name in ["image_embeds", "text_embeds", "logits_per_image"] {
        if !output_names.contains(&name) {
            return Err(SemanticError::Inference(format!(
                "SigLIP 2 model output is missing: {name}"
            )));
        }
    }
    Ok(())
}

fn validate_mobileclip_vision_contract(session: &Session) -> Result<(), SemanticError> {
    let input_names = session
        .inputs()
        .iter()
        .map(|input| input.name())
        .collect::<Vec<_>>();
    let output_names = session
        .outputs()
        .iter()
        .map(|output| output.name())
        .collect::<Vec<_>>();
    if !input_names.contains(&"pixel_values") || !output_names.contains(&"image_embeds") {
        return Err(SemanticError::Inference(
            "MobileCLIP vision graph must expose pixel_values and image_embeds".into(),
        ));
    }
    Ok(())
}

fn validate_siglip2_split_vision_contract(session: &Session) -> Result<(), SemanticError> {
    let input_names = session
        .inputs()
        .iter()
        .map(|input| input.name())
        .collect::<Vec<_>>();
    if !input_names.contains(&"pixel_values")
        || split_embedding_output_name(session, "image_embeds").is_none()
    {
        return Err(SemanticError::Inference(
            "SigLIP 2 SO400M vision graph must expose pixel_values and image_embeds or pooler_output"
                .into(),
        ));
    }
    Ok(())
}

fn validate_siglip2_split_text_contract(session: &Session) -> Result<(), SemanticError> {
    let input_names = session
        .inputs()
        .iter()
        .map(|input| input.name())
        .collect::<Vec<_>>();
    if !input_names.contains(&"input_ids")
        || split_embedding_output_name(session, "text_embeds").is_none()
    {
        return Err(SemanticError::Inference(
            "SigLIP 2 SO400M text graph must expose input_ids and text_embeds or pooler_output"
                .into(),
        ));
    }
    Ok(())
}

/// Split SigLIP 2 towers are exported from `Siglip2Model`, whose pooled
/// features are named `pooler_output`. Older exports expose the projected
/// `image_embeds` / `text_embeds` names instead, so both are accepted.
fn split_embedding_output_name(session: &Session, preferred: &'static str) -> Option<&'static str> {
    let names = session
        .outputs()
        .iter()
        .map(|output| output.name())
        .collect::<Vec<_>>();
    if names.contains(&preferred) {
        Some(preferred)
    } else if names.contains(&"pooler_output") {
        Some("pooler_output")
    } else {
        None
    }
}

fn validate_mobileclip_text_contract(session: &Session) -> Result<(), SemanticError> {
    let input_names = session
        .inputs()
        .iter()
        .map(|input| input.name())
        .collect::<Vec<_>>();
    let output_names = session
        .outputs()
        .iter()
        .map(|output| output.name())
        .collect::<Vec<_>>();
    if !input_names.contains(&"input_ids") || !output_names.contains(&"text_embeds") {
        return Err(SemanticError::Inference(
            "MobileCLIP text graph must expose input_ids and text_embeds".into(),
        ));
    }
    Ok(())
}

fn validate_places365_model_contract(session: &Session) -> Result<(String, String), SemanticError> {
    let input_name = session
        .inputs()
        .first()
        .map(|input| input.name().to_owned())
        .ok_or_else(|| SemanticError::Inference("Places365 model has no input".into()))?;
    let output_name = session
        .outputs()
        .first()
        .map(|output| output.name().to_owned())
        .ok_or_else(|| SemanticError::Inference("Places365 model has no output".into()))?;
    Ok((input_name, output_name))
}

fn load_places365_categories(path: &Path) -> Result<Vec<String>, SemanticError> {
    let content = std::fs::read_to_string(path)
        .map_err(|error| SemanticError::Integrity(format!("{}: {error}", path.display())))?;
    let categories = content
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .map(|label| {
            label
                .strip_prefix('/')
                .and_then(|value| value.split_once('/').map(|(_, leaf)| leaf))
                .unwrap_or(label)
                .to_owned()
        })
        .collect::<Vec<_>>();
    if categories.len() != places365::PLACES365_LEAF_COUNT {
        return Err(SemanticError::Integrity(format!(
            "{} contains {} categories; expected {}",
            path.display(),
            categories.len(),
            places365::PLACES365_LEAF_COUNT
        )));
    }
    Ok(categories)
}

fn load_places365_io(path: &Path) -> Result<Vec<bool>, SemanticError> {
    let content = std::fs::read_to_string(path)
        .map_err(|error| SemanticError::Integrity(format!("{}: {error}", path.display())))?;
    content
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let value = line
                .split_whitespace()
                .last()
                .ok_or_else(|| SemanticError::Integrity(format!("invalid IO label: {line}")))?
                .parse::<u8>()
                .map_err(|error| {
                    SemanticError::Integrity(format!("invalid IO label {line}: {error}"))
                })?;
            match value {
                1 => Ok(false),
                2 => Ok(true),
                _ => Err(SemanticError::Integrity(format!(
                    "IO label must be 1 (indoor) or 2 (outdoor): {line}"
                ))),
            }
        })
        .collect()
}

fn preprocess_places365_images(images: &[PathBuf]) -> Result<Vec<f32>, SemanticError> {
    let mut values =
        Vec::with_capacity(images.len() * 3 * PLACES365_IMAGE_SIZE * PLACES365_IMAGE_SIZE);
    for path in images {
        let image = crate::imaging::load_analysis_thumbnail(path)
            .map_err(|error| SemanticError::InvalidInput(format!("{}: {error}", path.display())))?;
        if image.width() == 0 || image.height() == 0 {
            return Err(SemanticError::InvalidInput(format!(
                "image has zero dimensions: {}",
                path.display()
            )));
        }
        // The official ResNet-18 Places365 preprocessing resizes to 256x256
        // and takes the centered 224x224 crop.
        let resized = image::imageops::resize(&image, 256, 256, FilterType::CatmullRom);
        let offset = ((256 - PLACES365_IMAGE_SIZE) / 2) as u32;
        let cropped = image::imageops::crop_imm(
            &resized,
            offset,
            offset,
            PLACES365_IMAGE_SIZE as u32,
            PLACES365_IMAGE_SIZE as u32,
        )
        .to_image();
        for channel in 0..3 {
            for pixel in cropped.pixels() {
                let normalized = (f32::from(pixel[channel]) / 255.0
                    - PLACES365_IMAGE_MEAN[channel])
                    / PLACES365_IMAGE_STD[channel];
                values.push(normalized);
            }
        }
    }
    Ok(values)
}

fn softmax(values: &[f32]) -> Vec<f32> {
    let maximum = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut probabilities = values
        .iter()
        .map(|value| (*value - maximum).exp())
        .collect::<Vec<_>>();
    let total = probabilities.iter().sum::<f32>();
    if total > f32::EPSILON {
        for probability in &mut probabilities {
            *probability /= total;
        }
    }
    probabilities
}

fn select_places365_environment(
    probabilities: &[f32],
    outdoor_by_leaf: &[bool],
) -> Option<(&'static str, f32)> {
    let mut ranked = probabilities.iter().enumerate().collect::<Vec<_>>();
    ranked.sort_by(|left, right| right.1.total_cmp(left.1).then(left.0.cmp(&right.0)));
    let mut indoor = 0.0_f32;
    let mut outdoor = 0.0_f32;
    for (index, probability) in ranked.into_iter().take(10) {
        if outdoor_by_leaf.get(index).copied().unwrap_or(false) {
            outdoor += probability;
        } else {
            indoor += probability;
        }
    }
    let total = indoor + outdoor;
    if total <= f32::EPSILON {
        return None;
    }
    let outdoor_ratio = outdoor / total;
    if outdoor_ratio >= 0.65 {
        Some(("outdoor", outdoor_ratio))
    } else if outdoor_ratio <= 0.35 {
        Some(("indoor", 1.0 - outdoor_ratio))
    } else {
        None
    }
}

fn places365_raw_similarities(
    probabilities: &[f32],
    categories: &[String],
    leaf_cluster_indexes: &[usize],
) -> Vec<SemanticSimilarity> {
    let mut ranked = probabilities.iter().enumerate().collect::<Vec<_>>();
    ranked.sort_by(|left, right| right.1.total_cmp(left.1).then(left.0.cmp(&right.0)));
    ranked
        .into_iter()
        .take(MAX_PLACES365_RAW_CANDIDATES)
        .filter_map(|(index, probability)| {
            let cluster = places365::SCENE_CLUSTERS.get(*leaf_cluster_indexes.get(index)?)?;
            Some(SemanticSimilarity {
                label_id: categories.get(index)?.clone(),
                // Raw leaf IDs stay internal.  The visible explanation uses
                // the Chinese product cluster name instead of an English ID.
                display_name: cluster.display_name.into(),
                category_group: "places365_leaf".into(),
                similarity: *probability,
                threshold: 0.0,
            })
        })
        .collect()
}

fn merge_raw_similarities(
    topic_output: Option<&SemanticAnalysisOutput>,
    places365_candidates: Vec<SemanticSimilarity>,
) -> Vec<SemanticSimilarity> {
    let mut candidates = topic_output
        .map(|output| output.raw_similarities.clone())
        .unwrap_or_default();
    candidates.extend(places365_candidates);
    candidates.sort_by(|left, right| {
        right
            .similarity
            .total_cmp(&left.similarity)
            .then(left.label_id.cmp(&right.label_id))
    });
    candidates
}

pub(crate) fn merge_topic_and_environment_predictions(
    topic_output: Option<&SemanticAnalysisOutput>,
    environment: Option<(&'static str, f32)>,
) -> Vec<SemanticPrediction> {
    // The topic adapter is the only source allowed to produce a photographer
    // facing primary. Places365 contributes context only; its leaf-level
    // evidence is retained separately in raw_similarities below. Filter
    // against exact active IDs here so legacy canonical aliases remain
    // readable from storage but cannot become newly produced topics.
    let mut predictions: Vec<SemanticPrediction> = topic_output
        .map(|output| {
            output
                .predictions
                .iter()
                .filter(|prediction| {
                    prediction.category_group == "scene"
                        && prediction.is_primary
                        && topics::label_index(&prediction.label_id).is_some()
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    if let Some((label_id, score)) = environment {
        predictions.push(SemanticPrediction {
            label_id: label_id.into(),
            display_name: known_display_name_for_label_id(label_id)
                .unwrap_or("环境")
                .into(),
            category_group: "context".into(),
            similarity: score,
            threshold: 0.55,
            is_primary: false,
        });
    }
    predictions
}

pub(crate) fn initialize_ort(runtime_path: &Path) -> Result<(), SemanticError> {
    let shared_runtime = runtime_path
        .parent()
        .ok_or_else(|| {
            SemanticError::Inference("ONNX Runtime path has no parent directory".into())
        })?
        .join("onnxruntime_providers_shared.dll");
    verify_sha256(&shared_runtime, RUNTIME_SHARED_SHA256)?;
    let shared_runtime = shared_runtime.canonicalize().map_err(|error| {
        SemanticError::Inference(format!(
            "could not locate ONNX Runtime shared provider: {error}"
        ))
    })?;
    // `ort`'s dynamic loader only loads the main runtime DLL. DirectML and
    // other provider helpers are resolved by filename later, so preload the
    // verified sibling explicitly to keep the provider/runtime pair bound to
    // the same application-owned resource directory.
    ort::util::preload_dylib(&shared_runtime).map_err(|error| {
        SemanticError::Inference(format!(
            "could not preload ONNX Runtime shared provider: {error}"
        ))
    })?;
    let canonical = runtime_path.canonicalize().map_err(|error| {
        SemanticError::Inference(format!("could not locate ONNX Runtime: {error}"))
    })?;
    let result = ORT_RUNTIME.get_or_init(|| {
        let builder = ort::init_from(&canonical).map_err(|error| error.to_string())?;
        let _created = builder.with_name("PhotoOrganizer").commit();
        Ok(canonical.clone())
    });
    match result {
        Ok(loaded) if loaded == &canonical => Ok(()),
        Ok(loaded) => Err(SemanticError::Inference(format!(
            "ONNX Runtime was already initialized from {}",
            loaded.display()
        ))),
        Err(error) => Err(SemanticError::Inference(format!(
            "could not initialize ONNX Runtime: {error}"
        ))),
    }
}

fn validate_model_contract(session: &Session) -> Result<(), SemanticError> {
    let input_names = session
        .inputs()
        .iter()
        .map(|input| input.name())
        .collect::<Vec<_>>();
    let output_names = session
        .outputs()
        .iter()
        .map(|output| output.name())
        .collect::<Vec<_>>();
    for name in ["input_ids", "pixel_values", "attention_mask"] {
        if !input_names.contains(&name) {
            return Err(SemanticError::Inference(format!(
                "model input is missing: {name}"
            )));
        }
    }
    for name in ["image_embeds", "text_embeds"] {
        if !output_names.contains(&name) {
            return Err(SemanticError::Inference(format!(
                "model output is missing: {name}"
            )));
        }
    }
    Ok(())
}

pub(crate) fn verify_sha256(path: &Path, expected: &str) -> Result<(), SemanticError> {
    let mut file = File::open(path)
        .map_err(|error| SemanticError::Integrity(format!("{}: {error}", path.display())))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let bytes = file
            .read(&mut buffer)
            .map_err(|error| SemanticError::Integrity(error.to_string()))?;
        if bytes == 0 {
            break;
        }
        hasher.update(&buffer[..bytes]);
    }
    let actual = format!("{:x}", hasher.finalize());
    if actual == expected {
        Ok(())
    } else {
        Err(SemanticError::Integrity(format!(
            "{} expected {expected}, received {actual}",
            path.display()
        )))
    }
}

fn verify_optional_sha256(path: &Path, expected: Option<&str>) -> Result<(), SemanticError> {
    match expected {
        Some(expected) => verify_sha256(path, expected),
        None => File::open(path)
            .map(|_| ())
            .map_err(|error| SemanticError::Integrity(format!("{}: {error}", path.display()))),
    }
}

type TokenizedTopicPrompts = (Vec<i64>, Vec<i64>, Vec<usize>);

fn tokenize_topic_prompts(tokenizer: &Tokenizer) -> Result<TokenizedTopicPrompts, SemanticError> {
    tokenize_topic_prompts_with_config(tokenizer, TOKEN_LENGTH)
}

fn tokenize_topic_prompts_with_config(
    tokenizer: &Tokenizer,
    token_length: usize,
) -> Result<TokenizedTopicPrompts, SemanticError> {
    tokenize_topic_prompts_for_template(tokenizer, token_length, None)
}

fn tokenize_topic_prompts_for_variant(
    tokenizer: &Tokenizer,
    variant: OpenClipVariant,
) -> Result<TokenizedTopicPrompts, SemanticError> {
    let template = match variant {
        OpenClipVariant::Siglip2Base | OpenClipVariant::Siglip2So400m14_384 => {
            Some("This is a photo of {label}.")
        }
        OpenClipVariant::MobileclipS0 => None,
    };
    tokenize_topic_prompts_for_template(tokenizer, variant.token_length(), template)
}

fn tokenize_topic_prompts_for_template(
    tokenizer: &Tokenizer,
    token_length: usize,
    template: Option<&str>,
) -> Result<TokenizedTopicPrompts, SemanticError> {
    let specs = topics::prompt_specs();
    let prompts = specs
        .iter()
        .map(|spec| {
            template
                .map(|template| template.replace("{label}", spec.prompt))
                .unwrap_or_else(|| spec.prompt.to_string())
        })
        .collect::<Vec<_>>();
    let label_indexes = specs
        .iter()
        .map(|spec| spec.label_index)
        .collect::<Vec<_>>();
    let (input_ids, attention_mask) =
        tokenize_texts_with_length(tokenizer, &prompts, token_length)?;
    Ok((input_ids, attention_mask, label_indexes))
}

fn tokenize_texts<S: AsRef<str>>(
    tokenizer: &Tokenizer,
    prompts: &[S],
) -> Result<(Vec<i64>, Vec<i64>), SemanticError> {
    tokenize_texts_with_length(tokenizer, prompts, TOKEN_LENGTH)
}

fn tokenize_texts_with_length<S: AsRef<str>>(
    tokenizer: &Tokenizer,
    prompts: &[S],
    token_length: usize,
) -> Result<(Vec<i64>, Vec<i64>), SemanticError> {
    let encodings = tokenizer
        .encode_batch(
            prompts
                .iter()
                .map(|prompt| prompt.as_ref().to_string())
                .collect::<Vec<_>>(),
            true,
        )
        .map_err(|error| SemanticError::Inference(format!("tokenization failed: {error}")))?;
    let mut input_ids = Vec::with_capacity(prompts.len() * token_length);
    let mut attention_mask = Vec::with_capacity(prompts.len() * token_length);
    for encoding in encodings {
        if encoding.len() != token_length {
            return Err(SemanticError::Inference(format!(
                "tokenizer returned {} tokens; expected {token_length}",
                encoding.len(),
            )));
        }
        input_ids.extend(encoding.get_ids().iter().map(|value| i64::from(*value)));
        attention_mask.extend(
            encoding
                .get_attention_mask()
                .iter()
                .map(|value| i64::from(*value)),
        );
    }
    Ok((input_ids, attention_mask))
}

fn preprocess_images(images: &[PathBuf]) -> Result<Vec<f32>, SemanticError> {
    let mut values = Vec::with_capacity(images.len() * 3 * IMAGE_SIZE * IMAGE_SIZE);
    for path in images {
        let image = crate::imaging::load_analysis_thumbnail(path)
            .map_err(|error| SemanticError::InvalidInput(format!("{}: {error}", path.display())))?;
        let shortest = image.width().min(image.height());
        if shortest == 0 {
            return Err(SemanticError::InvalidInput(format!(
                "image has zero dimensions: {}",
                path.display()
            )));
        }
        let scale = IMAGE_SIZE as f64 / f64::from(shortest);
        let resized_width = (f64::from(image.width()) * scale)
            .round()
            .max(IMAGE_SIZE as f64) as u32;
        let resized_height = (f64::from(image.height()) * scale)
            .round()
            .max(IMAGE_SIZE as f64) as u32;
        let resized = image::imageops::resize(
            &image,
            resized_width,
            resized_height,
            FilterType::CatmullRom,
        );
        let left = (resized_width - IMAGE_SIZE as u32) / 2;
        let top = (resized_height - IMAGE_SIZE as u32) / 2;
        let cropped =
            image::imageops::crop_imm(&resized, left, top, IMAGE_SIZE as u32, IMAGE_SIZE as u32)
                .to_image();
        for channel in 0..3 {
            for pixel in cropped.pixels() {
                let normalized =
                    (f32::from(pixel[channel]) / 255.0 - IMAGE_MEAN[channel]) / IMAGE_STD[channel];
                values.push(normalized);
            }
        }
    }
    Ok(values)
}

fn preprocess_open_clip_images(
    images: &[PathBuf],
    variant: OpenClipVariant,
) -> Result<Vec<f32>, SemanticError> {
    let image_size = variant.image_size() as u32;
    let mut values =
        Vec::with_capacity(images.len() * 3 * variant.image_size() * variant.image_size());
    for path in images {
        let image = crate::imaging::load_analysis_thumbnail(path)
            .map_err(|error| SemanticError::InvalidInput(format!("{}: {error}", path.display())))?;
        if image.width() == 0 || image.height() == 0 {
            return Err(SemanticError::InvalidInput(format!(
                "image has zero dimensions: {}",
                path.display()
            )));
        }
        let cropped = match variant {
            OpenClipVariant::Siglip2Base => resize_siglip2_base_bilinear_compatible(&image),
            OpenClipVariant::Siglip2So400m14_384 => {
                image::imageops::resize(&image, image_size, image_size, FilterType::CatmullRom)
            }
            OpenClipVariant::MobileclipS0 => {
                let shortest = image.width().min(image.height());
                let scale = f64::from(image_size) / f64::from(shortest);
                let resized_width = (f64::from(image.width()) * scale)
                    .round()
                    .max(f64::from(image_size)) as u32;
                let resized_height = (f64::from(image.height()) * scale)
                    .round()
                    .max(f64::from(image_size)) as u32;
                let resized = image::imageops::resize(
                    &image,
                    resized_width,
                    resized_height,
                    FilterType::CatmullRom,
                );
                let left = (resized_width - image_size) / 2;
                let top = (resized_height - image_size) / 2;
                image::imageops::crop_imm(&resized, left, top, image_size, image_size).to_image()
            }
        };
        for channel in 0..3 {
            for pixel in cropped.pixels() {
                let value = f32::from(pixel[channel]) / 255.0;
                let value = match variant {
                    OpenClipVariant::Siglip2Base | OpenClipVariant::Siglip2So400m14_384 => {
                        (value - 0.5) / 0.5
                    }
                    OpenClipVariant::MobileclipS0 => value,
                };
                values.push(value);
            }
        }
    }
    Ok(values)
}

/// Resize SigLIP 2 Base's bounded RGB thumbnail to the configured 224 square
/// using the image crate's separable linear (Triangle) filter. This matches
/// Pillow BILINEAR's kernel family within the measured preprocessing tolerance;
/// it is not a claim of byte-for-byte Pillow equivalence.
fn resize_siglip2_base_bilinear_compatible(image: &image::RgbImage) -> image::RgbImage {
    image::imageops::resize(
        image,
        SIGLIP_IMAGE_SIZE as u32,
        SIGLIP_IMAGE_SIZE as u32,
        FilterType::Triangle,
    )
}

fn cosine_similarity(left: &[f32], right: &[f32]) -> f32 {
    let mut dot = 0.0_f32;
    let mut left_norm = 0.0_f32;
    let mut right_norm = 0.0_f32;
    for (left, right) in left.iter().zip(right) {
        dot += left * right;
        left_norm += left * left;
        right_norm += right * right;
    }
    let denominator = left_norm.sqrt() * right_norm.sqrt();
    if denominator <= f32::EPSILON {
        0.0
    } else {
        dot / denominator
    }
}

fn sigmoid(value: f32) -> f32 {
    if value >= 0.0 {
        1.0 / (1.0 + (-value).exp())
    } else {
        let exponential = value.exp();
        exponential / (1.0 + exponential)
    }
}

fn select_topic_predictions(scores: &[f32]) -> Vec<SemanticPrediction> {
    let Some((index, similarity)) = topics::select_active_primary(scores) else {
        return Vec::new();
    };
    let label = &topics::TOPIC_LABELS[index];
    vec![SemanticPrediction {
        label_id: label.id.into(),
        display_name: label.display_name.into(),
        category_group: "scene".into(),
        similarity,
        threshold: label.threshold,
        is_primary: true,
    }]
}

fn rank_topic_similarities(scores: &[f32]) -> Vec<SemanticSimilarity> {
    let mut ranked = scores
        .iter()
        .enumerate()
        .filter_map(|(index, similarity)| {
            topics::TOPIC_LABELS
                .get(index)
                .map(|label| SemanticSimilarity {
                    label_id: label.id.into(),
                    display_name: label.display_name.into(),
                    category_group: "topic_candidate".into(),
                    similarity: *similarity,
                    threshold: label.threshold,
                })
        })
        .collect::<Vec<_>>();
    ranked.sort_by(|left, right| {
        right
            .similarity
            .total_cmp(&left.similarity)
            .then(left.label_id.cmp(&right.label_id))
    });
    ranked.truncate(topics::MAX_RAW_CANDIDATES);
    ranked
}

pub(crate) fn cpu_thread_count() -> usize {
    std::thread::available_parallelism()
        .map(|value| value.get().clamp(1, 8))
        .unwrap_or(1)
}

pub(crate) fn inference_error(error: impl std::fmt::Display) -> SemanticError {
    SemanticError::Inference(error.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkReport {
    pub schema_version: u32,
    pub requested_model: String,
    pub model: ModelMetadata,
    pub backend: ExecutionBackend,
    pub batch_size: usize,
    pub warmup_sample_count: usize,
    pub measured_batch_count: usize,
    pub failed_batch_count: usize,
    pub sample_count: usize,
    pub failure_count: usize,
    pub mean_latency_ms: Option<f64>,
    pub p50_latency_ms: Option<f64>,
    pub p95_latency_ms: Option<f64>,
    pub throughput_per_second: Option<f64>,
    pub peak_memory_bytes: Option<u64>,
    pub sample_predictions: Vec<BenchmarkSamplePrediction>,
    pub status: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkSamplePrediction {
    pub path: String,
    pub labels: Vec<SemanticPrediction>,
    pub raw_similarities: Vec<SemanticSimilarity>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct BenchmarkOptions {
    pub warmup_batches: usize,
}

pub fn benchmark_classifier(
    classifier: &dyn SemanticClassifier,
    requested_model: impl Into<String>,
    images: &[PathBuf],
    backend: ExecutionBackend,
    batch_size: usize,
) -> BenchmarkReport {
    benchmark_classifier_with_options(
        classifier,
        requested_model,
        images,
        backend,
        batch_size,
        BenchmarkOptions::default(),
    )
}

pub fn benchmark_classifier_with_options(
    classifier: &dyn SemanticClassifier,
    requested_model: impl Into<String>,
    images: &[PathBuf],
    backend: ExecutionBackend,
    batch_size: usize,
    options: BenchmarkOptions,
) -> BenchmarkReport {
    let requested_model = requested_model.into();
    let backend = classifier.status().selected_backend.unwrap_or(backend);
    let metadata = classifier.metadata();
    let batch_size = batch_size.max(1);
    if !metadata.installed {
        return unavailable_benchmark(requested_model, metadata, backend, batch_size, images.len());
    }

    let warmup_sample_count = options
        .warmup_batches
        .saturating_mul(batch_size)
        .min(images.len());
    let mut warmup_error = None;
    let mut failed_batch_count = 0;
    for batch in images[..warmup_sample_count].chunks(batch_size) {
        match classifier.classify_batch(batch, backend) {
            Ok(outputs) if outputs.len() == batch.len() => {}
            Ok(outputs) => {
                failed_batch_count += 1;
                warmup_error.get_or_insert(format!(
                    "warm-up returned {} results for {} images",
                    outputs.len(),
                    batch.len()
                ));
            }
            Err(error) => {
                failed_batch_count += 1;
                warmup_error.get_or_insert(error.to_string());
            }
        }
    }

    let overall_start = Instant::now();
    let mut batch_latencies = Vec::new();
    let mut failure_count = 0;
    let mut measured_batch_count = 0;
    let mut first_error = warmup_error;
    let mut sample_predictions = Vec::new();
    for batch in images.chunks(batch_size) {
        measured_batch_count += 1;
        let start = Instant::now();
        match classifier.classify_batch(batch, backend) {
            Ok(results) if results.len() == batch.len() => {
                for (path, result) in batch.iter().zip(results).take(8 - sample_predictions.len()) {
                    sample_predictions.push(BenchmarkSamplePrediction {
                        path: path.to_string_lossy().into_owned(),
                        labels: result.predictions,
                        raw_similarities: result.raw_similarities,
                    });
                }
            }
            Ok(outputs) => {
                failure_count += batch.len();
                failed_batch_count += 1;
                first_error.get_or_insert(format!(
                    "classifier returned {} outputs for {} inputs",
                    outputs.len(),
                    batch.len()
                ));
            }
            Err(error) => {
                failure_count += batch.len();
                failed_batch_count += 1;
                first_error.get_or_insert(error.to_string());
            }
        }
        batch_latencies.push(start.elapsed().as_secs_f64() * 1000.0 / batch.len() as f64);
    }
    batch_latencies.sort_by(f64::total_cmp);
    let elapsed = overall_start.elapsed().as_secs_f64();
    let has_errors = failure_count > 0 || first_error.is_some();
    BenchmarkReport {
        schema_version: 3,
        requested_model,
        model: metadata,
        backend,
        batch_size,
        warmup_sample_count,
        measured_batch_count,
        failed_batch_count,
        sample_count: images.len(),
        failure_count,
        mean_latency_ms: (!batch_latencies.is_empty())
            .then(|| batch_latencies.iter().sum::<f64>() / batch_latencies.len() as f64),
        p50_latency_ms: percentile(&batch_latencies, 0.50),
        p95_latency_ms: percentile(&batch_latencies, 0.95),
        throughput_per_second: (elapsed > 0.0).then_some(images.len() as f64 / elapsed),
        peak_memory_bytes: None,
        sample_predictions,
        status: if has_errors {
            "completed_with_errors"
        } else {
            "completed"
        }
        .into(),
        error: first_error,
    }
}

fn unavailable_benchmark(
    requested_model: String,
    metadata: ModelMetadata,
    backend: ExecutionBackend,
    batch_size: usize,
    sample_count: usize,
) -> BenchmarkReport {
    BenchmarkReport {
        schema_version: 3,
        requested_model,
        model: metadata,
        backend,
        batch_size,
        warmup_sample_count: 0,
        measured_batch_count: 0,
        failed_batch_count: 0,
        sample_count,
        failure_count: sample_count,
        mean_latency_ms: None,
        p50_latency_ms: None,
        p95_latency_ms: None,
        throughput_per_second: None,
        peak_memory_bytes: None,
        sample_predictions: Vec::new(),
        status: "model_unavailable".into(),
        error: Some("semantic model is not installed or enabled".into()),
    }
}

fn percentile(values: &[f64], quantile: f64) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let index = ((values.len() - 1) as f64 * quantile).ceil() as usize;
    values.get(index).copied()
}

pub fn discover_benchmark_images(root: &Path) -> Vec<PathBuf> {
    walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| entry.into_path())
        .filter(|path| {
            path.extension()
                .and_then(|value| value.to_str())
                .is_some_and(|value| {
                    matches!(
                        value.to_ascii_lowercase().as_str(),
                        "jpg" | "jpeg" | "png" | "webp"
                    )
                })
        })
        .collect()
}

pub fn discover_benchmark_thumbnails(root: &Path) -> Vec<PathBuf> {
    let expected_suffix = format!("-{}.jpg", crate::imaging::THUMBNAIL_SPEC);
    discover_benchmark_images(root)
        .into_iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(&expected_suffix))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeClassifier;

    impl SemanticClassifier for FakeClassifier {
        fn metadata(&self) -> ModelMetadata {
            ModelMetadata {
                name: "fake-test-only".into(),
                version: "1".into(),
                analysis_version: "1".into(),
                license: Some("test-only".into()),
                installed: true,
                model_size_bytes: Some(1),
                model_sha256: None,
                supported_backends: vec![ExecutionBackend::Cpu],
            }
        }

        fn status(&self) -> SemanticRuntimeStatus {
            SemanticRuntimeStatus {
                status: "ready".into(),
                message: "test double".into(),
                model: self.metadata(),
                topic_model: None,
                selected_backend: Some(ExecutionBackend::Cpu),
            }
        }

        fn classify_batch(
            &self,
            images: &[PathBuf],
            _backend: ExecutionBackend,
        ) -> Result<Vec<SemanticAnalysisOutput>, SemanticError> {
            Ok(images
                .iter()
                .map(|_| SemanticAnalysisOutput {
                    predictions: Vec::new(),
                    embedding: vec![0.0; 512],
                    raw_similarities: Vec::new(),
                })
                .collect())
        }
    }

    #[test]
    fn directml_inference_failure_selects_cpu_once() {
        let inference_error = SemanticError::Inference("DirectML device failure".into());
        let backend = cpu_fallback_backend(ExecutionBackend::DirectMl, &inference_error, 4)
            .expect("DirectML should fall back to CPU");
        assert_eq!(backend, ExecutionBackend::Cpu);
        assert_eq!(
            cpu_fallback_backend(backend, &inference_error, 4),
            None,
            "a CPU runtime must not trigger another GPU fallback"
        );
        assert_eq!(
            cpu_fallback_backend(
                ExecutionBackend::DirectMl,
                &SemanticError::InvalidInput("not a runtime failure".into()),
                4
            ),
            None
        );
    }

    #[test]
    fn directml_allocation_errors_are_split_before_cpu_fallback() {
        let capacity_error = classify_batched_ort_failure(
            ort::ErrorCode::ExecutionProviderFailure,
            "DirectML E_OUTOFMEMORY (0x8007000E): allocation failed".into(),
            ExecutionBackend::DirectMl,
        );
        assert!(matches!(
            &capacity_error,
            SemanticError::BatchCapacity(message) if message.contains("E_OUTOFMEMORY")
        ));
        assert_eq!(
            cpu_fallback_backend(ExecutionBackend::DirectMl, &capacity_error, 24),
            None,
            "multi-image capacity errors must reach worker-level splitting"
        );
        assert_eq!(
            cpu_fallback_backend(ExecutionBackend::DirectMl, &capacity_error, 1),
            Some(ExecutionBackend::Cpu),
            "a single-image capacity error should use the existing CPU fallback"
        );

        let non_capacity_error = classify_batched_ort_failure(
            ort::ErrorCode::ExecutionProviderFailure,
            "DirectML device failure".into(),
            ExecutionBackend::DirectMl,
        );
        assert!(matches!(&non_capacity_error, SemanticError::Inference(_)));
        assert_eq!(
            cpu_fallback_backend(ExecutionBackend::DirectMl, &non_capacity_error, 24),
            Some(ExecutionBackend::Cpu),
            "generic DirectML errors retain the existing CPU fallback"
        );
    }

    #[test]
    fn topic_model_inference_errors_are_not_dropped() {
        let result = topic_outputs_for_batch(
            Err(SemanticError::Inference("topic runtime failed".into())),
            1,
        );
        assert!(matches!(
            result,
            Err(SemanticError::Inference(message)) if message == "topic runtime failed"
        ));
        assert!(matches!(
            topic_outputs_for_batch(Ok(Vec::new()), 1),
            Err(SemanticError::Inference(_))
        ));
    }

    #[test]
    fn weak_topic_evidence_survives_places365_candidates_without_cross_source_truncation() {
        let topic_output = SemanticAnalysisOutput {
            predictions: Vec::new(),
            embedding: vec![0.0; 768],
            raw_similarities: topics::TOPIC_LABELS
                .iter()
                .map(|label| SemanticSimilarity {
                    label_id: label.id.into(),
                    display_name: label.display_name.into(),
                    category_group: "topic_candidate".into(),
                    similarity: 0.001,
                    threshold: label.threshold,
                })
                .collect(),
        };
        let probabilities = (0..10)
            .map(|index| 1.0 - (index as f32 * 0.1))
            .collect::<Vec<_>>();
        let categories = (0..probabilities.len())
            .map(|index| format!("scene_{index}"))
            .collect::<Vec<_>>();
        let leaf_cluster_indexes = vec![0; probabilities.len()];
        let places_candidates =
            places365_raw_similarities(&probabilities, &categories, &leaf_cluster_indexes);

        assert_eq!(places_candidates.len(), MAX_PLACES365_RAW_CANDIDATES);
        assert!(
            !places_candidates
                .iter()
                .any(|candidate| candidate.label_id == "scene_8")
        );

        let merged = merge_raw_similarities(Some(&topic_output), places_candidates);
        assert_eq!(
            merged.len(),
            topics::TOPIC_LABELS.len() + MAX_PLACES365_RAW_CANDIDATES
        );
        for topic in topics::TOPIC_LABELS {
            assert!(merged.iter().any(|candidate| {
                candidate.category_group == "topic_candidate" && candidate.label_id == topic.id
            }));
        }
        assert_eq!(
            merged
                .iter()
                .filter(|candidate| candidate.category_group == "places365_leaf")
                .count(),
            MAX_PLACES365_RAW_CANDIDATES
        );
    }

    #[test]
    fn unavailable_classifier_never_returns_labels() {
        let classifier = UnavailableClassifier::default();
        let result =
            classifier.classify_batch(&[PathBuf::from("fixture.jpg")], ExecutionBackend::Cpu);
        assert!(matches!(result, Err(SemanticError::ModelUnavailable)));
        assert_eq!(classifier.status().status, "model_unavailable");
    }

    #[test]
    fn catalog_has_stable_unique_ids_and_group_metadata() {
        let catalog = semantic_catalog();
        assert_eq!(
            catalog.len(),
            topics::ACTIVE_TOPIC_IDS.len()
                + 1
                + CONTEXT_LABELS.len()
                + crate::subject::subject_catalog().len()
        );
        let mut ids = catalog
            .iter()
            .map(|label| label.id.as_str())
            .collect::<Vec<_>>();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), catalog.len());
        assert_eq!(
            known_display_name_for_label_id("photo_landscape"),
            Some("风光")
        );
        assert_eq!(
            known_display_name_for_label_id("unknown"),
            Some("未分类（历史标签）")
        );
        assert_eq!(
            known_display_name_for_label_id("photo_documentary"),
            Some("纪实（历史标签）")
        );
        assert_eq!(
            known_display_name_for_label_id("photo_street"),
            Some("街拍（历史题材）")
        );
        assert_eq!(
            known_display_name_for_label_id("photo_vehicle"),
            Some("交通工具（历史题材）")
        );
        assert_eq!(
            known_display_name_for_label_id("person"),
            Some("人物（历史主体）")
        );
        assert_eq!(
            known_display_name_for_label_id("pet"),
            Some("动物（历史主体）")
        );
        assert_eq!(
            known_display_name_for_label_id("scenery"),
            Some("风景（历史派生）")
        );
        assert_eq!(known_display_name_for_label_id("food"), Some("食物"));
        assert_eq!(canonical_topic_id("photo_food"), Some("photo_still_life"));
        assert_eq!(canonical_topic_id("photo_event"), None);
        assert_eq!(canonical_topic_id("photo_street"), Some("photo_street"));
        assert_eq!(canonical_topic_id("street"), Some("photo_street"));
        assert_eq!(canonical_topic_id("photo_urban"), Some("photo_street"));
        assert_eq!(canonical_topic_id("photo_vehicle"), Some("photo_vehicle"));
        assert_eq!(canonical_topic_id("vehicle"), Some("photo_vehicle"));
        assert_eq!(canonical_topic_id("photo_transport"), Some("photo_vehicle"));
        assert_eq!(canonical_subject_id("vehicle"), Some("vehicle"));
        assert_eq!(canonical_subject_id("scenery"), None);
        assert_eq!(canonical_context_id("night"), Some("night"));
        assert_eq!(canonical_context_id("sunset"), Some("sunset"));
        assert_eq!(canonical_context_id("street"), Some("street"));
        assert_eq!(
            catalog
                .iter()
                .filter(|label| label.is_primary_category)
                .count(),
            topics::ACTIVE_TOPIC_IDS.len() + 1
        );
        assert_eq!(
            catalog
                .iter()
                .filter(|label| label.is_primary_category)
                .map(|label| (label.id.as_str(), label.display_name.as_str()))
                .collect::<Vec<_>>(),
            vec![
                ("photo_portrait", "人像"),
                ("photo_landscape", "风光"),
                ("photo_wildlife", "动物"),
                ("photo_still_life", "静物特写"),
                ("photo_other", "其他（含抽象）"),
            ]
        );
        assert_eq!(
            catalog
                .iter()
                .filter(|label| label.category_group == "subject")
                .count(),
            crate::subject::subject_catalog().len()
        );
        assert!(!catalog.iter().any(|label| label.id == "scenery"));
        assert!(catalog
            .iter()
            .filter(|label| label.category_group == "scene" || label.category_group == "context")
            .all(|label| label.taxonomy_version == TAXONOMY_VERSION));
        assert!(
            catalog
                .iter()
                .filter(|label| label.is_primary_category)
                .all(|label| label.category_group == "scene")
        );
        assert!(
            !catalog
                .iter()
                .find(|label| label.id == "outdoor")
                .unwrap()
                .is_primary_category
        );
        assert!(!catalog.iter().any(|label| label.id == "unknown"));
        assert!(!catalog.iter().any(|label| label.id == "photo_documentary"));
        assert!(
            !catalog
                .iter()
                .any(|label| label.id == "photo_street" || label.id == "photo_vehicle")
        );
    }

    #[test]
    fn legacy_labels_canonicalize_only_within_their_layer() {
        assert_eq!(canonical_topic_id("unknown"), None);
        assert_eq!(canonical_topic_id("photo_documentary"), None);
        assert_eq!(canonical_topic_id("person"), Some("photo_portrait"));
        assert_eq!(canonical_subject_id("person"), Some("single_person"));
        assert_eq!(canonical_subject_id("portrait"), Some("single_person"));
        assert_eq!(canonical_subject_id("group"), Some("multiple_people"));
        assert_eq!(canonical_subject_id("pet"), Some("animal"));
        for label_id in ["cat", "dog", "bicycle", "potted_plant"] {
            assert_eq!(canonical_subject_id(label_id), Some(label_id));
        }
        assert_eq!(canonical_topic_id("vehicle"), Some("photo_vehicle"));
        assert_eq!(canonical_subject_id("vehicle"), Some("vehicle"));
        assert_eq!(
            canonical_stored_label_id("night", "context", false),
            Some("night")
        );
        assert_eq!(
            canonical_stored_label_id("sunset", "context", false),
            Some("sunset")
        );
        assert_eq!(
            canonical_stored_label_id("street", "context", false),
            Some("street")
        );
        assert_eq!(canonical_stored_label_id("street", "subject", false), None);
        assert_eq!(
            canonical_stored_label_id("street", "scene", true),
            Some("photo_street")
        );
        assert_eq!(
            canonical_stored_label_id("person", "subject", false),
            Some("single_person")
        );
        assert_eq!(
            canonical_stored_label_id("person", "scene", true),
            Some("photo_portrait")
        );
        assert_eq!(canonical_stored_label_id("unknown", "scene", true), None);
        assert_eq!(canonical_stored_label_id("scenery", "subject", false), None);
    }

    #[test]
    fn unknown_is_not_a_model_candidate() {
        let mut scores = vec![0.05; topics::TOPIC_LABELS.len()];
        scores[topics::label_index("photo_landscape").unwrap()] = 0.30;

        let predictions = select_topic_predictions(&scores);

        assert!(
            predictions
                .iter()
                .any(|label| label.label_id == "photo_landscape")
        );
        assert!(!predictions.iter().any(|label| label.label_id == "unknown"));
    }

    #[test]
    fn base_is_the_default_topic_model_and_so400m_stays_selectable() {
        assert_eq!(DEFAULT_TOPIC_MODEL, TopicModelKind::Siglip2Base);
        assert_eq!(
            TopicModelKind::parse("siglip2-base"),
            Some(TopicModelKind::Siglip2Base)
        );
        assert_eq!(
            TopicModelKind::parse("siglip2-so400m14-384"),
            Some(TopicModelKind::Siglip2So400m14_384)
        );
        assert!(TopicModelKind::parse("tinyclip").is_none());
        assert!(TopicModelKind::parse("mobileclip-s0").is_none());
        // The metadata fallback intentionally stays on the Base identity: it is
        // only used when nothing is registered and no model was passed in.
        let metadata = default_topic_model_metadata();
        assert_eq!(metadata.name, SIGLIP2_MODEL_NAME);
        assert_eq!(metadata.version, SIGLIP2_MODEL_VERSION);
        assert_eq!(metadata.analysis_version, SIGLIP2_ANALYSIS_VERSION);
        assert_eq!(metadata.license.as_deref(), Some("Apache-2.0"));
        assert_eq!(metadata.model_sha256.as_deref(), Some(SIGLIP2_MODEL_SHA256));
    }

    #[test]
    fn bundled_runtime_dependencies_match_the_declared_contract() {
        let runtime_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join("runtime")
            .join("onnxruntime.dll");
        let shared_runtime = runtime_path
            .parent()
            .expect("bundled runtime must have a parent directory")
            .join("onnxruntime_providers_shared.dll");

        verify_sha256(&runtime_path, RUNTIME_SHA256).expect("bundled runtime hash");
        verify_sha256(&shared_runtime, RUNTIME_SHARED_SHA256)
            .expect("bundled shared provider hash");
    }

    #[test]
    fn places365_resource_text_files_match_the_documented_raw_byte_hashes() {
        let resource_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join("models")
            .join("places365-resnet18");
        let categories_path = resource_dir.join(TOKENIZER_FILE);
        let io_path = resource_dir.join(IO_FILE);

        verify_sha256(&categories_path, TOKENIZER_SHA256)
            .expect("Places365 categories should match the documented raw-byte hash");
        verify_sha256(&io_path, IO_SHA256)
            .expect("Places365 IO map should match the documented raw-byte hash");
    }

    #[cfg(windows)]
    #[test]
    fn bundled_runtime_initializes_with_the_verified_shared_provider() {
        let runtime_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join("runtime")
            .join("onnxruntime.dll");

        initialize_ort(&runtime_path).expect("bundled ONNX Runtime should initialize");
    }

    #[test]
    fn primary_label_uses_highest_accepted_similarity() {
        let mut scores = vec![0.10; topics::TOPIC_LABELS.len()];
        scores[topics::label_index("photo_landscape").unwrap()] = 0.21;
        scores[topics::label_index("photo_still_life").unwrap()] = 0.30;
        let predictions = select_topic_predictions(&scores);
        assert_eq!(predictions[0].label_id, "photo_still_life");
        assert!(predictions[0].is_primary);
        assert_eq!(
            predictions.iter().filter(|label| label.is_primary).count(),
            1
        );
        assert_eq!(predictions.len(), 1);
    }

    #[test]
    fn low_confidence_success_is_empty_for_the_abstract_fallback() {
        let scores = vec![0.01; topics::TOPIC_LABELS.len()];
        let predictions = select_topic_predictions(&scores);
        assert!(predictions.is_empty());
        assert!(!predictions.iter().any(|label| label.label_id == "unknown"));
    }

    #[test]
    fn broken_thumbnail_is_reported_as_invalid_input() {
        let error = preprocess_images(&[PathBuf::from("test-data/missing-grid-640-v1.jpg")])
            .expect_err("missing thumbnail must fail");

        assert!(matches!(error, SemanticError::InvalidInput(_)));
    }

    #[test]
    fn siglip2_base_bilinear_resampler_preserves_identity_and_target_shape() {
        let identity = image::RgbImage::from_fn(224, 224, |x, y| {
            image::Rgb([
                ((x * 13 + y * 17) % 256) as u8,
                (((x / 4) ^ (y / 6)) % 256) as u8,
                ((x * 3 + y * 5) % 256) as u8,
            ])
        });
        assert_eq!(
            resize_siglip2_base_bilinear_compatible(&identity),
            identity,
            "same-size input should remain byte-identical"
        );

        for (width, height) in [(640, 360), (360, 640), (160, 180)] {
            let bounded = image::RgbImage::from_pixel(width, height, image::Rgb([32, 96, 224]));
            let resized = resize_siglip2_base_bilinear_compatible(&bounded);
            assert_eq!(resized.dimensions(), (224, 224));
        }
    }

    #[test]
    #[ignore = "manual-only: requires Pillow reference bytes under the run2 qa-preprocess attempt"]
    fn manual_siglip2_base_triangle_matches_pillow_within_one_channel_value() {
        use std::fs::OpenOptions;
        use std::io::Write;

        assert_eq!(
            std::env::var("PHOTO_ORGANIZER_BILINEAR_QA"),
            Ok("RUN".into()),
            "set PHOTO_ORGANIZER_BILINEAR_QA=RUN to compare synthetic Pillow references"
        );

        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let workspace = manifest_dir
            .parent()
            .expect("Tauri manifest must have a workspace parent")
            .canonicalize()
            .expect("workspace must canonicalize");
        let run_dir = workspace
            .join("evaluation-data/preprocess-calibration-2026-10-23-run2")
            .canonicalize()
            .expect("the current preprocessing run must exist");
        let test_data_root = workspace
            .join("test-data")
            .canonicalize()
            .expect("test-data root must exist");
        let fixture_dir = test_data_root
            .join("preprocess-calibration-2026-10-23-run2/qa-preprocess/attempt-001")
            .canonicalize()
            .expect("test-owned Pillow fixture attempt must exist");
        assert!(run_dir.starts_with(&workspace));
        assert!(test_data_root.starts_with(&workspace));
        assert!(fixture_dir.starts_with(&test_data_root));

        let output_attempt_path = run_dir.join("qa-preprocess/attempt-002");
        std::fs::create_dir(&output_attempt_path)
            .expect("comparison output must use a fresh attempt directory");
        let output_attempt = output_attempt_path
            .canonicalize()
            .expect("comparison attempt must canonicalize");
        assert!(output_attempt.starts_with(&run_dir));

        let manifest_bytes = std::fs::read(fixture_dir.join("pillow-reference-manifest.json"))
            .expect("Pillow fixture manifest must exist");
        let manifest: serde_json::Value =
            serde_json::from_slice(&manifest_bytes).expect("Pillow fixture manifest must parse");
        assert_eq!(manifest["configured_resample_enum"], 2);
        assert_eq!(manifest["target_size"], SIGLIP_IMAGE_SIZE);
        assert_eq!(manifest["fixtures"].as_array().map(Vec::len), Some(5));

        let fixture_records = manifest["fixtures"]
            .as_array()
            .expect("Pillow manifest must contain fixtures");
        let mut comparisons = Vec::with_capacity(fixture_records.len());
        let mut all_within_tolerance = true;
        for fixture in fixture_records {
            let id = fixture["id"].as_str().expect("fixture id must be a string");
            let width = fixture["width_px"]
                .as_u64()
                .expect("fixture width must be an integer") as u32;
            let height = fixture["height_px"]
                .as_u64()
                .expect("fixture height must be an integer") as u32;
            assert!(width > 0 && height > 0 && width <= 640 && height <= 640);

            let read_fixture_file = |field: &str| {
                let name = fixture[field]
                    .as_str()
                    .expect("fixture file field must be a string");
                let relative = Path::new(name);
                assert_eq!(relative.components().count(), 1);
                let path = fixture_dir
                    .join(relative)
                    .canonicalize()
                    .expect("fixture files must exist");
                assert!(path.starts_with(&fixture_dir));
                std::fs::read(path).expect("fixture file must be readable")
            };

            let source_bytes = read_fixture_file("source_file");
            let pillow_bytes = read_fixture_file("pillow_file");
            assert_eq!(
                format!("{:x}", Sha256::digest(&source_bytes)),
                fixture["source_sha256"].as_str().unwrap()
            );
            assert_eq!(
                format!("{:x}", Sha256::digest(&pillow_bytes)),
                fixture["pillow_sha256"].as_str().unwrap()
            );
            assert_eq!(source_bytes.len(), width as usize * height as usize * 3);
            let source = image::RgbImage::from_raw(width, height, source_bytes)
                .expect("synthetic RGB bytes must form an image");
            let actual = resize_siglip2_base_bilinear_compatible(&source);
            let actual_bytes = actual.as_raw();
            assert_eq!(actual.dimensions(), (224, 224));
            assert_eq!(actual_bytes.len(), pillow_bytes.len());

            let mut max_abs_u8 = 0_u8;
            let mut sum_abs_u8 = 0_u64;
            for (actual, expected) in actual_bytes.iter().zip(&pillow_bytes) {
                let delta = actual.abs_diff(*expected);
                max_abs_u8 = max_abs_u8.max(delta);
                sum_abs_u8 += u64::from(delta);
            }
            let mean_abs_u8 = sum_abs_u8 as f64 / actual_bytes.len() as f64;
            let passed = max_abs_u8 <= 1;
            all_within_tolerance &= passed;
            comparisons.push(serde_json::json!({
                "id": id,
                "sourceDimensions": [width, height],
                "targetDimensions": [224, 224],
                "maxAbsoluteChannelDeltaU8": max_abs_u8,
                "meanAbsoluteChannelDeltaU8": mean_abs_u8,
                "maxAbsoluteNormalizedDelta": f64::from(max_abs_u8) * 2.0 / 255.0,
                "meanAbsoluteNormalizedDelta": mean_abs_u8 * 2.0 / 255.0,
                "maxU8Tolerance": 1,
                "withinTolerance": passed,
            }));
        }

        let report = serde_json::json!({
            "scope": "synthetic RGB8 fixtures only; same bytes are inputs to Pillow and Rust resize",
            "rustResampler": "image::imageops::FilterType::Triangle",
            "referenceResampler": manifest["resampler"],
            "pillowVersion": manifest["pillow_version"],
            "configuredResampleEnum": manifest["configured_resample_enum"],
            "maxAbsoluteChannelDeltaU8Tolerance": 1,
            "normalizedTolerance": 2.0 / 255.0,
            "fixtures": comparisons,
            "allWithinTolerance": all_within_tolerance,
            "interpretation": "Triangle is a maintainable linear-kernel approximation within measured tolerance, not a claim of byte-for-byte Pillow equivalence",
        });
        let report_bytes =
            serde_json::to_vec_pretty(&report).expect("comparison report must serialize");
        let output_path = output_attempt.join("triangle-pillow-comparison.json");
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output_path)
            .expect("comparison report must not overwrite prior evidence");
        output
            .write_all(&report_bytes)
            .expect("comparison report must write");
        output.flush().expect("comparison report must flush");
        println!(
            "{}",
            String::from_utf8(report_bytes).expect("comparison report must be UTF-8")
        );
        assert!(
            all_within_tolerance,
            "Triangle exceeded the predeclared 1-u8 tolerance"
        );
    }

    #[test]
    fn topic_predictions_are_primary_and_places365_environment_is_context_only() {
        let topic_output = SemanticAnalysisOutput {
            predictions: vec![SemanticPrediction {
                label_id: "photo_portrait".into(),
                display_name: "人像".into(),
                category_group: "scene".into(),
                similarity: 0.78,
                threshold: 0.22,
                is_primary: true,
            }],
            embedding: Vec::new(),
            raw_similarities: Vec::new(),
        };

        let predictions =
            merge_topic_and_environment_predictions(Some(&topic_output), Some(("outdoor", 0.91)));

        assert_eq!(
            predictions
                .iter()
                .filter(|prediction| prediction.is_primary)
                .map(|prediction| prediction.label_id.as_str())
                .collect::<Vec<_>>(),
            vec!["photo_portrait"]
        );
        assert_eq!(
            predictions
                .iter()
                .find(|prediction| prediction.label_id == "outdoor")
                .map(|prediction| (prediction.category_group.as_str(), prediction.is_primary)),
            Some(("context", false))
        );
    }

    #[test]
    fn topic_prediction_merge_rejects_retired_ids_and_aliases() {
        let topic_output = SemanticAnalysisOutput {
            predictions: vec![
                SemanticPrediction {
                    label_id: "photo_landscape".into(),
                    display_name: "风光".into(),
                    category_group: "scene".into(),
                    similarity: 0.42,
                    threshold: 0.18,
                    is_primary: true,
                },
                SemanticPrediction {
                    label_id: "photo_street".into(),
                    display_name: "街拍".into(),
                    category_group: "scene".into(),
                    similarity: 0.44,
                    threshold: 0.19,
                    is_primary: true,
                },
                SemanticPrediction {
                    label_id: "street".into(),
                    display_name: "街拍（历史题材）".into(),
                    category_group: "scene".into(),
                    similarity: 0.43,
                    threshold: 0.19,
                    is_primary: true,
                },
                SemanticPrediction {
                    label_id: "photo_vehicle".into(),
                    display_name: "交通工具".into(),
                    category_group: "scene".into(),
                    similarity: 0.41,
                    threshold: 0.22,
                    is_primary: true,
                },
                SemanticPrediction {
                    label_id: "vehicle".into(),
                    display_name: "交通工具（历史题材）".into(),
                    category_group: "scene".into(),
                    similarity: 0.40,
                    threshold: 0.22,
                    is_primary: true,
                },
            ],
            embedding: Vec::new(),
            raw_similarities: Vec::new(),
        };

        let predictions =
            merge_topic_and_environment_predictions(Some(&topic_output), Some(("outdoor", 0.91)));

        assert_eq!(
            predictions
                .iter()
                .filter(|prediction| prediction.category_group == "scene")
                .map(|prediction| prediction.label_id.as_str())
                .collect::<Vec<_>>(),
            vec!["photo_landscape"]
        );
        assert!(predictions.iter().any(|prediction| {
            prediction.label_id == "outdoor"
                && prediction.category_group == "context"
                && !prediction.is_primary
        }));
        assert_eq!(canonical_topic_id("street"), Some("photo_street"));
        assert_eq!(canonical_topic_id("vehicle"), Some("photo_vehicle"));
    }

    #[test]
    fn missing_topic_classifier_does_not_create_a_primary_from_places365() {
        let predictions = merge_topic_and_environment_predictions(None, Some(("indoor", 0.88)));

        assert!(predictions.iter().all(|prediction| !prediction.is_primary));
        assert_eq!(predictions[0].label_id, "indoor");
    }

    #[test]
    fn benchmark_framework_calculates_stats_with_test_double() {
        let images = vec![PathBuf::from("a.jpg"), PathBuf::from("b.png")];
        let report = benchmark_classifier(
            &FakeClassifier,
            "fake-test-only",
            &images,
            ExecutionBackend::Cpu,
            1,
        );
        assert_eq!(report.status, "completed");
        assert_eq!(report.failure_count, 0);
        assert!(report.mean_latency_ms.is_some());
    }

    #[test]
    fn benchmark_reports_warmup_and_measured_batches_separately() {
        let images = vec![
            PathBuf::from("a.jpg"),
            PathBuf::from("b.png"),
            PathBuf::from("c.webp"),
        ];
        let report = benchmark_classifier_with_options(
            &FakeClassifier,
            "fake-test-only",
            &images,
            ExecutionBackend::Cpu,
            2,
            BenchmarkOptions { warmup_batches: 1 },
        );

        assert_eq!(report.backend, ExecutionBackend::Cpu);
        assert_eq!(report.warmup_sample_count, 2);
        assert_eq!(report.measured_batch_count, 2);
        assert_eq!(report.failed_batch_count, 0);
        assert_eq!(report.failure_count, 0);
        assert_eq!(report.sample_count, 3);
        assert_eq!(report.status, "completed");
    }

    #[test]
    #[ignore = "manual-only: requires PHOTO_ORGANIZER_SEMANTIC_DIAG=RUN and bundled CPU ORT/model"]
    fn manual_siglip2_reference_topic_diagnostic() {
        assert_eq!(
            std::env::var("PHOTO_ORGANIZER_SEMANTIC_DIAG"),
            Ok("RUN".into()),
            "set PHOTO_ORGANIZER_SEMANTIC_DIAG=RUN to execute this manual diagnostic"
        );

        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let fixture_root = manifest_dir
            .parent()
            .expect("Tauri manifest must have a workspace parent")
            .join("test-data/topic-diagnostic-reference")
            .canonicalize()
            .expect("licensed reference fixtures must exist");
        let cases = [
            (
                "reference-portrait-grid-640-v1.jpg",
                "f1834bad9ebb45bcd6792bbc733ad8034f96e4cc938de7486f97c9e95af54c6d",
                "portrait",
                "photo_portrait",
            ),
            (
                "reference-landscape-grid-640-v1.jpg",
                "ab5de2cc1b277717409e50834214cd0292e6641fca90606b5a27f5e1fac0b80e",
                "landscape",
                "photo_landscape",
            ),
        ];
        let images = cases
            .iter()
            .map(|(name, expected_sha256, _, _)| {
                let path = fixture_root
                    .join(name)
                    .canonicalize()
                    .expect("licensed reference thumbnail must exist");
                assert!(path.starts_with(&fixture_root));
                assert!(path.is_file());
                assert!(crate::imaging::is_analysis_thumbnail_path(&path));
                verify_sha256(&path, expected_sha256)
                    .expect("reference thumbnail SHA256 must match its license record");
                path
            })
            .collect::<Vec<_>>();

        let model_dir = manifest_dir.join("resources/models/siglip2-base-patch16-224");
        let runtime_path = manifest_dir.join("target/debug/resources/runtime/onnxruntime.dll");
        let classifier = OpenVocabularyClipClassifier::load_with_backend(
            TopicModelKind::Siglip2Base,
            &model_dir,
            &runtime_path,
            ExecutionBackend::Cpu,
        )
        .expect("bundled SigLIP2 model/runtime hashes and CPU session must be valid");
        assert_eq!(
            classifier.metadata().analysis_version,
            SIGLIP2_ANALYSIS_VERSION
        );

        let outputs = classifier
            .classify_batch(&images, ExecutionBackend::Cpu)
            .expect("production classifier must process bounded reference thumbnails");
        assert_eq!(outputs.len(), cases.len());
        for ((_, _, expected_category, expected_label), output) in cases.iter().zip(outputs) {
            let raw = &output.raw_similarities;
            assert_eq!(raw.len(), topics::TOPIC_LABELS.len());
            assert!(raw.iter().all(|score| score.similarity.is_finite()));
            assert_eq!(raw[0].label_id, *expected_label);

            let scores = topics::TOPIC_LABELS
                .iter()
                .map(|label| {
                    raw.iter()
                        .find(|score| score.label_id == label.id)
                        .expect("raw output must include every taxonomy label")
                        .similarity
                })
                .collect::<Vec<_>>();
            let expected_primary = topics::select_active_primary(&scores)
                .map(|(index, _)| topics::TOPIC_LABELS[index].id);
            let actual_primary = output
                .predictions
                .iter()
                .find(|prediction| prediction.is_primary)
                .map(|prediction| prediction.label_id.as_str());
            assert_eq!(actual_primary, expected_primary);

            let top = &raw[0];
            let second = &raw[1];
            let margin = top.similarity - second.similarity;
            let rejection_reason = if actual_primary.is_some() {
                "accepted"
            } else if top.similarity < top.threshold && margin < topics::SCORE_MARGIN {
                "below_threshold_and_margin"
            } else if top.similarity < top.threshold {
                "below_threshold"
            } else {
                "below_margin"
            };
            let ranked_scores = raw
                .iter()
                .map(|score| format!("{}={:.6}", score.label_id, score.similarity))
                .collect::<Vec<_>>()
                .join(" ");
            println!(
                "reference={expected_category} expected_top1={expected_label} top1={} score={:.6} threshold={:.3} margin={:.6} margin_threshold={:.3} outcome={rejection_reason} scores=[{ranked_scores}]",
                top.label_id,
                top.similarity,
                top.threshold,
                margin,
                topics::SCORE_MARGIN,
            );
        }
    }

    #[test]
    #[ignore = "manual-only: requires PHOTO_ORGANIZER_CHAIN_DIAG=RUN and bundled CPU ORT/model"]
    fn manual_siglip2_scoring_chain_audit() {
        use std::fs::{self, OpenOptions};
        use std::io::Write;

        assert_eq!(
            std::env::var("PHOTO_ORGANIZER_CHAIN_DIAG"),
            Ok("RUN".into()),
            "set PHOTO_ORGANIZER_CHAIN_DIAG=RUN to execute this manual diagnostic"
        );

        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let workspace = manifest_dir
            .parent()
            .expect("Tauri manifest must have a workspace parent")
            .canonicalize()
            .expect("workspace must canonicalize");
        let test_data_root = workspace
            .join("test-data")
            .canonicalize()
            .expect("test-data must canonicalize");
        let requested_fixture_root = workspace.join("test-data/scoring-chain-diagnostic-fixtures");
        fs::create_dir_all(&requested_fixture_root)
            .expect("test-owned fixture directory must exist");
        let fixture_root = requested_fixture_root
            .canonicalize()
            .expect("test-owned fixture root must canonicalize");
        assert!(fixture_root.starts_with(&test_data_root));

        let fixture_specs = [("synthetic-a", 640_u32, 360_u32), ("synthetic-b", 480, 640)];
        let mut fixture_paths = Vec::with_capacity(fixture_specs.len());
        let mut fixture_records = Vec::with_capacity(fixture_specs.len());
        let mut decoded_images = Vec::with_capacity(fixture_specs.len());
        for (case_index, (name, width, height)) in fixture_specs.iter().enumerate() {
            let path = fixture_root.join(format!("{name}-grid-640-v1.jpg"));
            if !path.exists() {
                let synthetic = image::RgbImage::from_fn(*width, *height, |x, y| {
                    let (red, green, blue) = if case_index == 0 {
                        (
                            (x.wrapping_mul(7).wrapping_add(y.wrapping_mul(3)) % 256) as u8,
                            (x / 3 + y / 7) as u8,
                            (((x / 11) ^ (y / 5)) % 256) as u8,
                        )
                    } else {
                        let band = if (x / 37 + y / 29) % 2 == 0 { 232 } else { 24 };
                        (
                            band,
                            ((x.wrapping_mul(5) + y.wrapping_mul(13)) % 256) as u8,
                            ((x / 19 + y / 17) % 256) as u8,
                        )
                    };
                    image::Rgb([red, green, blue])
                });
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .expect("synthetic fixture must be created without overwrite");
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, 92)
                    .encode_image(&synthetic)
                    .expect("synthetic bounded thumbnail must encode");
                file.flush().expect("synthetic fixture must flush");
            }
            let path = path
                .canonicalize()
                .expect("synthetic fixture path must canonicalize");
            assert!(path.starts_with(&fixture_root));
            assert!(crate::imaging::is_analysis_thumbnail_path(&path));
            let decoded = crate::imaging::load_analysis_thumbnail(&path)
                .expect("only bounded synthetic thumbnails enter preprocessing");
            assert!(decoded.width() <= 640 && decoded.height() <= 640);
            let bytes = fs::read(&path).expect("synthetic fixture bytes must be readable");
            let sha256 = format!("{:x}", Sha256::digest(&bytes));
            let rgb_sha256 = format!("{:x}", Sha256::digest(decoded.as_raw()));
            fixture_records.push(serde_json::json!({
                "id": name,
                "width": decoded.width(),
                "height": decoded.height(),
                "byteSize": bytes.len(),
                "sha256": sha256,
                "rustDecodedRgbSha256": rgb_sha256,
            }));
            decoded_images.push(decoded);
            fixture_paths.push(path);
        }

        let run_dir = workspace
            .join("evaluation-data/scoring-chain-2026-10-23-run1")
            .canonicalize()
            .expect("the plan-owned run directory must already exist");
        assert!(run_dir.starts_with(&workspace));
        let attempt_dir = run_dir.join("attempt-002");
        fs::create_dir(&attempt_dir).expect("each diagnostic attempt must use a new directory");
        let attempt_dir = attempt_dir
            .canonicalize()
            .expect("diagnostic attempt directory must canonicalize");
        assert!(attempt_dir.starts_with(&run_dir));
        let tensor_path = attempt_dir.join("production-pixels-nchw-f32le.bin");
        let model_dir = manifest_dir.join("resources/models/siglip2-base-patch16-224");
        let runtime_path = manifest_dir.join("target/debug/resources/runtime/onnxruntime.dll");
        let classifier = OpenVocabularyClipClassifier::load_with_backend(
            TopicModelKind::Siglip2Base,
            &model_dir,
            &runtime_path,
            ExecutionBackend::Cpu,
        )
        .expect("bundled SigLIP2 model/runtime hashes and CPU session must be valid");

        let (token_ids, attention_mask, prompt_label_indexes) =
            tokenize_topic_prompts_for_variant(&classifier.tokenizer, classifier.variant)
                .expect("production topic prompts must tokenize");
        assert_eq!(token_ids, classifier.prompt_input_ids);
        assert_eq!(prompt_label_indexes, classifier.prompt_label_indexes);
        assert!(attention_mask.iter().all(|mask| *mask == 0 || *mask == 1));
        assert!(token_ids.iter().all(|id| *id >= 0));
        let pad_id = i64::from(classifier.variant.pad_token_id());
        let pad_count = token_ids.iter().filter(|id| **id == pad_id).count();
        let active_token_count = attention_mask.iter().sum::<i64>() as usize;
        let mut token_hasher = Sha256::new();
        for id in &token_ids {
            token_hasher.update(id.to_le_bytes());
        }
        for mask in &attention_mask {
            token_hasher.update(mask.to_le_bytes());
        }
        let token_sha256 = format!("{:x}", token_hasher.finalize());

        let production_pixels = preprocess_open_clip_images(&fixture_paths, classifier.variant)
            .expect("production preprocessing must accept owned synthetic thumbnails");
        assert_eq!(
            production_pixels.len(),
            fixture_paths.len() * 3 * SIGLIP_IMAGE_SIZE * SIGLIP_IMAGE_SIZE
        );
        let decoded_rgb_path = attempt_dir.join("rust-decoded-rgb-u8.bin");
        let mut decoded_rgb_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&decoded_rgb_path)
            .expect("decoded RGB evidence must not overwrite existing data");
        let mut decoded_rgb_hasher = Sha256::new();
        for decoded in &decoded_images {
            decoded_rgb_file
                .write_all(decoded.as_raw())
                .expect("decoded RGB evidence must write");
            decoded_rgb_hasher.update(decoded.as_raw());
        }
        decoded_rgb_file
            .flush()
            .expect("decoded RGB evidence must flush");
        let decoded_rgb_sha256 = format!("{:x}", decoded_rgb_hasher.finalize());
        let mut pixel_hasher = Sha256::new();
        let mut pixel_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tensor_path)
            .expect("diagnostic tensor output must not overwrite existing evidence");
        let mut pixel_min = f32::INFINITY;
        let mut pixel_max = f32::NEG_INFINITY;
        let mut pixel_sum = 0.0_f64;
        for value in &production_pixels {
            assert!(value.is_finite());
            pixel_min = pixel_min.min(*value);
            pixel_max = pixel_max.max(*value);
            pixel_sum += f64::from(*value);
            let bytes = value.to_le_bytes();
            pixel_hasher.update(bytes);
            pixel_file
                .write_all(&bytes)
                .expect("diagnostic NCHW tensor must be writable");
        }
        pixel_file.flush().expect("diagnostic tensor must flush");
        let pixel_sha256 = format!("{:x}", pixel_hasher.finalize());

        let image_batch = classifier
            .run_image_embeddings(&fixture_paths)
            .expect("production Joint ONNX graph must process bounded synthetic inputs");
        let logits = image_batch
            .siglip_logits
            .as_ref()
            .expect("SigLIP Joint graph must return logits_per_image");
        let prompt_count = classifier.prompt_label_indexes.len();
        assert_eq!(prompt_count, 21);
        let embedding_dimensions = classifier.embedding_dimensions;
        assert_eq!(logits.len(), fixture_paths.len() * prompt_count);
        assert_eq!(
            image_batch.embeddings.len(),
            fixture_paths.len() * embedding_dimensions
        );
        assert_eq!(
            classifier.prompt_text_embeddings.len(),
            prompt_count * embedding_dimensions
        );

        let (graph_inputs, graph_outputs) = match &classifier.graph {
            OpenClipGraph::Joint(session) => {
                let session = session.lock();
                (
                    session
                        .inputs()
                        .iter()
                        .map(|input| input.name().to_string())
                        .collect::<Vec<_>>(),
                    session
                        .outputs()
                        .iter()
                        .map(|output| output.name().to_string())
                        .collect::<Vec<_>>(),
                )
            }
            OpenClipGraph::Split { .. } => {
                panic!("SigLIP2 Base audit must use its Joint ONNX graph")
            }
        };
        assert!(graph_inputs.iter().any(|name| name == "input_ids"));
        assert!(graph_inputs.iter().any(|name| name == "pixel_values"));
        assert!(graph_outputs.iter().any(|name| name == "image_embeds"));
        assert!(graph_outputs.iter().any(|name| name == "text_embeds"));
        assert!(graph_outputs.iter().any(|name| name == "logits_per_image"));

        let mut affine_points = Vec::with_capacity(logits.len());
        let mut image_norms = Vec::with_capacity(fixture_paths.len());
        for image_index in 0..fixture_paths.len() {
            let start = image_index * embedding_dimensions;
            image_norms.push(cosine_norm(
                &image_batch.embeddings[start..start + embedding_dimensions],
            ));
            for prompt_index in 0..prompt_count {
                let text_start = prompt_index * embedding_dimensions;
                let cosine = cosine_similarity(
                    &image_batch.embeddings[start..start + embedding_dimensions],
                    &classifier.prompt_text_embeddings
                        [text_start..text_start + embedding_dimensions],
                );
                affine_points.push((
                    f64::from(cosine),
                    f64::from(logits[image_index * prompt_count + prompt_index]),
                ));
            }
        }
        let text_norms = classifier
            .prompt_text_embeddings
            .chunks_exact(embedding_dimensions)
            .map(cosine_norm)
            .collect::<Vec<_>>();
        assert!(
            image_norms
                .iter()
                .all(|norm| norm.is_finite() && *norm > 0.0)
        );
        assert!(
            text_norms
                .iter()
                .all(|norm| norm.is_finite() && *norm > 0.0)
        );
        assert!(image_norms.iter().all(|norm| (norm - 1.0).abs() < 0.05));
        assert!(text_norms.iter().all(|norm| (norm - 1.0).abs() < 0.05));

        let x_mean = affine_points.iter().map(|(x, _)| x).sum::<f64>() / affine_points.len() as f64;
        let y_mean = affine_points.iter().map(|(_, y)| y).sum::<f64>() / affine_points.len() as f64;
        let covariance = affine_points
            .iter()
            .map(|(x, y)| (x - x_mean) * (y - y_mean))
            .sum::<f64>();
        let variance = affine_points
            .iter()
            .map(|(x, _)| (x - x_mean).powi(2))
            .sum::<f64>();
        assert!(
            variance > f64::EPSILON,
            "synthetic probe must span distinct cosine values"
        );
        let fitted_scale = covariance / variance;
        let fitted_bias = y_mean - fitted_scale * x_mean;
        let affine_residuals = affine_points
            .iter()
            .map(|(x, y)| (y - (fitted_scale * x + fitted_bias)).abs())
            .collect::<Vec<_>>();
        let affine_mae = affine_residuals.iter().sum::<f64>() / affine_residuals.len() as f64;
        let affine_max_abs = affine_residuals.iter().copied().fold(0.0_f64, f64::max);
        let affine_point_records = affine_points
            .iter()
            .map(|(cosine, logit)| serde_json::json!({ "cosine": cosine, "logit": logit }))
            .collect::<Vec<_>>();
        let affine_tolerance = 0.01_f64;
        assert!(
            affine_max_abs <= affine_tolerance,
            "ONNX logits must be affine in normalized embedding cosine within {affine_tolerance}"
        );

        let production_outputs = classifier
            .classify_batch(&fixture_paths, ExecutionBackend::Cpu)
            .expect("public production scoring path must process the same synthetic thumbnails");
        assert_eq!(production_outputs.len(), fixture_paths.len());
        let mut max_sigmoid_aggregation_delta = 0.0_f64;
        let mut sample_records = Vec::with_capacity(fixture_paths.len());
        for (image_index, output) in production_outputs.iter().enumerate() {
            let prompt_logits =
                &logits[image_index * prompt_count..(image_index + 1) * prompt_count];
            let prompt_sigmoid = prompt_logits
                .iter()
                .map(|value| sigmoid(*value))
                .collect::<Vec<_>>();
            let scores =
                topics::aggregate_prompt_scores(&prompt_sigmoid, &classifier.prompt_label_indexes);
            assert_eq!(scores.len(), topics::TOPIC_LABELS.len());
            for (label_index, label) in topics::TOPIC_LABELS.iter().enumerate() {
                let actual = output
                    .raw_similarities
                    .iter()
                    .find(|entry| entry.label_id == label.id)
                    .expect("production output must expose every active topic score")
                    .similarity;
                let delta = (f64::from(actual) - f64::from(scores[label_index])).abs();
                max_sigmoid_aggregation_delta = max_sigmoid_aggregation_delta.max(delta);
                assert!(
                    delta <= 1e-6,
                    "manual sigmoid/aggregation must match production output"
                );
            }
            let expected_primary = topics::select_active_primary(&scores)
                .map(|(index, _)| topics::TOPIC_LABELS[index].id);
            let actual_primary = output
                .predictions
                .iter()
                .find(|prediction| prediction.is_primary)
                .map(|prediction| prediction.label_id.as_str());
            assert_eq!(actual_primary, expected_primary);
            let mut ranked = scores
                .iter()
                .enumerate()
                .filter(|(index, _)| {
                    topics::TOPIC_LABELS
                        .get(*index)
                        .is_some_and(|label| topics::is_active_topic_id(label.id))
                })
                .collect::<Vec<_>>();
            ranked.sort_by(|left, right| right.1.total_cmp(left.1).then(left.0.cmp(&right.0)));
            let (top_index, top_score) = ranked[0];
            let second_score = ranked.get(1).map(|(_, score)| **score).unwrap_or(0.0);
            let threshold = topics::TOPIC_LABELS[top_index].threshold;
            let margin = *top_score - second_score;
            let rejection_reason = if expected_primary.is_some() {
                "accepted"
            } else if *top_score < threshold && margin < topics::SCORE_MARGIN {
                "below_threshold_and_margin"
            } else if *top_score < threshold {
                "below_threshold"
            } else {
                "below_margin"
            };
            let topic_records = topics::TOPIC_LABELS
                .iter()
                .enumerate()
                .map(|(label_index, label)| {
                    let values = prompt_sigmoid
                        .iter()
                        .zip(&classifier.prompt_label_indexes)
                        .filter_map(|(value, prompt_label)| {
                            (*prompt_label == label_index).then_some(*value)
                        })
                        .collect::<Vec<_>>();
                    serde_json::json!({
                        "labelId": label.id,
                        "promptSigmoid": values,
                        "aggregatedScore": scores[label_index],
                        "threshold": label.threshold,
                    })
                })
                .collect::<Vec<_>>();
            sample_records.push(serde_json::json!({
                "id": if image_index == 0 { "synthetic-a" } else { "synthetic-b" },
                "logitsPerPrompt": prompt_logits,
                "sigmoidOncePerPrompt": prompt_sigmoid,
                "topics": topic_records,
                "topLabelId": topics::TOPIC_LABELS[top_index].id,
                "topScore": top_score,
                "secondScore": second_score,
                "margin": margin,
                "marginThreshold": topics::SCORE_MARGIN,
                "primaryAccepted": expected_primary.is_some(),
                "primaryLabelId": expected_primary,
                "rejectionReason": rejection_reason,
            }));
        }
        assert!(max_sigmoid_aggregation_delta <= 1e-6);

        let report = serde_json::json!({
            "scope": "synthetic-only local ONNX graph self-consistency; not an independent FP32 reference",
            "model": {
                "name": SIGLIP2_MODEL_NAME,
                "version": SIGLIP2_MODEL_VERSION,
                "analysisVersion": SIGLIP2_ANALYSIS_VERSION,
                "weightSha256": SIGLIP2_MODEL_SHA256,
                "tokenizerSha256": SIGLIP2_TOKENIZER_SHA256,
            },
            "fixtures": fixture_records,
            "input": {
                "shapeNchw": [fixture_paths.len(), 3, SIGLIP_IMAGE_SIZE, SIGLIP_IMAGE_SIZE],
                "normalization": "RGB; per channel ((u8 / 255) - 0.5) / 0.5",
                "rustDecodedRgbFile": "rust-decoded-rgb-u8.bin",
                "rustDecodedRgbLayout": "concatenated row-major RGB8, one fixture at a time in fixtures order",
                "rustDecodedRgbSha256": decoded_rgb_sha256,
                "valueMin": pixel_min,
                "valueMax": pixel_max,
                "valueMean": pixel_sum / production_pixels.len() as f64,
                "tensorSha256F32Le": pixel_sha256,
                "tensorBytesFile": "production-pixels-nchw-f32le.bin",
            },
            "tokenization": {
                "promptCount": prompt_count,
                "promptLabelIds": classifier
                    .prompt_label_indexes
                    .iter()
                    .map(|index| topics::TOPIC_LABELS[*index].id)
                    .collect::<Vec<_>>(),
                "tokenLength": classifier.variant.token_length(),
                "padToken": classifier.variant.pad_token(),
                "padTokenId": pad_id,
                "padCount": pad_count,
                "activeTokenCount": active_token_count,
                "idsAndMaskSha256LittleEndian": token_sha256,
                "attentionMaskReturnedByTokenizerButNotAnExplicitJointGraphInput": true,
            },
            "jointGraph": {
                "inputs": graph_inputs,
                "outputs": graph_outputs,
                "logitsShape": [fixture_paths.len(), prompt_count],
                "imageEmbeddingDimension": embedding_dimensions,
                "imageEmbeddingNorms": image_norms,
                "textEmbeddingNormMin": text_norms.iter().copied().fold(f64::INFINITY, f64::min),
                "textEmbeddingNormMax": text_norms.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                "logitsAffineFit": {
                    "equation": "logit = fittedScale * cosine(image_embed,text_embed) + fittedBias",
                    "pointCount": affine_points.len(),
                    "fittedScale": fitted_scale,
                    "fittedBias": fitted_bias,
                    "points": affine_point_records,
                    "meanAbsoluteResidual": affine_mae,
                    "maxAbsoluteResidual": affine_max_abs,
                    "maxAbsoluteResidualTolerance": affine_tolerance,
                    "tolerancePassed": affine_max_abs <= affine_tolerance,
                    "interpretation": "checks that this ONNX graph applies one shared scale/bias to its own normalized embeddings; does not identify trained parameter tensors or establish FP32 equivalence",
                },
            },
            "productionPostprocessing": {
                "sigmoidCalls": 1,
                "promptAggregation": "arithmetic mean of each active topic's three prompt sigmoid scores",
                "maximumManualToProductionScoreDelta": max_sigmoid_aggregation_delta,
                "primaryRule": "best active-topic score >= that topic threshold and top1-top2 >= SCORE_MARGIN",
                "samples": sample_records,
            },
            "referenceLimitations": {
                "pythonPackagesAvailable": ["Pillow", "NumPy", "Torch"],
                "pythonPackagesUnavailable": ["onnxruntime", "onnx", "transformers", "tokenizers"],
                "officialReferenceNumericalComparison": "not run; Python HF/ORT stack and original FP32 weights are unavailable locally",
            },
        });
        let report_path = attempt_dir.join("local-onnx-chain.json");
        let report_bytes =
            serde_json::to_vec_pretty(&report).expect("diagnostic JSON must serialize");
        let mut report_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&report_path)
            .expect("diagnostic report must not overwrite existing evidence");
        report_file
            .write_all(&report_bytes)
            .expect("diagnostic JSON must write");
        report_file.flush().expect("diagnostic JSON must flush");
        println!(
            "{}",
            String::from_utf8(report_bytes).expect("diagnostic JSON is UTF-8")
        );
    }

    #[test]
    #[ignore = "manual-only: requires PHOTO_ORGANIZER_CHAIN_DIAG=RUN and prior synthetic Pillow tensor"]
    fn manual_siglip2_pillow_preprocess_logit_sensitivity() {
        use std::fs::OpenOptions;
        use std::io::Write;

        assert_eq!(
            std::env::var("PHOTO_ORGANIZER_CHAIN_DIAG"),
            Ok("RUN".into()),
            "set PHOTO_ORGANIZER_CHAIN_DIAG=RUN to execute this manual diagnostic"
        );

        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let workspace = manifest_dir
            .parent()
            .expect("Tauri manifest must have a workspace parent")
            .canonicalize()
            .expect("workspace must canonicalize");
        let run_dir = workspace
            .join("evaluation-data/scoring-chain-2026-10-23-run1")
            .canonicalize()
            .expect("the plan-owned run directory must already exist");
        let attempt_dir = run_dir
            .join("attempt-002")
            .canonicalize()
            .expect("the first successful synthetic attempt must exist");
        assert!(attempt_dir.starts_with(&run_dir));

        let report_bytes = std::fs::read(attempt_dir.join("local-onnx-chain.json"))
            .expect("first attempt must retain its Rust-produced synthetic report");
        let report: serde_json::Value =
            serde_json::from_slice(&report_bytes).expect("Rust diagnostic JSON must parse");
        let tensor_metadata: serde_json::Value = serde_json::from_slice(
            &std::fs::read(attempt_dir.join("pillow-reference-preprocess.json"))
                .expect("Pillow reference tensor metadata must exist"),
        )
        .expect("Pillow tensor metadata must parse");
        assert_eq!(tensor_metadata["configuredResampleEnum"], 2);
        assert_eq!(
            tensor_metadata["shapeNchw"],
            serde_json::json!([2, 3, 224, 224])
        );
        assert!(tensor_metadata["maxFixtureDimension"].as_u64().unwrap() <= 640);

        let tensor_bytes =
            std::fs::read(attempt_dir.join("pillow-reference-pixels-nchw-f32le.bin"))
                .expect("Pillow reference tensor must exist");
        let expected_value_count = 2 * 3 * SIGLIP_IMAGE_SIZE * SIGLIP_IMAGE_SIZE;
        assert_eq!(
            tensor_bytes.len(),
            expected_value_count * std::mem::size_of::<f32>()
        );
        let pixel_values = tensor_bytes
            .chunks_exact(4)
            .map(|bytes| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
            .collect::<Vec<_>>();
        assert!(pixel_values.iter().all(|value| value.is_finite()));

        let model_dir = manifest_dir.join("resources/models/siglip2-base-patch16-224");
        let runtime_path = manifest_dir.join("target/debug/resources/runtime/onnxruntime.dll");
        let classifier = OpenVocabularyClipClassifier::load_with_backend(
            TopicModelKind::Siglip2Base,
            &model_dir,
            &runtime_path,
            ExecutionBackend::Cpu,
        )
        .expect("bundled SigLIP2 model/runtime hashes and CPU session must be valid");
        let prompt_count = classifier.prompt_label_indexes.len();
        let input_ids = Tensor::from_array((
            [prompt_count, classifier.variant.token_length()],
            classifier.prompt_input_ids.clone().into_boxed_slice(),
        ))
        .expect("prompt IDs must form an ONNX tensor");
        let pixel_tensor = Tensor::from_array((
            [2_usize, 3, SIGLIP_IMAGE_SIZE, SIGLIP_IMAGE_SIZE],
            pixel_values.into_boxed_slice(),
        ))
        .expect("Pillow NCHW reference must form an ONNX tensor");
        let alternate_logits = match &classifier.graph {
            OpenClipGraph::Joint(session) => {
                let mut session = session.lock();
                let outputs = session
                    .run(ort::inputs! {
                        "input_ids" => input_ids,
                        "pixel_values" => pixel_tensor,
                    })
                    .expect("Joint ONNX graph must accept Pillow synthetic tensor");
                let (shape, logits) = outputs["logits_per_image"]
                    .try_extract_tensor::<f32>()
                    .expect("Joint graph logits must be f32");
                assert_eq!(shape.as_ref(), [2_i64, prompt_count as i64]);
                logits.to_vec()
            }
            OpenClipGraph::Split { .. } => {
                panic!("SigLIP2 Base audit must use its Joint ONNX graph")
            }
        };

        let sample_records = report["productionPostprocessing"]["samples"]
            .as_array()
            .expect("first attempt must include production Catmull-Rom logits");
        assert_eq!(sample_records.len(), 2);
        let mut sample_deltas = Vec::with_capacity(sample_records.len());
        for (image_index, sample) in sample_records.iter().enumerate() {
            let production_logits: Vec<f32> =
                serde_json::from_value(sample["logitsPerPrompt"].clone())
                    .expect("production logits must deserialize");
            assert_eq!(production_logits.len(), prompt_count);
            let start = image_index * prompt_count;
            let other = &alternate_logits[start..start + prompt_count];
            let deltas = production_logits
                .iter()
                .zip(other)
                .map(|(left, right)| f64::from((*left - *right).abs()))
                .collect::<Vec<_>>();
            sample_deltas.push(serde_json::json!({
                "id": sample["id"],
                "meanAbsoluteLogitDelta": deltas.iter().sum::<f64>() / deltas.len() as f64,
                "maxAbsoluteLogitDelta": deltas.iter().copied().fold(0.0_f64, f64::max),
                "productionCatmullRomLogits": production_logits,
                "pillowBilinearLogits": other,
            }));
        }
        let report = serde_json::json!({
            "scope": "same local INT8 Joint ONNX graph; two synthetic bounded thumbnails only",
            "productionInput": "Rust image:: CatmullRom resize",
            "alternateInput": "Pillow BILINEAR resampling over the exact Rust-decoded RGB8 bytes",
            "preprocessTensorSha256": tensor_metadata["tensorSha256"],
            "maxFixtureDimension": tensor_metadata["maxFixtureDimension"],
            "samples": sample_deltas,
            "interpretation": "measures local graph sensitivity to the configured-vs-production resize difference; it is not an independent FP32/HuggingFace reference",
        });
        let report_bytes =
            serde_json::to_vec_pretty(&report).expect("Pillow sensitivity report must serialize");
        let output_path = attempt_dir.join("pillow-logit-sensitivity.json");
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output_path)
            .expect("Pillow sensitivity report must not overwrite prior evidence");
        output
            .write_all(&report_bytes)
            .expect("Pillow sensitivity report must write");
        output
            .flush()
            .expect("Pillow sensitivity report must flush");
        println!(
            "{}",
            String::from_utf8(report_bytes).expect("report is UTF-8")
        );
    }

    fn cosine_norm(values: &[f32]) -> f64 {
        values
            .iter()
            .map(|value| f64::from(*value).powi(2))
            .sum::<f64>()
            .sqrt()
    }
}

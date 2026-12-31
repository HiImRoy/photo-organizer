use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use ort::session::Session;
use ort::value::Tensor;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::semantic::{ExecutionBackend, ModelMetadata, SemanticError, SemanticLabelDescriptor};

pub const MODEL_NAME: &str = "YOLO11l-COCO";
pub const MODEL_VERSION: &str = "onnx-640-2026-12-09";
pub const ANALYSIS_VERSION: &str = "photo-organizer-subject-yolo11l-yunet-v7";
pub const TAXONOMY_VERSION: &str = "photo-organizer-subject-tags-v6";
// Previous generation: PicoDet-S with the 10-tag taxonomy. These constants are
// only used to clean up pre-migration rows; they are never surfaced again.
pub const LEGACY_MODEL_NAME: &str = "PicoDet-S-COCO";
pub const LEGACY_MODEL_VERSION: &str = "onnx-2026-08-10";
pub const LEGACY_ANALYSIS_VERSION: &str = "photo-organizer-subject-picodet-yunet-v4";
pub const LEGACY_TAXONOMY_VERSION: &str = "photo-organizer-subject-tags-v5";
pub const MODEL_FILE: &str = "yolo11l_640.onnx";
pub const LABELS_FILE: &str = "coco80.txt";
pub const MODEL_SHA256: &str = "bbda00a6837332d5a747c0b70e0fec67bedea299b526dccb7489aa37b99159b5";
pub const FACE_MODEL_NAME: &str = "YuNet-FaceDetector";
pub const FACE_MODEL_VERSION: &str = "onnx-2023mar";
pub const FACE_MODEL_FILE: &str = "face_detection_yunet_2023mar.onnx";
pub const FACE_MODEL_SHA256: &str =
    "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4";

const YOLO_IMAGE_SIZE: usize = 640;
/// Ultralytics letterbox padding colour (RGB).
const YOLO_LETTERBOX_FILL: u8 = 114;
/// Per-class greedy NMS threshold, matching the Ultralytics default.
const YOLO_NMS_IOU_THRESHOLD: f32 = 0.45;
const YOLO_MAX_DETECTIONS: usize = 300;
// YuNet's official 2023mar export has a fixed 640×640 input contract.
const FACE_IMAGE_SIZE: usize = 640;
const DETECTION_SCORE_THRESHOLD: f32 = 0.40;
const PERSON_SCORE_THRESHOLD: f32 = 0.45;
const FACE_SCORE_THRESHOLD: f32 = 0.65;
/// Anchors that fire for the same face overlap heavily; anything above this
/// IoU is treated as the same face when counting people.
const FACE_NMS_IOU_THRESHOLD: f32 = 0.30;
const MAX_PERSON_CROPS: usize = 4;
const PERSON_CROP_CACHE_VERSION: &str = "person-crop-v3";
const PERSON_CROP_MARGIN_RATIO: f32 = 0.12;
const MIN_PERSON_CROP_DIMENSION: u32 = 24;
const COCO_LABEL_COUNT: usize = 80;
const YUNET_STRIDES: [usize; 3] = [8, 16, 32];
const YUNET_OUTPUT_NAMES: [&str; 12] = [
    "cls_8", "cls_16", "cls_32", "obj_8", "obj_16", "obj_32", "bbox_8", "bbox_16", "bbox_32",
    "kps_8", "kps_16", "kps_32",
];

const PERSON_CLASS: usize = 0;
const BICYCLE_CLASS: usize = 1;
const CAR_CLASS: usize = 2;
const OTHER_VEHICLE_CLASSES: &[usize] = &[3, 4, 5, 6, 7, 8];
const BIRD_CLASS: usize = 14;
const CAT_CLASS: usize = 15;
const DOG_CLASS: usize = 16;
const OTHER_ANIMAL_CLASSES: &[usize] = &[17, 18, 19, 20, 21, 22, 23];
/// Drinkware, tableware and food: COCO 39..=55 (bottle … cake).
const FOOD_CLASSES: &[usize] = &[
    39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55,
];
const PLANT_CLASSES: &[usize] = &[58];
const PERSON_DUPLICATE_IOU_THRESHOLD: f32 = 0.85;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubjectPrediction {
    pub label_id: String,
    pub display_name: String,
    pub category_group: String,
    pub similarity: f32,
    pub threshold: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubjectAnalysisOutput {
    pub predictions: Vec<SubjectPrediction>,
    #[serde(skip)]
    pub(crate) person_crops: Vec<PersonCrop>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PersonCrop {
    pub(crate) path: PathBuf,
    pub(crate) subject_score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SubjectRuntimeStatus {
    pub status: String,
    pub message: String,
    pub model: ModelMetadata,
    pub face_model: ModelMetadata,
    pub selected_backend: Option<ExecutionBackend>,
}

#[derive(Debug, Clone, Copy)]
struct SubjectLabelDefinition {
    id: &'static str,
    display_name: &'static str,
    threshold: f32,
}

/// Stored subject labels. "未知" is not a label: it is the absence of every
/// label below and is exposed as a filter in the database layer.
const SUBJECT_LABELS: [SubjectLabelDefinition; 11] = [
    SubjectLabelDefinition {
        id: "single_person",
        display_name: "单人",
        threshold: PERSON_SCORE_THRESHOLD,
    },
    SubjectLabelDefinition {
        id: "multiple_people",
        display_name: "多人",
        threshold: PERSON_SCORE_THRESHOLD,
    },
    SubjectLabelDefinition {
        id: "cat",
        display_name: "猫",
        threshold: DETECTION_SCORE_THRESHOLD,
    },
    SubjectLabelDefinition {
        id: "dog",
        display_name: "狗",
        threshold: DETECTION_SCORE_THRESHOLD,
    },
    SubjectLabelDefinition {
        id: "bird",
        display_name: "鸟",
        threshold: DETECTION_SCORE_THRESHOLD,
    },
    SubjectLabelDefinition {
        id: "other_animal",
        display_name: "其他动物",
        threshold: DETECTION_SCORE_THRESHOLD,
    },
    SubjectLabelDefinition {
        id: "car",
        display_name: "汽车",
        threshold: DETECTION_SCORE_THRESHOLD,
    },
    SubjectLabelDefinition {
        id: "bicycle",
        display_name: "自行车",
        threshold: DETECTION_SCORE_THRESHOLD,
    },
    SubjectLabelDefinition {
        id: "other_vehicle",
        display_name: "其他交通工具",
        threshold: DETECTION_SCORE_THRESHOLD,
    },
    SubjectLabelDefinition {
        id: "food",
        display_name: "美食",
        threshold: DETECTION_SCORE_THRESHOLD,
    },
    SubjectLabelDefinition {
        id: "plant",
        display_name: "植物",
        threshold: DETECTION_SCORE_THRESHOLD,
    },
];

pub fn subject_catalog() -> Vec<SemanticLabelDescriptor> {
    SUBJECT_LABELS
        .iter()
        .map(|label| SemanticLabelDescriptor {
            id: label.id.into(),
            display_name: label.display_name.into(),
            category_group: "subject".into(),
            threshold: label.threshold,
            is_primary_category: false,
            taxonomy_version: TAXONOMY_VERSION.into(),
        })
        .collect()
}

pub trait SubjectClassifier: Send + Sync {
    fn metadata(&self) -> ModelMetadata;
    fn face_metadata(&self) -> ModelMetadata;
    fn status(&self) -> SubjectRuntimeStatus;
    fn classify_batch(
        &self,
        images: &[PathBuf],
        backend: ExecutionBackend,
    ) -> Result<Vec<SubjectAnalysisOutput>, SemanticError>;
}

#[derive(Debug, Default)]
pub struct UnavailableSubjectClassifier {
    message: Option<String>,
}

impl UnavailableSubjectClassifier {
    pub fn with_message(message: impl Into<String>) -> Self {
        Self {
            message: Some(message.into()),
        }
    }
}

impl SubjectClassifier for UnavailableSubjectClassifier {
    fn metadata(&self) -> ModelMetadata {
        model_metadata(false, None)
    }

    fn face_metadata(&self) -> ModelMetadata {
        face_model_metadata(false, None)
    }

    fn status(&self) -> SubjectRuntimeStatus {
        SubjectRuntimeStatus {
            status: "model_unavailable".into(),
            message: self
                .message
                .clone()
                .unwrap_or_else(|| "本地主体模型不可用；主体标签不会被自动生成。".into()),
            model: self.metadata(),
            face_model: self.face_metadata(),
            selected_backend: None,
        }
    }

    fn classify_batch(
        &self,
        _images: &[PathBuf],
        _backend: ExecutionBackend,
    ) -> Result<Vec<SubjectAnalysisOutput>, SemanticError> {
        Err(SemanticError::ModelUnavailable)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SubjectBackendState {
    Active(ExecutionBackend),
    SwitchingToCpu { reason: String },
    CpuFallback { reason: String },
    Failed { reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SubjectFallbackDecision {
    RetryCpu,
    AlreadyAttempted,
    NotRequired,
}

fn begin_subject_cpu_fallback(
    state: &mut SubjectBackendState,
    error: &SemanticError,
) -> SubjectFallbackDecision {
    if !matches!(error, SemanticError::Inference(_)) {
        return SubjectFallbackDecision::NotRequired;
    }
    match state {
        SubjectBackendState::Active(ExecutionBackend::DirectMl) => {
            *state = SubjectBackendState::SwitchingToCpu {
                reason: error.to_string(),
            };
            SubjectFallbackDecision::RetryCpu
        }
        SubjectBackendState::Active(_) => SubjectFallbackDecision::NotRequired,
        SubjectBackendState::SwitchingToCpu { .. }
        | SubjectBackendState::CpuFallback { .. }
        | SubjectBackendState::Failed { .. } => SubjectFallbackDecision::AlreadyAttempted,
    }
}

fn run_subject_batch_with_fallback<T, DirectMl, RebuildCpu, Cpu>(
    backend_state: &Mutex<SubjectBackendState>,
    active_backend: ExecutionBackend,
    directml_batch: DirectMl,
    rebuild_cpu_sessions: RebuildCpu,
    cpu_batch: Cpu,
) -> Result<T, SemanticError>
where
    DirectMl: FnOnce() -> Result<T, SemanticError>,
    RebuildCpu: FnOnce() -> Result<(), SemanticError>,
    Cpu: FnOnce() -> Result<T, SemanticError>,
{
    match directml_batch() {
        Ok(results) => Ok(results),
        Err(error) if active_backend == ExecutionBackend::DirectMl => {
            let reason = error.to_string();
            let decision = {
                let mut state = backend_state.lock();
                begin_subject_cpu_fallback(&mut state, &error)
            };
            if decision != SubjectFallbackDecision::RetryCpu {
                return Err(error);
            }
            if let Err(fallback_error) = rebuild_cpu_sessions() {
                let combined =
                    format!("DirectML 主体模型执行失败：{reason}；CPU 回退失败：{fallback_error}");
                *backend_state.lock() = SubjectBackendState::Failed {
                    reason: combined.clone(),
                };
                log::error!(
                    "DirectML subject inference failed and CPU fallback could not be \
                     initialized; DirectML will not be retried: {combined}"
                );
                return Err(SemanticError::Inference(combined));
            }
            *backend_state.lock() = SubjectBackendState::CpuFallback {
                reason: reason.clone(),
            };
            log::warn!(
                "DirectML subject inference failed ({reason}); switched to CPU once; \
                 subsequent thumbnails will not retry DirectML"
            );
            match cpu_batch() {
                Ok(results) => Ok(results),
                Err(cpu_error) => {
                    let combined = format!(
                        "DirectML 主体模型执行失败：{reason}；CPU 回退重试失败：{cpu_error}"
                    );
                    // Keep CPU fallback active. The task layer will split
                    // this failed batch and retry individual thumbnails;
                    // one problematic image must not poison the model for
                    // all remaining assets.
                    *backend_state.lock() = SubjectBackendState::CpuFallback { reason };
                    log::warn!(
                        "CPU subject fallback batch failed; keeping CPU fallback for \
                         per-thumbnail recovery: {combined}"
                    );
                    Err(SemanticError::Inference(combined))
                }
            }
        }
        Err(error) => Err(error),
    }
}

impl SubjectBackendState {
    fn selected_backend(&self) -> ExecutionBackend {
        match self {
            Self::Active(backend) if *backend != ExecutionBackend::Auto => *backend,
            Self::Active(_)
            | Self::SwitchingToCpu { .. }
            | Self::CpuFallback { .. }
            | Self::Failed { .. } => ExecutionBackend::Cpu,
        }
    }
}

pub struct SubjectModel {
    inference_lock: Mutex<()>,
    detector: Mutex<Session>,
    detector_input_name: String,
    detector_output_name: String,
    face_detector: Option<Mutex<Session>>,
    face_input_name: Option<String>,
    face_output_names: Option<Vec<String>>,
    face_status_detail: Option<String>,
    model_size_bytes: u64,
    face_model_size_bytes: Option<u64>,
    detector_model_path: PathBuf,
    face_model_path: Option<PathBuf>,
    backend_state: Mutex<SubjectBackendState>,
}

impl std::fmt::Debug for SubjectModel {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SubjectModel")
            .field("model", &MODEL_NAME)
            .field("face_model_installed", &self.face_detector.is_some())
            .finish_non_exhaustive()
    }
}

impl SubjectModel {
    pub fn load(
        model_dir: &Path,
        face_model_dir: &Path,
        runtime_path: &Path,
    ) -> Result<Self, SemanticError> {
        Self::load_with_backend(
            model_dir,
            face_model_dir,
            runtime_path,
            ExecutionBackend::Cpu,
        )
    }

    pub fn load_with_backend(
        model_dir: &Path,
        face_model_dir: &Path,
        runtime_path: &Path,
        backend: ExecutionBackend,
    ) -> Result<Self, SemanticError> {
        let model_path = model_dir.join(MODEL_FILE);
        let labels_path = model_dir.join(LABELS_FILE);
        verify_subject_model_resources(&model_path, None)?;
        crate::semantic::verify_sha256(runtime_path, crate::semantic::RUNTIME_SHA256)?;
        let labels = load_coco_labels(&labels_path)?;
        if labels.len() != COCO_LABEL_COUNT {
            return Err(SemanticError::Inference(format!(
                "COCO label resource contains {} labels; expected {COCO_LABEL_COUNT}",
                labels.len()
            )));
        }
        crate::semantic::initialize_ort(runtime_path)?;

        let detector = create_session(&model_path, "YOLO11l", backend)?;
        let (detector_input_name, detector_output_name) = validate_yolo_contract(&detector)?;

        let face_model_path = face_model_dir.join(FACE_MODEL_FILE);
        let face_load = crate::semantic::verify_sha256(&face_model_path, FACE_MODEL_SHA256)
            .and_then(|_| {
                load_face_session_with_fallback(backend, |face_backend| {
                    let session = create_session(&face_model_path, "YuNet", face_backend)?;
                    let (input, outputs) = validate_yunet_contract(&session)?;
                    Ok((session, input, outputs))
                })
            });
        let (
            face_detector,
            face_input_name,
            face_output_names,
            face_model_size_bytes,
            face_status_detail,
        ) = match face_load {
            Ok(((session, input, outputs), _face_backend, detail)) => {
                let size = std::fs::metadata(&face_model_path)
                    .map_err(|error| SemanticError::Inference(error.to_string()))?
                    .len();
                (
                    Some(Mutex::new(session)),
                    Some(input),
                    Some(outputs),
                    Some(size),
                    detail,
                )
            }
            Err(error) => {
                log::warn!("YuNet face helper unavailable: {error}");
                (None, None, None, None, Some(error.to_string()))
            }
        };

        let model_size_bytes = std::fs::metadata(&model_path)
            .map_err(|error| SemanticError::Inference(error.to_string()))?
            .len();
        let face_model_path = face_detector.as_ref().map(|_| face_model_path.clone());
        Ok(Self {
            inference_lock: Mutex::new(()),
            detector: Mutex::new(detector),
            detector_input_name,
            detector_output_name,
            face_detector,
            face_input_name,
            face_output_names,
            face_status_detail,
            model_size_bytes,
            face_model_size_bytes,
            detector_model_path: model_path,
            face_model_path,
            backend_state: Mutex::new(SubjectBackendState::Active(backend)),
        })
    }

    pub fn model_contract(&self) -> (String, String) {
        (
            self.detector_input_name.clone(),
            self.detector_output_name.clone(),
        )
    }

    fn backend_for_request(
        &self,
        requested: ExecutionBackend,
    ) -> Result<ExecutionBackend, SemanticError> {
        let state = self.backend_state.lock();
        match &*state {
            SubjectBackendState::Active(active) => {
                if crate::semantic::backend_matches(*active, requested) {
                    Ok(*active)
                } else {
                    Err(SemanticError::BackendUnavailable(requested))
                }
            }
            SubjectBackendState::CpuFallback { .. } => {
                if matches!(
                    requested,
                    ExecutionBackend::Auto | ExecutionBackend::Cpu | ExecutionBackend::DirectMl
                ) {
                    Ok(ExecutionBackend::Cpu)
                } else {
                    Err(SemanticError::BackendUnavailable(requested))
                }
            }
            SubjectBackendState::SwitchingToCpu { .. } => Err(SemanticError::Inference(
                "主体模型正在执行 DirectML 到 CPU 的一次性回退".into(),
            )),
            SubjectBackendState::Failed { reason } => Err(SemanticError::Inference(reason.clone())),
        }
    }

    fn rebuild_cpu_sessions(&self) -> Result<(), SemanticError> {
        verify_subject_model_resources(&self.detector_model_path, self.face_model_path.as_deref())?;
        let cpu_detector =
            create_session(&self.detector_model_path, "YOLO11l", ExecutionBackend::Cpu)?;
        validate_yolo_contract(&cpu_detector)?;

        let cpu_face_detector = self
            .face_model_path
            .as_ref()
            .map(|path| {
                create_session(path, "YuNet", ExecutionBackend::Cpu).and_then(|session| {
                    validate_yunet_contract(&session)?;
                    Ok(session)
                })
            })
            .transpose()?;

        *self.detector.lock() = cpu_detector;
        if let (Some(face_detector), Some(cpu_face_detector)) =
            (&self.face_detector, cpu_face_detector)
        {
            *face_detector.lock() = cpu_face_detector;
        }
        Ok(())
    }

    fn classify_batch_once(
        &self,
        images: &[PathBuf],
    ) -> Result<Vec<SubjectAnalysisOutput>, SemanticError> {
        let mut results = Vec::with_capacity(images.len());
        for path in images {
            let rgb = load_subject_thumbnail(path)?;
            let letterbox = letterbox_for(&rgb);
            let yolo_pixels = preprocess_yolo(&rgb, &letterbox);
            let detections = {
                let input = Tensor::from_array((
                    [1_usize, 3, YOLO_IMAGE_SIZE, YOLO_IMAGE_SIZE],
                    yolo_pixels.into_boxed_slice(),
                ))
                .map_err(crate::semantic::inference_error)?;
                let mut detector = self.detector.lock();
                let outputs = detector
                    .run(ort::inputs! { self.detector_input_name.as_str() => input })
                    .map_err(|error| {
                        SemanticError::Inference(format!("YOLO11l 执行失败：{error}"))
                    })?;
                let output = outputs
                    .get(self.detector_output_name.as_str())
                    .ok_or_else(|| {
                        SemanticError::Inference(format!(
                            "YOLO11l output is missing: {}",
                            self.detector_output_name
                        ))
                    })?;
                let (shape, data) = output
                    .try_extract_tensor::<f32>()
                    .map_err(crate::semantic::inference_error)?;
                parse_yolo_output(shape.as_ref(), data, &letterbox)?
            };

            let faces = match (
                &self.face_detector,
                &self.face_input_name,
                &self.face_output_names,
            ) {
                (Some(face_detector), Some(input_name), Some(output_names)) => {
                    let face_pixels = preprocess_yunet(&rgb);
                    let input = Tensor::from_array((
                        [1_usize, 3, FACE_IMAGE_SIZE, FACE_IMAGE_SIZE],
                        face_pixels.into_boxed_slice(),
                    ))
                    .map_err(crate::semantic::inference_error)?;
                    let mut detector = face_detector.lock();
                    let outputs = detector
                        .run(ort::inputs! { input_name.as_str() => input })
                        .map_err(|error| {
                            SemanticError::Inference(format!("YuNet 执行失败：{error}"))
                        })?;
                    let mut blobs = Vec::with_capacity(output_names.len());
                    for output_name in output_names {
                        let output = outputs.get(output_name.as_str()).ok_or_else(|| {
                            SemanticError::Inference(format!(
                                "YuNet output is missing: {output_name}"
                            ))
                        })?;
                        let (shape, data) = output
                            .try_extract_tensor::<f32>()
                            .map_err(crate::semantic::inference_error)?;
                        blobs.push((shape.to_vec(), data.to_vec()));
                    }
                    parse_yunet_outputs(&blobs)?
                }
                _ => FaceSummary::default(),
            };
            let mut output = aggregate_subjects(&detections, faces);
            // Crops only exist to support a person label, so images without a
            // face skip the extra writes entirely.
            output.person_crops = if faces.count > 0 {
                build_person_crops(&rgb, path, &distinct_person_detections(&detections))
            } else {
                Vec::new()
            };
            results.push(output);
        }
        Ok(results)
    }
}

impl SubjectClassifier for SubjectModel {
    fn metadata(&self) -> ModelMetadata {
        model_metadata(true, Some(self.model_size_bytes))
    }

    fn face_metadata(&self) -> ModelMetadata {
        face_model_metadata(self.face_detector.is_some(), self.face_model_size_bytes)
    }

    fn status(&self) -> SubjectRuntimeStatus {
        let (base_status, base_message) = if self.face_detector.is_some() {
            (
                "ready",
                "YOLO11l 主体检测与 YuNet 人脸检测均已就绪；人物标签只给有人脸的人像照，结果仅基于缩略图。",
            )
        } else {
            (
                "partial",
                "YOLO11l 主体检测已就绪；YuNet 人脸检测不可用，人物标签将暂不生成。",
            )
        };
        let backend_state = self.backend_state.lock().clone();
        let (status, mut message) = match &backend_state {
            SubjectBackendState::Active(_) => (base_status, base_message.to_owned()),
            SubjectBackendState::SwitchingToCpu { reason } => (
                base_status,
                format!("{base_message} DirectML 执行失败，正在一次性回退 CPU：{reason}"),
            ),
            SubjectBackendState::CpuFallback { reason } => (
                base_status,
                format!(
                    "{base_message} DirectML 执行失败（{reason}），已一次性回退 CPU；后续图片不再重试 DirectML。"
                ),
            ),
            SubjectBackendState::Failed { reason } => (
                "error",
                format!(
                    "主体模型不可用：DirectML 执行失败且 CPU 回退失败；已停止重复尝试。{reason}"
                ),
            ),
        };
        if let Some(detail) = &self.face_status_detail {
            message.push_str(&format!(" YuNet 状态：{detail}"));
        }
        SubjectRuntimeStatus {
            status: status.into(),
            message,
            model: self.metadata(),
            face_model: self.face_metadata(),
            selected_backend: Some(backend_state.selected_backend()),
        }
    }

    fn classify_batch(
        &self,
        images: &[PathBuf],
        backend: ExecutionBackend,
    ) -> Result<Vec<SubjectAnalysisOutput>, SemanticError> {
        if images.is_empty() {
            return Ok(Vec::new());
        }
        // Keep the state transition and the CPU session rebuild serialized with
        // inference. A second caller must wait for the first DirectML failure
        // to finish switching instead of observing SwitchingToCpu and failing
        // its own batch.
        let _inference_guard = self.inference_lock.lock();
        let active_backend = self.backend_for_request(backend)?;
        run_subject_batch_with_fallback(
            &self.backend_state,
            active_backend,
            || self.classify_batch_once(images),
            || self.rebuild_cpu_sessions(),
            || self.classify_batch_once(images),
        )
    }
}

fn load_face_session_with_fallback<T>(
    backend: ExecutionBackend,
    mut load: impl FnMut(ExecutionBackend) -> Result<T, SemanticError>,
) -> Result<(T, ExecutionBackend, Option<String>), SemanticError> {
    if backend != ExecutionBackend::DirectMl {
        return load(backend).map(|session| (session, backend, None));
    }

    match load(ExecutionBackend::DirectMl) {
        Ok(session) => Ok((session, ExecutionBackend::DirectMl, None)),
        Err(directml_error) => match load(ExecutionBackend::Cpu) {
            Ok(session) => Ok((
                session,
                ExecutionBackend::Cpu,
                Some(format!(
                    "DirectML 初始化失败，已单独回退 CPU：{directml_error}"
                )),
            )),
            Err(cpu_error) => Err(SemanticError::Inference(format!(
                "YuNet DirectML 初始化失败：{directml_error}；YuNet CPU 回退也失败：{cpu_error}"
            ))),
        },
    }
}

fn verify_subject_model_resources(
    detector_model_path: &Path,
    face_model_path: Option<&Path>,
) -> Result<(), SemanticError> {
    crate::semantic::verify_sha256(detector_model_path, MODEL_SHA256)?;
    if let Some(face_model_path) = face_model_path {
        crate::semantic::verify_sha256(face_model_path, FACE_MODEL_SHA256)?;
    }
    Ok(())
}

fn load_subject_thumbnail(path: &Path) -> Result<image::RgbImage, SemanticError> {
    crate::imaging::load_analysis_thumbnail(path)
        .map_err(|error| SemanticError::InvalidInput(format!("{}: {error}", path.display())))
}

fn model_metadata(installed: bool, size: Option<u64>) -> ModelMetadata {
    ModelMetadata {
        name: MODEL_NAME.into(),
        version: MODEL_VERSION.into(),
        analysis_version: ANALYSIS_VERSION.into(),
        license: Some("AGPL-3.0".into()),
        installed,
        model_size_bytes: size,
        model_sha256: Some(MODEL_SHA256.into()),
        supported_backends: vec![ExecutionBackend::Cpu, ExecutionBackend::DirectMl],
    }
}

fn face_model_metadata(installed: bool, size: Option<u64>) -> ModelMetadata {
    ModelMetadata {
        name: FACE_MODEL_NAME.into(),
        version: FACE_MODEL_VERSION.into(),
        analysis_version: ANALYSIS_VERSION.into(),
        license: Some("MIT".into()),
        installed,
        model_size_bytes: size,
        model_sha256: Some(FACE_MODEL_SHA256.into()),
        supported_backends: vec![ExecutionBackend::Cpu, ExecutionBackend::DirectMl],
    }
}

fn load_coco_labels(path: &Path) -> Result<Vec<String>, SemanticError> {
    let content = std::fs::read_to_string(path)
        .map_err(|error| SemanticError::Integrity(format!("{}: {error}", path.display())))?;
    Ok(content
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned)
        .collect())
}

fn create_session(
    path: &Path,
    model_name: &str,
    backend: ExecutionBackend,
) -> Result<Session, SemanticError> {
    let mut builder = crate::semantic::build_session_builder(model_name, backend)?;
    builder.commit_from_file(path).map_err(|error| {
        SemanticError::Inference(format!("could not load {model_name} ONNX graph: {error}"))
    })
}

fn validate_yunet_contract(session: &Session) -> Result<(String, Vec<String>), SemanticError> {
    let inputs = session
        .inputs()
        .iter()
        .map(|outlet| outlet.name().to_owned())
        .collect::<Vec<_>>();
    let outputs = session
        .outputs()
        .iter()
        .map(|outlet| outlet.name().to_owned())
        .collect::<Vec<_>>();
    let input = inputs.iter().find(|name| name.as_str() == "input").cloned();
    let ordered_outputs = YUNET_OUTPUT_NAMES
        .iter()
        .map(|expected| {
            outputs
                .iter()
                .find(|name| name.as_str() == *expected)
                .cloned()
        })
        .collect::<Option<Vec<_>>>();
    match (input, ordered_outputs) {
        (Some(input), Some(outputs)) => Ok((input, outputs)),
        _ => Err(SemanticError::Inference(format!(
            "YuNet ONNX contract mismatch: inputs={inputs:?}, outputs={outputs:?}"
        ))),
    }
}

fn validate_yolo_contract(session: &Session) -> Result<(String, String), SemanticError> {
    let inputs = session
        .inputs()
        .iter()
        .map(|outlet| outlet.name().to_owned())
        .collect::<Vec<_>>();
    let outputs = session
        .outputs()
        .iter()
        .map(|outlet| outlet.name().to_owned())
        .collect::<Vec<_>>();
    let image = inputs
        .iter()
        .find(|name| name.as_str() == "images")
        .cloned();
    let output = outputs
        .iter()
        .find(|name| name.as_str() == "output0")
        .cloned();
    match (image, output) {
        (Some(image), Some(output)) => Ok((image, output)),
        _ => Err(SemanticError::Inference(format!(
            "YOLO11l ONNX contract mismatch: inputs={inputs:?}, outputs={outputs:?}"
        ))),
    }
}

/// Letterbox geometry for one analysis thumbnail.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Letterbox {
    /// Uniform scale applied to the source image.
    scale: f32,
    /// Left padding in model-input pixels.
    pad_x: f32,
    /// Top padding in model-input pixels.
    pad_y: f32,
    source_width: u32,
    source_height: u32,
}

fn letterbox_for(image: &image::RgbImage) -> Letterbox {
    let width = image.width().max(1);
    let height = image.height().max(1);
    let scale = (YOLO_IMAGE_SIZE as f32 / width as f32).min(YOLO_IMAGE_SIZE as f32 / height as f32);
    let scaled_width = (width as f32 * scale).round().max(1.0);
    let scaled_height = (height as f32 * scale).round().max(1.0);
    Letterbox {
        scale,
        // Ultralytics centres the padded image; mirror that rounding.
        pad_x: ((YOLO_IMAGE_SIZE as f32 - scaled_width) / 2.0 - 0.1).round(),
        pad_y: ((YOLO_IMAGE_SIZE as f32 - scaled_height) / 2.0 - 0.1).round(),
        source_width: width,
        source_height: height,
    }
}

fn preprocess_yolo(image: &image::RgbImage, letterbox: &Letterbox) -> Vec<f32> {
    let scaled_width = ((image.width() as f32 * letterbox.scale).round() as u32).max(1);
    let scaled_height = ((image.height() as f32 * letterbox.scale).round() as u32).max(1);
    let resized = image::imageops::resize(image, scaled_width, scaled_height, FilterType::Triangle);
    let size = YOLO_IMAGE_SIZE;
    let mut values = vec![f32::from(YOLO_LETTERBOX_FILL) / 255.0; 3 * size * size];
    let offset_x = letterbox.pad_x.max(0.0) as usize;
    let offset_y = letterbox.pad_y.max(0.0) as usize;
    for channel in 0..3 {
        let plane = channel * size * size;
        for (index, pixel) in resized.pixels().enumerate() {
            let row = index / scaled_width as usize;
            let column = index % scaled_width as usize;
            let target_row = row + offset_y;
            let target_column = column + offset_x;
            if target_row >= size || target_column >= size {
                continue;
            }
            values[plane + target_row * size + target_column] = f32::from(pixel[channel]) / 255.0;
        }
    }
    values
}

fn preprocess_yunet(image: &image::RgbImage) -> Vec<f32> {
    let resized = image::imageops::resize(
        image,
        FACE_IMAGE_SIZE as u32,
        FACE_IMAGE_SIZE as u32,
        FilterType::Triangle,
    );
    // YuNet is exported through OpenCV's BGR face-detector path. The model
    // expects the original 0..255 scale, in channel-first BGR order.
    let mut values = Vec::with_capacity(3 * FACE_IMAGE_SIZE * FACE_IMAGE_SIZE);
    for channel in [2_usize, 1, 0] {
        for pixel in resized.pixels() {
            values.push(f32::from(pixel[channel]));
        }
    }
    values
}

/// Distinct faces YuNet found in one thumbnail, after NMS.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct FaceSummary {
    /// Highest face score, `0.0` when no face was found.
    pub(crate) best_score: f32,
    /// Second highest face score, `0.0` when fewer than two faces were found.
    pub(crate) second_score: f32,
    pub(crate) count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Detection {
    class_id: usize,
    score: f32,
    bbox: [f32; 4],
}

fn parse_yolo_output(
    shape: &[i64],
    data: &[f32],
    letterbox: &Letterbox,
) -> Result<Vec<Detection>, SemanticError> {
    let rows = 4 + COCO_LABEL_COUNT;
    if shape.len() != 3 || shape[0] != 1 || shape[1] as usize != rows {
        return Err(SemanticError::Inference(format!(
            "unexpected YOLO11l output shape {shape:?}; expected [1, {rows}, anchors]"
        )));
    }
    let anchors = shape[2] as usize;
    if anchors == 0 || data.len() != rows * anchors {
        return Err(SemanticError::Inference(format!(
            "unexpected YOLO11l output length {}; expected {}",
            data.len(),
            rows * anchors
        )));
    }

    let mut candidates = Vec::new();
    for anchor in 0..anchors {
        let mut class_id = 0_usize;
        let mut score = f32::MIN;
        for candidate_class in 0..COCO_LABEL_COUNT {
            let value = data[(4 + candidate_class) * anchors + anchor];
            if value > score {
                score = value;
                class_id = candidate_class;
            }
        }
        if !score.is_finite() || score < DETECTION_SCORE_THRESHOLD {
            continue;
        }
        let center_x = data[anchor];
        let center_y = data[anchors + anchor];
        let width = data[2 * anchors + anchor];
        let height = data[3 * anchors + anchor];
        if [center_x, center_y, width, height]
            .iter()
            .any(|value| !value.is_finite())
            || width <= 0.0
            || height <= 0.0
        {
            continue;
        }
        // Model-input pixels -> source thumbnail pixels.
        let left = ((center_x - width / 2.0) - letterbox.pad_x) / letterbox.scale;
        let top = ((center_y - height / 2.0) - letterbox.pad_y) / letterbox.scale;
        let right = ((center_x + width / 2.0) - letterbox.pad_x) / letterbox.scale;
        let bottom = ((center_y + height / 2.0) - letterbox.pad_y) / letterbox.scale;
        let bbox = [
            left.clamp(0.0, letterbox.source_width as f32),
            top.clamp(0.0, letterbox.source_height as f32),
            right.clamp(0.0, letterbox.source_width as f32),
            bottom.clamp(0.0, letterbox.source_height as f32),
        ];
        if bbox[2] <= bbox[0] || bbox[3] <= bbox[1] {
            continue;
        }
        candidates.push(Detection {
            class_id,
            score,
            bbox,
        });
    }

    Ok(non_max_suppression(candidates))
}

/// Greedy per-class NMS, matching the Ultralytics default IoU threshold.
fn non_max_suppression(mut candidates: Vec<Detection>) -> Vec<Detection> {
    candidates.sort_by(|left, right| right.score.total_cmp(&left.score));
    let mut kept: Vec<Detection> = Vec::with_capacity(candidates.len().min(YOLO_MAX_DETECTIONS));
    for candidate in candidates {
        if kept.len() >= YOLO_MAX_DETECTIONS {
            break;
        }
        let suppressed = kept.iter().any(|kept_detection| {
            kept_detection.class_id == candidate.class_id
                && bbox_iou(&kept_detection.bbox, &candidate.bbox) > YOLO_NMS_IOU_THRESHOLD
        });
        if !suppressed {
            kept.push(candidate);
        }
    }
    kept
}

fn parse_yunet_outputs(blobs: &[(Vec<i64>, Vec<f32>)]) -> Result<FaceSummary, SemanticError> {
    if blobs.len() != YUNET_OUTPUT_NAMES.len() {
        return Err(SemanticError::Inference(format!(
            "YuNet returned {} outputs; expected {}",
            blobs.len(),
            YUNET_OUTPUT_NAMES.len()
        )));
    }
    let mut candidates: Vec<(f32, [f32; 4])> = Vec::new();
    for (stride_index, stride) in YUNET_STRIDES.iter().enumerate() {
        let rows = FACE_IMAGE_SIZE / stride;
        let cols = FACE_IMAGE_SIZE / stride;
        let count = rows * cols;
        let cls = checked_yunet_blob(&blobs[stride_index], count, 1, "cls")?;
        let obj = checked_yunet_blob(&blobs[3 + stride_index], count, 1, "obj")?;
        let bbox = checked_yunet_blob(&blobs[6 + stride_index], count, 4, "bbox")?;
        let kps = checked_yunet_blob(&blobs[9 + stride_index], count, 10, "kps")?;
        for index in 0..count {
            // This is the same decode used by OpenCV's FaceDetectorYN:
            // clamp class/objectness probabilities, combine them, then use
            // the anchor-grid offsets for the box and landmarks. Landmarks
            // are decoded only to keep the contract honest; this product
            // never stores them, it only counts distinct faces.
            let cls_score = cls[index].clamp(0.0, 1.0);
            let obj_score = obj[index].clamp(0.0, 1.0);
            let score = (cls_score * obj_score).sqrt();
            if score < FACE_SCORE_THRESHOLD {
                continue;
            }
            let row = index / cols;
            let col = index % cols;
            let width = bbox[index * 4 + 2].exp() * *stride as f32;
            let height = bbox[index * 4 + 3].exp() * *stride as f32;
            let left = ((col as f32 + bbox[index * 4]) * *stride as f32) - width / 2.0;
            let top = ((row as f32 + bbox[index * 4 + 1]) * *stride as f32) - height / 2.0;
            let _landmark_anchor = kps[index * 10];
            if ![left, top, width, height]
                .iter()
                .all(|value| value.is_finite())
                || width <= 0.0
                || height <= 0.0
            {
                continue;
            }
            candidates.push((score, [left, top, left + width, top + height]));
        }
    }

    // Several anchors fire for the same face, so the raw count would inflate
    // "multiple people". Greedy NMS keeps one box per face.
    candidates.sort_by(|left, right| right.0.total_cmp(&left.0));
    let mut kept: Vec<(f32, [f32; 4])> = Vec::new();
    for candidate in candidates {
        if kept
            .iter()
            .all(|existing| bbox_iou(&existing.1, &candidate.1) < FACE_NMS_IOU_THRESHOLD)
        {
            kept.push(candidate);
        }
    }

    Ok(FaceSummary {
        best_score: kept.first().map(|face| face.0).unwrap_or(0.0),
        second_score: kept.get(1).map(|face| face.0).unwrap_or(0.0),
        count: kept.len(),
    })
}

fn checked_yunet_blob<'a>(
    blob: &'a (Vec<i64>, Vec<f32>),
    expected_instances: usize,
    values_per_instance: usize,
    kind: &str,
) -> Result<&'a [f32], SemanticError> {
    let (shape, data) = blob;
    if shape.last().copied() != Some(values_per_instance as i64)
        || data.len() != expected_instances * values_per_instance
    {
        return Err(SemanticError::Inference(format!(
            "unexpected YuNet {kind} output shape {shape:?}; expected [{expected_instances}, {values_per_instance}]"
        )));
    }
    Ok(data)
}

/// Person labels are portrait-only: a label exists when YuNet found at least
/// one clear face. Back views, distant people and hands holding objects never
/// produce a person label, which is also what keeps YOLO11l's hand false
/// positives out of the library.
fn aggregate_subjects(detections: &[Detection], faces: FaceSummary) -> SubjectAnalysisOutput {
    let mut class_scores = [0.0_f32; COCO_LABEL_COUNT];
    for detection in detections {
        class_scores[detection.class_id] = class_scores[detection.class_id].max(detection.score);
    }

    let mut predictions = Vec::new();
    match faces.count {
        0 => {}
        1 => predictions.push(prediction("single_person", faces.best_score)),
        // The second strongest face is a conservative confidence for the
        // presence of more than one person.
        _ => predictions.push(prediction("multiple_people", faces.second_score)),
    }
    // Ordered to match SUBJECT_LABELS so callers see a stable label order.
    for (classes, label_id) in [
        (&[CAT_CLASS][..], "cat"),
        (&[DOG_CLASS][..], "dog"),
        (&[BIRD_CLASS][..], "bird"),
        (OTHER_ANIMAL_CLASSES, "other_animal"),
        (&[CAR_CLASS][..], "car"),
        (&[BICYCLE_CLASS][..], "bicycle"),
        (OTHER_VEHICLE_CLASSES, "other_vehicle"),
        (FOOD_CLASSES, "food"),
        (PLANT_CLASSES, "plant"),
    ] {
        if let Some(score) = max_for_classes(&class_scores, classes) {
            predictions.push(prediction(label_id, score));
        }
    }
    SubjectAnalysisOutput {
        predictions,
        person_crops: Vec::new(),
    }
}

fn distinct_person_detections(detections: &[Detection]) -> Vec<Detection> {
    let mut person_detections = detections
        .iter()
        .filter(|detection| {
            detection.class_id == PERSON_CLASS && detection.score >= PERSON_SCORE_THRESHOLD
        })
        .copied()
        .collect::<Vec<_>>();
    person_detections.sort_by(|left, right| right.score.total_cmp(&left.score));
    let mut distinct_persons = Vec::with_capacity(person_detections.len());
    for detection in person_detections {
        if distinct_persons.iter().all(|kept: &Detection| {
            bbox_iou(&kept.bbox, &detection.bbox) < PERSON_DUPLICATE_IOU_THRESHOLD
        }) {
            distinct_persons.push(detection);
        }
    }
    distinct_persons
}

fn build_person_crops(
    image: &image::RgbImage,
    source_path: &Path,
    detections: &[Detection],
) -> Vec<PersonCrop> {
    if image.width() == 0
        || image.height() == 0
        || !crate::imaging::is_analysis_thumbnail_path(source_path)
    {
        return Vec::new();
    }
    let Some(parent) = source_path.parent() else {
        return Vec::new();
    };
    let Some(stem) = source_path.file_stem().and_then(|value| value.to_str()) else {
        return Vec::new();
    };
    detections
        .iter()
        .take(MAX_PERSON_CROPS)
        .enumerate()
        .filter_map(|(index, detection)| {
            let (left, top, right, bottom) =
                person_crop_bounds(&detection.bbox, image.width(), image.height())?;
            let width = right.saturating_sub(left);
            let height = bottom.saturating_sub(top);
            if width < MIN_PERSON_CROP_DIMENSION || height < MIN_PERSON_CROP_DIMENSION {
                return None;
            }
            let crop = image::imageops::crop_imm(image, left, top, width, height).to_image();
            let cache_key = person_crop_cache_key(
                detection,
                index,
                image.width(),
                image.height(),
                (left, top, right, bottom),
            );
            let path = parent.join(format!(
                "{stem}-person-crop-{index}-{cache_key}-{}.jpg",
                crate::imaging::THUMBNAIL_SPEC
            ));
            if let Err(error) = crate::imaging::write_owned_thumbnail_once(&crop, &path) {
                log::warn!(
                    "could not write bounded person crop {}: {error}",
                    path.display()
                );
                return None;
            }
            Some(PersonCrop {
                path,
                subject_score: detection.score,
            })
        })
        .collect()
}

fn person_crop_cache_key(
    detection: &Detection,
    index: usize,
    image_width: u32,
    image_height: u32,
    bounds: (u32, u32, u32, u32),
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(PERSON_CROP_CACHE_VERSION.as_bytes());
    hasher.update(crate::imaging::THUMBNAIL_SPEC.as_bytes());
    hasher.update((MAX_PERSON_CROPS as u64).to_le_bytes());
    hasher.update(PERSON_CROP_MARGIN_RATIO.to_bits().to_le_bytes());
    hasher.update(MIN_PERSON_CROP_DIMENSION.to_le_bytes());
    hasher.update((YOLO_IMAGE_SIZE as u64).to_le_bytes());
    hasher.update((index as u64).to_le_bytes());
    hasher.update(image_width.to_le_bytes());
    hasher.update(image_height.to_le_bytes());
    for coordinate in detection.bbox {
        hasher.update(coordinate.to_bits().to_le_bytes());
    }
    for bound in [bounds.0, bounds.1, bounds.2, bounds.3] {
        hasher.update(bound.to_le_bytes());
    }
    format!("{:x}", hasher.finalize())
}

fn person_crop_bounds(
    bbox: &[f32; 4],
    image_width: u32,
    image_height: u32,
) -> Option<(u32, u32, u32, u32)> {
    // Detections are already expressed in source thumbnail pixels.
    let mut left = bbox[0];
    let mut top = bbox[1];
    let mut right = bbox[2];
    let mut bottom = bbox[3];
    if [left, top, right, bottom]
        .iter()
        .any(|value| !value.is_finite())
        || right <= left
        || bottom <= top
    {
        return None;
    }
    let margin = (right - left).max(bottom - top) * PERSON_CROP_MARGIN_RATIO;
    left = (left - margin).clamp(0.0, image_width as f32);
    top = (top - margin).clamp(0.0, image_height as f32);
    right = (right + margin).clamp(0.0, image_width as f32);
    bottom = (bottom + margin).clamp(0.0, image_height as f32);
    let left = left.floor() as u32;
    let top = top.floor() as u32;
    let right = right.ceil().min(image_width as f32) as u32;
    let bottom = bottom.ceil().min(image_height as f32) as u32;
    (right > left && bottom > top).then_some((left, top, right, bottom))
}

fn bbox_iou(left: &[f32; 4], right: &[f32; 4]) -> f32 {
    let intersection_left = left[0].max(right[0]);
    let intersection_top = left[1].max(right[1]);
    let intersection_right = left[2].min(right[2]);
    let intersection_bottom = left[3].min(right[3]);
    let intersection_width = (intersection_right - intersection_left).max(0.0);
    let intersection_height = (intersection_bottom - intersection_top).max(0.0);
    let intersection = intersection_width * intersection_height;
    let left_area = (left[2] - left[0]).max(0.0) * (left[3] - left[1]).max(0.0);
    let right_area = (right[2] - right[0]).max(0.0) * (right[3] - right[1]).max(0.0);
    let union = left_area + right_area - intersection;
    if union <= f32::EPSILON {
        0.0
    } else {
        intersection / union
    }
}

fn max_for_classes(scores: &[f32; COCO_LABEL_COUNT], classes: &[usize]) -> Option<f32> {
    let score = classes
        .iter()
        .filter_map(|class_id| scores.get(*class_id).copied())
        .fold(0.0_f32, f32::max);
    (score >= DETECTION_SCORE_THRESHOLD).then_some(score)
}

fn prediction(label_id: &str, similarity: f32) -> SubjectPrediction {
    let descriptor = SUBJECT_LABELS
        .iter()
        .find(|label| label.id == label_id)
        .expect("subject prediction must be declared in catalog");
    SubjectPrediction {
        label_id: label_id.into(),
        display_name: descriptor.display_name.into(),
        category_group: "subject".into(),
        similarity,
        threshold: descriptor.threshold,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yunet_directml_initialization_failure_loads_cpu_and_reports_fallback() {
        let mut attempted_backends = Vec::new();
        let (loaded_backend, selected_backend, detail) =
            load_face_session_with_fallback(ExecutionBackend::DirectMl, |backend| {
                attempted_backends.push(backend);
                if backend == ExecutionBackend::DirectMl {
                    Err(SemanticError::Inference(
                        "provider initialization failed".into(),
                    ))
                } else {
                    Ok("CPU YuNet")
                }
            })
            .expect("CPU YuNet fallback");

        assert_eq!(loaded_backend, "CPU YuNet");
        assert_eq!(selected_backend, ExecutionBackend::Cpu);
        assert_eq!(
            attempted_backends,
            vec![ExecutionBackend::DirectMl, ExecutionBackend::Cpu]
        );
        assert!(
            detail
                .expect("fallback detail")
                .contains("provider initialization failed")
        );
    }

    #[test]
    fn yunet_reports_cpu_fallback_failure_instead_of_hiding_directml_error() {
        let error = load_face_session_with_fallback::<()>(ExecutionBackend::DirectMl, |backend| {
            Err(SemanticError::Inference(match backend {
                ExecutionBackend::DirectMl => "DirectML provider failure".into(),
                _ => "CPU contract failure".into(),
            }))
        })
        .expect_err("both YuNet backends failed");

        let message = error.to_string();
        assert!(message.contains("DirectML provider failure"));
        assert!(message.contains("CPU contract failure"));
    }

    #[test]
    fn subject_catalog_is_non_primary_and_chinese() {
        let catalog = subject_catalog();
        assert_eq!(catalog.len(), 11);
        assert_eq!(
            catalog
                .iter()
                .map(|label| (label.id.as_str(), label.display_name.as_str()))
                .collect::<Vec<_>>(),
            vec![
                ("single_person", "单人"),
                ("multiple_people", "多人"),
                ("cat", "猫"),
                ("dog", "狗"),
                ("bird", "鸟"),
                ("other_animal", "其他动物"),
                ("car", "汽车"),
                ("bicycle", "自行车"),
                ("other_vehicle", "其他交通工具"),
                ("food", "美食"),
                ("plant", "植物"),
            ]
        );
        assert!(
            catalog
                .iter()
                .all(|label| label.category_group == "subject")
        );
        assert!(catalog.iter().all(|label| !label.is_primary_category));
        assert!(
            catalog
                .iter()
                .all(|label| label.display_name.chars().any(|c| c >= '\u{4e00}'))
        );
    }

    #[test]
    fn directml_failure_transitions_to_cpu_once() {
        let mut state = SubjectBackendState::Active(ExecutionBackend::DirectMl);
        let error = SemanticError::Inference("Squeeze_4 failed with 0x80070057".into());
        let decision = begin_subject_cpu_fallback(&mut state, &error);

        assert_eq!(decision, SubjectFallbackDecision::RetryCpu);
        assert!(matches!(
            state,
            SubjectBackendState::SwitchingToCpu { ref reason }
                if reason.contains("Squeeze_4") && reason.contains("0x80070057")
        ));
        let second_error = SemanticError::Inference("second DirectML failure".into());
        assert_eq!(
            begin_subject_cpu_fallback(&mut state, &second_error),
            SubjectFallbackDecision::AlreadyAttempted
        );
        state = SubjectBackendState::CpuFallback {
            reason: "Squeeze_4 failed with 0x80070057".into(),
        };
        let third_error = SemanticError::Inference("third DirectML failure".into());
        assert_eq!(
            begin_subject_cpu_fallback(&mut state, &third_error),
            SubjectFallbackDecision::AlreadyAttempted
        );
    }

    #[test]
    fn cpu_execution_does_not_request_a_directml_fallback() {
        let mut state = SubjectBackendState::Active(ExecutionBackend::Cpu);
        let error = SemanticError::Inference("CPU inference failure".into());

        assert_eq!(
            begin_subject_cpu_fallback(&mut state, &error),
            SubjectFallbackDecision::NotRequired
        );
        assert_eq!(state, SubjectBackendState::Active(ExecutionBackend::Cpu));
    }

    #[test]
    fn invalid_thumbnail_does_not_request_a_directml_fallback() {
        let mut state = SubjectBackendState::Active(ExecutionBackend::DirectMl);
        let error = SemanticError::InvalidInput("bad grid thumbnail".into());

        assert_eq!(
            begin_subject_cpu_fallback(&mut state, &error),
            SubjectFallbackDecision::NotRequired
        );
        assert_eq!(
            state,
            SubjectBackendState::Active(ExecutionBackend::DirectMl)
        );
    }

    #[test]
    fn broken_subject_thumbnail_is_reported_as_invalid_input() {
        let error = load_subject_thumbnail(Path::new("test-data/missing-subject-grid-640-v1.jpg"))
            .expect_err("missing subject thumbnail must fail");

        assert!(matches!(error, SemanticError::InvalidInput(_)));
    }

    #[test]
    fn cpu_batch_retry_failure_keeps_fallback_for_next_thumbnail() {
        let state = Mutex::new(SubjectBackendState::Active(ExecutionBackend::DirectMl));
        let result: Result<(), SemanticError> = run_subject_batch_with_fallback(
            &state,
            ExecutionBackend::DirectMl,
            || Err(SemanticError::Inference("DirectML batch failure".into())),
            || Ok(()),
            || Err(SemanticError::Inference("CPU batch retry failure".into())),
        );

        assert!(matches!(
            result,
            Err(SemanticError::Inference(message))
                if message.contains("CPU batch retry failure")
        ));
        assert!(matches!(
            &*state.lock(),
            SubjectBackendState::CpuFallback { reason }
                if reason.contains("DirectML batch failure")
        ));

        let recovered = run_subject_batch_with_fallback(
            &state,
            ExecutionBackend::Cpu,
            || Ok::<_, SemanticError>("single thumbnail recovered"),
            || Ok::<(), SemanticError>(()),
            || Ok::<_, SemanticError>("unused CPU closure"),
        )
        .expect("next thumbnail should be allowed to recover on CPU");
        assert_eq!(recovered, "single thumbnail recovered");
    }

    #[test]
    fn concurrent_fallback_requests_have_one_state_transition() {
        let state = std::sync::Arc::new(Mutex::new(SubjectBackendState::Active(
            ExecutionBackend::DirectMl,
        )));
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let mut handles = Vec::new();
        for index in 0..2 {
            let state = std::sync::Arc::clone(&state);
            let barrier = std::sync::Arc::clone(&barrier);
            handles.push(std::thread::spawn(move || {
                barrier.wait();
                let error = SemanticError::Inference(format!("concurrent failure {index}"));
                let mut state = state.lock();
                begin_subject_cpu_fallback(&mut state, &error)
            }));
        }

        let decisions = handles
            .into_iter()
            .map(|handle| handle.join().expect("fallback transition thread"))
            .collect::<Vec<_>>();
        assert_eq!(
            decisions
                .iter()
                .filter(|decision| **decision == SubjectFallbackDecision::RetryCpu)
                .count(),
            1
        );
        assert_eq!(
            decisions
                .iter()
                .filter(|decision| **decision == SubjectFallbackDecision::AlreadyAttempted)
                .count(),
            1
        );
    }

    #[test]
    fn cpu_fallback_rechecks_subject_model_hashes() {
        let temp = tempfile::tempdir().expect("temp dir");
        let detector_path = temp.path().join(MODEL_FILE);
        std::fs::write(&detector_path, b"changed model").expect("write invalid model fixture");

        let error = verify_subject_model_resources(&detector_path, None)
            .expect_err("changed model must fail integrity validation");
        assert!(matches!(error, SemanticError::Integrity(_)));
    }

    #[test]
    fn detections_are_aggregated_without_forcing_a_primary_scene() {
        let output = aggregate_subjects(
            &[
                detection(0, 0.91, [0.0, 0.0, 0.4, 1.0]),
                detection(0, 0.86, [0.6, 0.0, 1.0, 1.0]),
                detection(2, 0.88, [0.0, 0.0, 1.0, 1.0]),
                detection(16, 0.79, [0.0, 0.0, 1.0, 1.0]),
            ],
            FaceSummary {
                best_score: 0.82,
                second_score: 0.71,
                count: 2,
            },
        );
        let labels = output
            .predictions
            .iter()
            .map(|prediction| prediction.label_id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(labels, &["multiple_people", "dog", "car"]);
    }

    #[test]
    fn focused_coco_classes_match_the_bundled_order_and_keep_broad_tags() {
        let coco_labels = include_str!("../resources/models/subject-yolo11l/coco80.txt")
            .lines()
            .collect::<Vec<_>>();
        assert_eq!(coco_labels[PERSON_CLASS], "person");
        assert_eq!(coco_labels[BICYCLE_CLASS], "bicycle");
        assert_eq!(coco_labels[CAR_CLASS], "car");
        assert_eq!(coco_labels[BIRD_CLASS], "bird");
        assert_eq!(coco_labels[CAT_CLASS], "cat");
        assert_eq!(coco_labels[DOG_CLASS], "dog");
        assert_eq!(coco_labels[PLANT_CLASSES[0]], "potted plant");
        assert_eq!(coco_labels[FOOD_CLASSES[0]], "bottle");
        assert_eq!(coco_labels[FOOD_CLASSES[FOOD_CLASSES.len() - 1]], "cake");

        let output = aggregate_subjects(
            &[
                detection(CAT_CLASS, 0.72, [0.0, 0.0, 0.3, 0.4]),
                detection(DOG_CLASS, 0.81, [0.35, 0.0, 0.7, 0.5]),
                detection(BICYCLE_CLASS, 0.68, [0.0, 0.5, 0.8, 1.0]),
                detection(PLANT_CLASSES[0], 0.79, [0.8, 0.5, 1.0, 1.0]),
            ],
            FaceSummary::default(),
        );
        let labels = output
            .predictions
            .iter()
            .map(|prediction| prediction.label_id.as_str())
            .collect::<Vec<_>>();
        for expected in ["cat", "dog", "bicycle", "plant"] {
            assert!(labels.contains(&expected), "missing {expected}: {labels:?}");
        }
        assert!(!labels.contains(&"other_animal"), "{labels:?}");
        assert!(!labels.contains(&"other_vehicle"), "{labels:?}");

        let boundary = aggregate_subjects(
            &[
                detection(CAT_CLASS, DETECTION_SCORE_THRESHOLD, [0.0, 0.0, 0.4, 0.4]),
                detection(
                    DOG_CLASS,
                    DETECTION_SCORE_THRESHOLD - 0.01,
                    [0.5, 0.5, 0.8, 0.8],
                ),
            ],
            FaceSummary::default(),
        );
        assert!(
            boundary
                .predictions
                .iter()
                .any(|label| label.label_id == "cat")
        );
        assert!(
            !boundary
                .predictions
                .iter()
                .any(|label| label.label_id == "dog")
        );
    }

    #[test]
    fn broad_groups_exclude_their_focused_members() {
        let output = aggregate_subjects(
            &[
                detection(BIRD_CLASS, 0.80, [0.0, 0.0, 0.2, 0.2]),
                detection(OTHER_ANIMAL_CLASSES[0], 0.75, [0.3, 0.0, 0.6, 0.4]),
                detection(OTHER_VEHICLE_CLASSES[0], 0.70, [0.0, 0.5, 0.5, 0.9]),
                detection(FOOD_CLASSES[3], 0.66, [0.6, 0.5, 0.9, 0.9]),
            ],
            FaceSummary::default(),
        );
        let labels = output
            .predictions
            .iter()
            .map(|prediction| prediction.label_id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            labels,
            &["bird", "other_animal", "other_vehicle", "food"],
            "cutlery must land in 美食"
        );
    }

    #[test]
    fn person_labels_come_only_from_faces() {
        // A person box without a face is a back view, a distant figure or a
        // hand holding an object: none of them is a portrait.
        let back_view = aggregate_subjects(
            &[detection(0, 0.91, [0.0, 0.0, 1.0, 1.0])],
            FaceSummary::default(),
        );
        assert!(
            back_view.predictions.is_empty(),
            "{:?}",
            back_view.predictions
        );

        let one_face = aggregate_subjects(
            &[detection(0, 0.91, [0.0, 0.0, 1.0, 1.0])],
            FaceSummary {
                best_score: 0.82,
                second_score: 0.0,
                count: 1,
            },
        );
        assert_eq!(
            one_face
                .predictions
                .iter()
                .map(|prediction| prediction.label_id.as_str())
                .collect::<Vec<_>>(),
            vec!["single_person"]
        );
        assert_eq!(one_face.predictions[0].similarity, 0.82);

        let two_faces = aggregate_subjects(
            &[],
            FaceSummary {
                best_score: 0.90,
                second_score: 0.74,
                count: 2,
            },
        );
        assert_eq!(two_faces.predictions.len(), 1);
        assert_eq!(two_faces.predictions[0].label_id, "multiple_people");
        // The weaker face carries the confidence, so one clear face beside a
        // doubtful one cannot claim "multiple people" on its own.
        assert_eq!(two_faces.predictions[0].similarity, 0.74);
    }

    #[test]
    fn person_boxes_alone_never_create_a_person_label() {
        let output = aggregate_subjects(
            &[
                detection(0, 0.91, [0.0, 0.0, 1.0, 1.0]),
                detection(0, 0.86, [0.02, 0.02, 0.98, 0.98]),
            ],
            FaceSummary::default(),
        );

        assert!(output.predictions.is_empty(), "{:?}", output.predictions);
    }

    #[test]
    fn person_crop_cache_changes_with_detection_box_and_reuses_identical_crop() {
        let temp = tempfile::tempdir().expect("crop cache directory");
        let source_path = temp.path().join("asset-grid-640-v1.jpg");
        let image = image::RgbImage::from_fn(180, 160, |x, y| {
            image::Rgb([x as u8, y as u8, (x.wrapping_add(y)) as u8])
        });
        let first_detection = detection(0, 0.91, [10.0, 10.0, 80.0, 140.0]);
        let changed_detection = detection(0, 0.91, [90.0, 15.0, 170.0, 130.0]);

        let first = build_person_crops(&image, &source_path, &[first_detection]);
        let repeated = build_person_crops(&image, &source_path, &[first_detection]);
        let changed = build_person_crops(&image, &source_path, &[changed_detection]);

        assert_eq!(first.len(), 1);
        assert_eq!(repeated.len(), 1);
        assert_eq!(changed.len(), 1);
        assert_eq!(first[0].path, repeated[0].path);
        assert_ne!(first[0].path, changed[0].path);
        assert!(first[0].path.is_file());
        assert!(changed[0].path.is_file());
    }

    #[test]
    fn ordinary_objects_cannot_create_a_person_label() {
        let output = aggregate_subjects(
            &[detection(2, 0.99, [0.0, 0.0, 1.0, 1.0])],
            FaceSummary::default(),
        );

        assert_eq!(
            output
                .predictions
                .iter()
                .map(|prediction| prediction.label_id.as_str())
                .collect::<Vec<_>>(),
            vec!["car"]
        );
    }

    #[test]
    fn letterbox_keeps_the_long_edge_at_model_size() {
        let landscape = letterbox_for(&image::RgbImage::new(640, 480));
        assert_eq!(landscape.scale, 1.0);
        assert_eq!(landscape.pad_x, 0.0);
        assert_eq!(landscape.pad_y, 80.0);

        let portrait = letterbox_for(&image::RgbImage::new(480, 640));
        assert_eq!(portrait.scale, 1.0);
        assert_eq!(portrait.pad_x, 80.0);
        assert_eq!(portrait.pad_y, 0.0);

        let square = letterbox_for(&image::RgbImage::new(640, 640));
        assert_eq!(square.scale, 1.0);
        assert_eq!((square.pad_x, square.pad_y), (0.0, 0.0));
    }

    #[test]
    fn letterbox_preprocessing_pads_with_the_ultralytics_fill_colour() {
        let image = image::RgbImage::from_pixel(640, 480, image::Rgb([255, 0, 0]));
        let letterbox = letterbox_for(&image);
        let values = preprocess_yolo(&image, &letterbox);
        let size = YOLO_IMAGE_SIZE;
        let expected_fill = f32::from(YOLO_LETTERBOX_FILL) / 255.0;
        // Row 0 is padding for a 640x480 source; the image starts at pad_y.
        assert!(
            (values[0] - expected_fill).abs() < 1e-6,
            "top row must be letterbox fill"
        );
        let first_image_pixel = letterbox.pad_y as usize * size;
        assert!(
            (values[first_image_pixel] - 1.0).abs() < 1e-6,
            "first image row must be source red"
        );
        assert!(
            (values[(size - 1) * size] - expected_fill).abs() < 1e-6,
            "bottom row must be letterbox fill"
        );
    }

    #[test]
    fn yolo_output_is_decoded_into_source_pixels_and_nms_filtered() {
        // Two anchors: one strong person, one duplicate of the same person.
        let anchors = 2_usize;
        let rows = 4 + COCO_LABEL_COUNT;
        let mut data = vec![0.0_f32; rows * anchors];
        // anchor 0: centre (320, 320), size 100x200 -> box 270..370 x 220..420
        data[0] = 320.0;
        data[anchors] = 320.0;
        data[2 * anchors] = 100.0;
        data[3 * anchors] = 200.0;
        data[(4 + PERSON_CLASS) * anchors] = 0.93;
        // anchor 1: nearly identical box, lower score
        data[1] = 322.0;
        data[anchors + 1] = 321.0;
        data[2 * anchors + 1] = 100.0;
        data[3 * anchors + 1] = 200.0;
        data[(4 + PERSON_CLASS) * anchors + 1] = 0.81;

        let letterbox = Letterbox {
            scale: 1.0,
            pad_x: 0.0,
            pad_y: 80.0,
            source_width: 640,
            source_height: 480,
        };
        let detections = parse_yolo_output(&[1, rows as i64, anchors as i64], &data, &letterbox)
            .expect("valid YOLO output");

        assert_eq!(detections.len(), 1, "duplicate box must be suppressed");
        assert_eq!(detections[0].class_id, PERSON_CLASS);
        assert!((detections[0].score - 0.93).abs() < 1e-6);
        // pad_y must be removed: 220 - 80 = 140.
        assert!((detections[0].bbox[0] - 270.0).abs() < 1e-3);
        assert!((detections[0].bbox[1] - 140.0).abs() < 1e-3);
        assert!((detections[0].bbox[2] - 370.0).abs() < 1e-3);
        assert!((detections[0].bbox[3] - 340.0).abs() < 1e-3);
    }

    #[test]
    fn yolo_output_below_threshold_and_wrong_shape_are_rejected() {
        let anchors = 1_usize;
        let rows = 4 + COCO_LABEL_COUNT;
        let mut data = vec![0.0_f32; rows * anchors];
        data[0] = 100.0;
        data[anchors] = 100.0;
        data[2 * anchors] = 50.0;
        data[3 * anchors] = 50.0;
        data[(4 + CAR_CLASS) * anchors] = DETECTION_SCORE_THRESHOLD - 0.01;

        let letterbox = Letterbox {
            scale: 1.0,
            pad_x: 0.0,
            pad_y: 0.0,
            source_width: 640,
            source_height: 640,
        };
        let detections = parse_yolo_output(&[1, rows as i64, 1], &data, &letterbox)
            .expect("valid shape with a weak score");
        assert!(detections.is_empty());

        let error = parse_yolo_output(&[1, 6, 1], &data, &letterbox)
            .expect_err("wrong channel count must fail");
        assert!(matches!(error, SemanticError::Inference(_)));
    }

    #[test]
    fn per_class_nms_keeps_overlapping_boxes_of_different_classes() {
        let kept = non_max_suppression(vec![
            detection(PERSON_CLASS, 0.90, [0.0, 0.0, 100.0, 100.0]),
            detection(PERSON_CLASS, 0.80, [5.0, 5.0, 105.0, 105.0]),
            detection(DOG_CLASS, 0.85, [0.0, 0.0, 100.0, 100.0]),
        ]);
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].class_id, PERSON_CLASS);
        assert_eq!(kept[1].class_id, DOG_CLASS);
    }

    fn detection(class_id: usize, score: f32, bbox: [f32; 4]) -> Detection {
        Detection {
            class_id,
            score,
            bbox,
        }
    }

    #[test]
    fn yunet_decoder_accepts_official_multiscale_outputs() {
        let mut cls_outputs = Vec::new();
        let mut obj_outputs = Vec::new();
        for stride in YUNET_STRIDES {
            let count = (FACE_IMAGE_SIZE / stride).pow(2);
            let mut cls = vec![0.0; count];
            cls[0] = 1.0;
            let mut obj = vec![0.0; count];
            obj[0] = 1.0;
            cls_outputs.push((vec![1, count as i64, 1], cls));
            obj_outputs.push((vec![1, count as i64, 1], obj));
        }
        let mut ordered = Vec::with_capacity(YUNET_OUTPUT_NAMES.len());
        ordered.extend(cls_outputs);
        ordered.extend(obj_outputs);
        for stride in YUNET_STRIDES {
            let count = (FACE_IMAGE_SIZE / stride).pow(2);
            ordered.push((vec![1, count as i64, 4], vec![0.0; count * 4]));
        }
        for stride in YUNET_STRIDES {
            let count = (FACE_IMAGE_SIZE / stride).pow(2);
            ordered.push((vec![1, count as i64, 10], vec![0.0; count * 10]));
        }

        let faces = parse_yunet_outputs(&ordered).expect("decode YuNet");
        assert_eq!(faces.best_score, 1.0);
    }

    /// Places one YuNet anchor at `anchor` with the given score and pixel box.
    fn put_face(
        stride: usize,
        anchor: usize,
        score: f32,
        bbox: [f32; 4],
        cls: &mut [f32],
        obj: &mut [f32],
        boxes: &mut [f32],
    ) {
        cls[anchor] = score;
        obj[anchor] = score;
        let [x0, y0, width, height] = bbox;
        let cells = (FACE_IMAGE_SIZE / stride) as f32;
        let row = (anchor as f32 / cells).floor();
        let col = anchor as f32 % cells;
        let stride_f = stride as f32;
        boxes[anchor * 4] = (x0 + width / 2.0) / stride_f - col;
        boxes[anchor * 4 + 1] = (y0 + height / 2.0) / stride_f - row;
        boxes[anchor * 4 + 2] = (width / stride_f).ln();
        boxes[anchor * 4 + 3] = (height / stride_f).ln();
    }

    #[test]
    fn yunet_decoder_counts_distinct_faces_and_merges_duplicates() {
        let stride = YUNET_STRIDES[0];
        let count = (FACE_IMAGE_SIZE / stride).pow(2);
        let mut cls = vec![0.0; count];
        let mut obj = vec![0.0; count];
        let mut boxes = vec![0.0; count * 4];
        // One clear face, a near-identical duplicate of it, and a second face
        // far away with a lower score.
        put_face(
            stride,
            0,
            1.0,
            [100.0, 100.0, 80.0, 80.0],
            &mut cls,
            &mut obj,
            &mut boxes,
        );
        put_face(
            stride,
            2,
            0.9,
            [104.0, 104.0, 80.0, 80.0],
            &mut cls,
            &mut obj,
            &mut boxes,
        );
        put_face(
            stride,
            1,
            0.81,
            [400.0, 100.0, 80.0, 80.0],
            &mut cls,
            &mut obj,
            &mut boxes,
        );

        let mut ordered = Vec::with_capacity(YUNET_OUTPUT_NAMES.len());
        ordered.push((vec![1, count as i64, 1], cls));
        for other in YUNET_STRIDES.iter().skip(1) {
            let other_count = (FACE_IMAGE_SIZE / other).pow(2);
            ordered.push((vec![1, other_count as i64, 1], vec![0.0; other_count]));
        }
        ordered.push((vec![1, count as i64, 1], obj));
        for other in YUNET_STRIDES.iter().skip(1) {
            let other_count = (FACE_IMAGE_SIZE / other).pow(2);
            ordered.push((vec![1, other_count as i64, 1], vec![0.0; other_count]));
        }
        ordered.push((vec![1, count as i64, 4], boxes));
        for other in YUNET_STRIDES.iter().skip(1) {
            let other_count = (FACE_IMAGE_SIZE / other).pow(2);
            ordered.push((vec![1, other_count as i64, 4], vec![0.0; other_count * 4]));
        }
        for other in YUNET_STRIDES {
            let other_count = (FACE_IMAGE_SIZE / other).pow(2);
            ordered.push((vec![1, other_count as i64, 10], vec![0.0; other_count * 10]));
        }

        let faces = parse_yunet_outputs(&ordered).expect("decode YuNet");
        assert_eq!(faces.count, 2, "{faces:?}");
        assert!((faces.best_score - 1.0).abs() < 1e-6, "{faces:?}");
        assert!((faces.second_score - 0.81).abs() < 1e-6, "{faces:?}");
    }
}

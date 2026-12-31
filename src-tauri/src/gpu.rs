//! Hardware capability detection for the local inference pipeline.
//!
//! This module separates adapter discovery from DirectML runtime probing.
//! Adapter discovery alone never claims ONNX models can run on the GPU;
//! DirectML availability is reported only after runtime/provider probing.

use std::path::Path;

use serde::{Deserialize, Serialize};

const DISCRETE_MEMORY_HEURISTIC_BYTES: u64 = 256 * 1024 * 1024;
const GIB: u64 = 1024 * 1024 * 1024;
const MIB: u64 = 1024 * 1024;
const SEVEN_AND_HALF_GIB: u64 = 15 * GIB / 2;

/// The CPU path deliberately stays conservative. A wider value is only
/// allowed after DirectML has passed provider and model-session checks.
pub const CPU_ANALYSIS_BATCH_LIMIT: usize = 8;
pub const STANDARD_DIRECTML_ANALYSIS_BATCH_LIMIT: usize = 32;
pub const MAX_DIRECTML_ANALYSIS_BATCH_SIZE: usize = 128;

/// Selectable batch ladder for the settings UI.
///
/// Every tier is a power of two so a configured value always means the same
/// thing across machines, and the backend clamps an explicit request down to
/// the largest tier the live memory budget can still afford instead of
/// refusing the option.
pub const ANALYSIS_BATCH_LADDER: [usize; 8] = [1, 2, 4, 8, 16, 32, 64, 128];

/// Sum of every bundled ONNX graph that stays resident while an analysis
/// batch runs: SigLIP 2 Base joint graph (378,000,135) + Places365 (45,575,731)
/// + YOLO11l (101,664,695) + YuNet (232,589).
/// `bundled_model_weight_bytes_match_the_shipped_graphs` keeps this in sync
/// with the files on disk.
///
/// This is the on-disk size only. It is **not** what DirectML commits: the
/// measured resident stack is `DIRECTML_RESIDENT_STACK_BYTES`.
pub const BUNDLED_MODEL_WEIGHT_BYTES: u64 = 525_473_150;

/// DirectML and ONNX Runtime keep their own arenas, descriptor heaps and
/// staging buffers on top of the graphs and activations.
pub const DIRECTML_RUNTIME_RESERVE_BYTES: u64 = 512 * MIB;

/// Video memory the whole bundled stack commits once every session is loaded.
/// Measured in the shipping app on an RTX 3060 Ti: 2461 MiB of local memory
/// with all sessions resident while SigLIP 2 SO400M (vision + text) was the
/// topic model. The bundled topic model is now the much smaller SigLIP 2 Base
/// joint graph, whose own resident cost measured 1869 MiB with `vram-probe`,
/// so this value is kept as a conservative upper bound rather than re-derived.
pub const DIRECTML_RESIDENT_STACK_BYTES: u64 = 2461 * MIB;

/// Video memory one extra image costs inside a batch. Measured with
/// `vram-probe` on SigLIP 2 Base/16-224 + DirectML: 1869 MiB after load,
/// 2200 MiB at batch 8 and 2488 MiB at batch 16, i.e. ~40 MiB per image.
/// The constant keeps a margin over the measurement. The previous
/// SigLIP 2 SO400M 384 stack cost ~225-240 MiB per image, which is why a
/// batch of 48 used to overflow the card.
pub const MEASURED_ACTIVATION_BYTES_PER_IMAGE: u64 = 64 * MIB;

/// Live local video memory for one adapter, straight from DXGI.
///
/// `budget_bytes` is what Windows currently allows this process to use;
/// `current_usage_bytes` includes every other process on the machine, so the
/// tier table alone is not enough to size a batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterMemoryUsage {
    pub budget_bytes: u64,
    pub current_usage_bytes: u64,
    pub available_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GpuProviderStatus {
    pub id: String,
    pub state: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GpuAdapterInfo {
    pub index: u32,
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub dedicated_vram_bytes: u64,
    pub shared_system_memory_bytes: u64,
    pub is_software: bool,
    /// A hardware adapter with dedicated memory is a first-pass signal for
    /// the product's "independent GPU" option. Provider initialization is
    /// still the final availability check.
    pub is_discrete_candidate: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GpuCapabilities {
    pub status: String,
    pub message: String,
    pub adapters: Vec<GpuAdapterInfo>,
    pub selected_adapter_index: Option<u32>,
    pub dedicated_gpu_available: bool,
    pub directml: GpuProviderStatus,
    /// A conservative capacity tier derived from dedicated VRAM. This is a
    /// scheduling ceiling, not a claim about live VRAM usage.
    pub recommended_analysis_batch_size: usize,
    /// Highest batch the live memory budget can still afford. `0` when the
    /// adapter could not be queried; the standard tier is used instead.
    pub high_capacity_batch_ceiling: usize,
    /// Live local video memory of the selected adapter at detection time.
    pub adapter_memory: Option<AdapterMemoryUsage>,
}

/// Return the suggested starting DirectML batch for a physical adapter.
///
/// The model stack contains several sessions (Places365, SigLIP 2, YOLO11l
/// and YuNet), so the tier intentionally leaves headroom instead of mapping
/// every byte of VRAM to a larger batch. It is only the pre-selected value in
/// the settings dialog; the user may raise it up to the live memory budget
/// (`high_capacity_batch_ceiling`) and a recognized allocation failure can
/// still reduce the batch further in the worker.
pub fn recommended_directml_batch_size(dedicated_vram_bytes: u64) -> usize {
    if dedicated_vram_bytes < 2 * GIB {
        2
    } else if dedicated_vram_bytes < 4 * GIB {
        4
    } else if dedicated_vram_bytes < 6 * GIB {
        8
    } else if dedicated_vram_bytes < SEVEN_AND_HALF_GIB {
        16
    } else if dedicated_vram_bytes < 16 * GIB {
        24
    } else {
        STANDARD_DIRECTML_ANALYSIS_BATCH_LIMIT
    }
}

/// Largest selectable tier at or below `cap`. Used so a manual request never
/// turns into an off-ladder batch (e.g. 67) that the UI cannot represent.
pub fn largest_available_batch_tier(cap: usize) -> usize {
    ANALYSIS_BATCH_LADDER
        .iter()
        .rev()
        .copied()
        .find(|tier| *tier <= cap.max(1))
        .unwrap_or(1)
}

pub fn analysis_batch_limit_for_backend(
    capabilities: &GpuCapabilities,
    backend: crate::semantic::ExecutionBackend,
    configured_batch_size: usize,
) -> usize {
    if backend == crate::semantic::ExecutionBackend::DirectMl
        && capabilities.selected_adapter_index.is_some()
    {
        // The user picks the target; the live budget decides what actually
        // runs. An unqueried adapter (ceiling 0) still allows the standard
        // 1-32 window, and a measured budget can unlock 64/128.
        let ceiling = if capabilities.high_capacity_batch_ceiling > 0 {
            capabilities
                .high_capacity_batch_ceiling
                .min(MAX_DIRECTML_ANALYSIS_BATCH_SIZE)
        } else {
            STANDARD_DIRECTML_ANALYSIS_BATCH_LIMIT
        };
        largest_available_batch_tier(configured_batch_size.min(ceiling))
    } else {
        CPU_ANALYSIS_BATCH_LIMIT
    }
}

/// Largest batch the live memory budget can still afford.
///
/// Measured on an RTX 3060 Ti with `vram-probe` (SigLIP 2 Base/16-224 on
/// DirectML): loading the session commits ~1869 MiB and every extra image in a
/// batch costs ~40 MiB of activations, and **nothing is released when the
/// batch shrinks again** - a run at 16 kept 2488 MiB committed afterwards.
/// The budget therefore has to be spent once, up front: whatever the sessions
/// already committed counts as spent, and the resident stack is assumed even
/// when the sessions have not been created yet.
pub fn directml_batch_budget(memory: AdapterMemoryUsage) -> usize {
    let committed = memory
        .current_usage_bytes
        .max(DIRECTML_RESIDENT_STACK_BYTES);
    let usable = memory
        .budget_bytes
        .saturating_sub(committed + DIRECTML_RUNTIME_RESERVE_BYTES);
    let affordable =
        (usable / MEASURED_ACTIVATION_BYTES_PER_IMAGE).min(MAX_DIRECTML_ANALYSIS_BATCH_SIZE as u64);
    (affordable as usize).max(1)
}

/// True when the process holds more local video memory than a freshly loaded
/// stack plus a single-image batch needs, i.e. buffers retained from an
/// earlier, larger batch.
///
/// DirectML never hands those buffers back - a probe run at batch 16 kept
/// 2488 MiB committed after the batch went back to 1 - so the sessions have
/// to be dropped and recreated before a smaller batch can run at all.
pub fn sessions_hold_retained_memory(memory: AdapterMemoryUsage) -> bool {
    let fresh_stack = DIRECTML_RESIDENT_STACK_BYTES
        + DIRECTML_RUNTIME_RESERVE_BYTES
        + MEASURED_ACTIVATION_BYTES_PER_IMAGE;
    memory.current_usage_bytes > fresh_stack
}

/// Suggested batch for the settings dialog: the adapter tier, capped by the
/// live budget so a busy GPU starts from a value it can actually afford.
pub fn recommended_directml_batch_size_for_memory(
    dedicated_vram_bytes: u64,
    memory: Option<AdapterMemoryUsage>,
) -> usize {
    let tier = recommended_directml_batch_size(dedicated_vram_bytes);
    match memory {
        Some(memory) => tier.min(directml_batch_budget(memory)),
        None => tier,
    }
}

#[cfg(windows)]
pub fn query_adapter_memory_usage(adapter_index: u32) -> Option<AdapterMemoryUsage> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO,
        IDXGIAdapter3, IDXGIFactory1,
    };
    use windows::core::Interface;

    let factory = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.ok()?;
    let adapter = unsafe { factory.EnumAdapters1(adapter_index) }.ok()?;
    let adapter3 = adapter.cast::<IDXGIAdapter3>().ok()?;
    let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
    unsafe {
        adapter3
            .QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info)
            .ok()?;
    }
    Some(AdapterMemoryUsage {
        budget_bytes: info.Budget,
        current_usage_bytes: info.CurrentUsage,
        available_bytes: info.Budget.saturating_sub(info.CurrentUsage),
    })
}

#[cfg(not(windows))]
pub fn query_adapter_memory_usage(_adapter_index: u32) -> Option<AdapterMemoryUsage> {
    None
}

/// Fill in the live adapter memory and recompute both the standard ceiling and
/// the high-capacity ceiling from it.
///
/// Detection alone only knows the total dedicated VRAM; the batch actually run
/// by the worker must respect what is free right now, otherwise a second app
/// on the same GPU turns a "recommended" batch into an out-of-memory retry.
pub fn enrich_with_live_memory(capabilities: &mut GpuCapabilities) {
    let Some(selected_index) = capabilities.selected_adapter_index else {
        capabilities.adapter_memory = None;
        capabilities.high_capacity_batch_ceiling = 0;
        return;
    };
    let adapter_memory = query_adapter_memory_usage(selected_index);
    capabilities.adapter_memory = adapter_memory;
    if let Some(adapter) = capabilities
        .adapters
        .iter()
        .find(|adapter| adapter.index == selected_index)
    {
        capabilities.recommended_analysis_batch_size = recommended_directml_batch_size_for_memory(
            adapter.dedicated_vram_bytes,
            adapter_memory,
        );
    }
    capabilities.high_capacity_batch_ceiling =
        adapter_memory.map(directml_batch_budget).unwrap_or(0);
}

pub fn detect_gpu_capabilities_with_runtime(runtime_path: &Path) -> GpuCapabilities {
    let mut capabilities = detect_gpu_capabilities();
    if capabilities.dedicated_gpu_available {
        capabilities.directml = probe_directml_provider(runtime_path);
        if capabilities.directml.state == "ready" {
            enrich_with_live_memory(&mut capabilities);
        } else {
            capabilities.recommended_analysis_batch_size = CPU_ANALYSIS_BATCH_LIMIT;
            capabilities.high_capacity_batch_ceiling = 0;
        }
        capabilities.message = match capabilities.directml.state.as_str() {
            "ready" => match capabilities.adapter_memory {
                Some(memory) => format!(
                    "已检测到独立 GPU，DirectML Provider 已就绪；可用显存 {:.1} GiB / 预算 {:.1} GiB。",
                    memory.available_bytes as f64 / GIB as f64,
                    memory.budget_bytes as f64 / GIB as f64
                ),
                None => "已检测到独立 GPU，DirectML Provider 已就绪；分析可按设置使用 GPU。".into(),
            },
            "error" => format!(
                "已检测到独立 GPU，但 DirectML 初始化失败；当前分析使用 CPU。{}",
                capabilities.directml.message
            ),
            _ => "已检测到独立 GPU，但 DirectML Provider 不可用；当前分析使用 CPU。".into(),
        };
    } else {
        capabilities.directml =
            directml_unavailable("当前未检测到满足策略的独立 GPU，DirectML 加速选项不可用。");
        capabilities.recommended_analysis_batch_size = CPU_ANALYSIS_BATCH_LIMIT;
        capabilities.high_capacity_batch_ceiling = 0;
        capabilities.adapter_memory = None;
    }
    capabilities
}

pub fn probe_directml_provider(runtime_path: &Path) -> GpuProviderStatus {
    if !cfg!(windows) {
        return directml_unavailable("DirectML 仅在 Windows 桌面版本中可用。");
    }
    if let Err(error) =
        crate::semantic::verify_sha256(runtime_path, crate::semantic::RUNTIME_SHA256)
    {
        return directml_error(format!("ONNX Runtime 主 DLL 校验失败：{error}"));
    }
    if let Err(error) = crate::semantic::initialize_ort(runtime_path) {
        return directml_error(format!("ONNX Runtime 初始化失败：{error}"));
    }

    use ort::ep::ExecutionProvider;
    match ort::ep::DirectML::default().is_available() {
        Ok(true) => GpuProviderStatus {
            id: "directml".into(),
            state: "ready".into(),
            message: "DirectML Provider 已注册；模型装载时仍会进行会话自检。".into(),
        },
        Ok(false) => {
            directml_unavailable("当前分发的 ONNX Runtime 未包含可用的 DirectML Provider。")
        }
        Err(error) => directml_error(format!("DirectML Provider 探测失败：{error}")),
    }
}

pub fn detect_gpu_capabilities() -> GpuCapabilities {
    #[cfg(windows)]
    {
        detect_windows_gpu_capabilities()
    }

    #[cfg(not(windows))]
    {
        GpuCapabilities {
            status: "unsupported_platform".into(),
            message: "当前版本只在 Windows 上检测独立 GPU；分析仍使用 CPU。".into(),
            adapters: Vec::new(),
            selected_adapter_index: None,
            dedicated_gpu_available: false,
            directml: directml_not_configured(),
            recommended_analysis_batch_size: CPU_ANALYSIS_BATCH_LIMIT,
            high_capacity_batch_ceiling: 0,
            adapter_memory: None,
        }
    }
}

fn directml_not_configured() -> GpuProviderStatus {
    GpuProviderStatus {
        id: "directml".into(),
        state: "not_configured".into(),
        message: "DirectML Provider 尚未完成运行库自检，当前分析使用 CPU。".into(),
    }
}

fn directml_unavailable(message: impl Into<String>) -> GpuProviderStatus {
    GpuProviderStatus {
        id: "directml".into(),
        state: "unavailable".into(),
        message: message.into(),
    }
}

fn directml_error(message: impl Into<String>) -> GpuProviderStatus {
    GpuProviderStatus {
        id: "directml".into(),
        state: "error".into(),
        message: message.into(),
    }
}

fn is_discrete_candidate(is_software: bool, dedicated_vram_bytes: u64) -> bool {
    !is_software && dedicated_vram_bytes >= DISCRETE_MEMORY_HEURISTIC_BYTES
}

#[cfg(windows)]
fn detect_windows_gpu_capabilities() -> GpuCapabilities {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1,
    };

    let factory = match unsafe { CreateDXGIFactory1::<IDXGIFactory1>() } {
        Ok(factory) => factory,
        Err(error) => {
            return GpuCapabilities {
                status: "detection_failed".into(),
                message: format!("无法枚举 Windows 图形适配器：{error}"),
                adapters: Vec::new(),
                selected_adapter_index: None,
                dedicated_gpu_available: false,
                directml: directml_not_configured(),
                recommended_analysis_batch_size: CPU_ANALYSIS_BATCH_LIMIT,
                high_capacity_batch_ceiling: 0,
                adapter_memory: None,
            };
        }
    };

    let mut adapters = Vec::new();
    for index in 0..u32::MAX {
        let adapter = match unsafe { factory.EnumAdapters1(index) } {
            Ok(adapter) => adapter,
            Err(_) => break,
        };
        let description = match unsafe { adapter.GetDesc1() } {
            Ok(description) => description,
            Err(_) => continue,
        };
        let is_software = (description.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0;
        let dedicated_vram_bytes = description.DedicatedVideoMemory as u64;
        adapters.push(GpuAdapterInfo {
            index,
            name: utf16_string(&description.Description),
            vendor_id: description.VendorId,
            device_id: description.DeviceId,
            dedicated_vram_bytes,
            shared_system_memory_bytes: description.SharedSystemMemory as u64,
            is_software,
            is_discrete_candidate: is_discrete_candidate(is_software, dedicated_vram_bytes),
        });
    }

    let selected_adapter_index = adapters
        .iter()
        .filter(|adapter| adapter.is_discrete_candidate)
        .max_by_key(|adapter| adapter.dedicated_vram_bytes)
        .map(|adapter| adapter.index);
    let dedicated_gpu_available = selected_adapter_index.is_some();
    let status = if dedicated_gpu_available {
        "hardware_detected"
    } else if adapters.iter().any(|adapter| !adapter.is_software) {
        "integrated_only"
    } else {
        "no_gpu"
    };
    let recommended_analysis_batch_size = selected_adapter_index
        .and_then(|selected_index| {
            adapters
                .iter()
                .find(|adapter| adapter.index == selected_index)
        })
        .map(|adapter| recommended_directml_batch_size(adapter.dedicated_vram_bytes))
        .unwrap_or(CPU_ANALYSIS_BATCH_LIMIT);
    let message = if dedicated_gpu_available {
        "已检测到独立 GPU；DirectML Provider 尚未接入，当前分析仍使用 CPU。".into()
    } else if status == "integrated_only" {
        "仅检测到集成或共享显存适配器；按当前策略不启用独立 GPU 加速。".into()
    } else {
        "未检测到可用的硬件 GPU；当前分析使用 CPU。".into()
    };

    GpuCapabilities {
        status: status.into(),
        message,
        adapters,
        selected_adapter_index,
        dedicated_gpu_available,
        directml: directml_not_configured(),
        recommended_analysis_batch_size,
        high_capacity_batch_ceiling: 0,
        adapter_memory: None,
    }
}

#[cfg(windows)]
fn utf16_string(value: &[u16]) -> String {
    let end = value
        .iter()
        .position(|character| *character == 0)
        .unwrap_or(value.len());
    String::from_utf16_lossy(&value[..end]).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::{
        ANALYSIS_BATCH_LADDER, MAX_DIRECTML_ANALYSIS_BATCH_SIZE, analysis_batch_limit_for_backend,
        directml_batch_budget, is_discrete_candidate, largest_available_batch_tier,
        recommended_directml_batch_size, recommended_directml_batch_size_for_memory,
    };
    use crate::semantic::ExecutionBackend;

    #[test]
    fn software_adapter_is_never_classified_as_discrete() {
        assert!(!is_discrete_candidate(true, 8 * 1024 * 1024 * 1024));
    }

    #[test]
    fn dedicated_memory_is_only_a_first_pass_candidate_signal() {
        assert!(!is_discrete_candidate(false, 128 * 1024 * 1024));
        assert!(is_discrete_candidate(false, 4 * 1024 * 1024 * 1024));
    }

    #[test]
    fn directml_batch_tiers_leave_headroom_for_the_model_stack() {
        assert_eq!(recommended_directml_batch_size(super::GIB), 2);
        assert_eq!(recommended_directml_batch_size(4 * super::GIB), 8);
        assert_eq!(recommended_directml_batch_size(6 * super::GIB), 16);
        assert_eq!(
            recommended_directml_batch_size(super::SEVEN_AND_HALF_GIB - 1),
            16
        );
        assert_eq!(
            recommended_directml_batch_size(super::SEVEN_AND_HALF_GIB),
            24
        );
        assert_eq!(recommended_directml_batch_size(8 * super::GIB), 24);
        assert_eq!(recommended_directml_batch_size(12 * super::GIB), 24);
        assert_eq!(recommended_directml_batch_size(16 * super::GIB), 32);
    }

    #[test]
    fn selectable_batch_ladder_is_powers_of_two() {
        assert_eq!(ANALYSIS_BATCH_LADDER, [1, 2, 4, 8, 16, 32, 64, 128]);
        assert_eq!(largest_available_batch_tier(0), 1);
        assert_eq!(largest_available_batch_tier(67), 64);
        assert_eq!(largest_available_batch_tier(33), 32);
        assert_eq!(largest_available_batch_tier(200), 128);
    }

    #[test]
    fn directml_honours_explicit_targets_within_the_live_budget() {
        let capabilities = super::GpuCapabilities {
            status: "hardware_detected".into(),
            message: String::new(),
            adapters: Vec::new(),
            selected_adapter_index: Some(0),
            dedicated_gpu_available: true,
            directml: super::GpuProviderStatus {
                id: "directml".into(),
                state: "ready".into(),
                message: String::new(),
            },
            recommended_analysis_batch_size: 16,
            high_capacity_batch_ceiling: 67,
            adapter_memory: None,
        };

        assert_eq!(
            analysis_batch_limit_for_backend(&capabilities, ExecutionBackend::DirectMl, 16),
            16
        );
        assert_eq!(
            analysis_batch_limit_for_backend(&capabilities, ExecutionBackend::DirectMl, 32),
            32,
            "32 must be honoured when the measured budget affords it"
        );
        assert_eq!(
            analysis_batch_limit_for_backend(&capabilities, ExecutionBackend::DirectMl, 64),
            64
        );
        assert_eq!(
            analysis_batch_limit_for_backend(&capabilities, ExecutionBackend::DirectMl, 128),
            64,
            "128 degrades to the largest tier the budget still affords"
        );
    }

    #[test]
    fn an_unqueried_adapter_still_allows_the_standard_window() {
        let capabilities = super::GpuCapabilities {
            status: "hardware_detected".into(),
            message: String::new(),
            adapters: Vec::new(),
            selected_adapter_index: Some(0),
            dedicated_gpu_available: true,
            directml: super::GpuProviderStatus {
                id: "directml".into(),
                state: "ready".into(),
                message: String::new(),
            },
            recommended_analysis_batch_size: 16,
            high_capacity_batch_ceiling: 0,
            adapter_memory: None,
        };

        assert_eq!(
            analysis_batch_limit_for_backend(&capabilities, ExecutionBackend::DirectMl, 32),
            32
        );
        assert_eq!(
            analysis_batch_limit_for_backend(&capabilities, ExecutionBackend::DirectMl, 128),
            32,
            "without live memory data 64/128 stay behind the standard window"
        );
    }

    #[test]
    fn cpu_backend_never_uses_the_directml_capacity_tier() {
        let capabilities = super::GpuCapabilities {
            status: "hardware_detected".into(),
            message: String::new(),
            adapters: Vec::new(),
            selected_adapter_index: Some(0),
            dedicated_gpu_available: true,
            directml: super::GpuProviderStatus {
                id: "directml".into(),
                state: "ready".into(),
                message: String::new(),
            },
            recommended_analysis_batch_size: 32,
            high_capacity_batch_ceiling: 128,
            adapter_memory: None,
        };
        assert_eq!(
            analysis_batch_limit_for_backend(&capabilities, ExecutionBackend::Cpu, 128),
            super::CPU_ANALYSIS_BATCH_LIMIT
        );
    }

    #[test]
    fn eight_gib_tier_targets_are_clipped_by_the_live_budget() {
        let capabilities = super::GpuCapabilities {
            status: "hardware_detected".into(),
            message: String::new(),
            adapters: Vec::new(),
            selected_adapter_index: Some(0),
            dedicated_gpu_available: true,
            directml: super::GpuProviderStatus {
                id: "directml".into(),
                state: "ready".into(),
                message: String::new(),
            },
            recommended_analysis_batch_size: 24,
            high_capacity_batch_ceiling: 64,
            adapter_memory: None,
        };

        assert_eq!(
            analysis_batch_limit_for_backend(&capabilities, ExecutionBackend::DirectMl, 32),
            32
        );
        assert_eq!(
            analysis_batch_limit_for_backend(&capabilities, ExecutionBackend::DirectMl, 48),
            32,
            "an off-ladder request snaps down to the nearest tier"
        );
        assert_eq!(
            analysis_batch_limit_for_backend(&capabilities, ExecutionBackend::DirectMl, 128),
            64,
            "the configured target must never exceed what the live budget affords"
        );
    }

    #[test]
    fn budget_subtracts_the_committed_stack_and_the_runtime_reserve() {
        let per_image = super::MEASURED_ACTIVATION_BYTES_PER_IMAGE;
        let resident = super::DIRECTML_RESIDENT_STACK_BYTES;
        let reserve = super::DIRECTML_RUNTIME_RESERVE_BYTES;
        let memory = |budget: u64, usage: u64| super::AdapterMemoryUsage {
            budget_bytes: budget,
            current_usage_bytes: usage,
            available_bytes: budget.saturating_sub(usage),
        };

        assert_eq!(directml_batch_budget(memory(resident + reserve, 0)), 1);
        assert_eq!(
            directml_batch_budget(memory(resident + reserve + 10 * per_image, 0)),
            10
        );
        assert_eq!(
            directml_batch_budget(memory(resident + reserve + 10 * per_image, resident)),
            10
        );
        assert_eq!(
            directml_batch_budget(memory(64 * super::GIB, 0)),
            MAX_DIRECTML_ANALYSIS_BATCH_SIZE
        );
        assert_eq!(
            directml_batch_budget(memory(8 * super::GIB, 14 * super::GIB)),
            1,
            "an exhausted adapter still gets a single image to fail fast"
        );
    }

    #[test]
    fn a_busy_adapter_never_advertises_a_batch_it_cannot_afford() {
        let per_image = super::MEASURED_ACTIVATION_BYTES_PER_IMAGE;
        let resident = super::DIRECTML_RESIDENT_STACK_BYTES;
        let memory = super::AdapterMemoryUsage {
            budget_bytes: resident + super::DIRECTML_RUNTIME_RESERVE_BYTES + 3 * per_image,
            current_usage_bytes: resident,
            available_bytes: super::DIRECTML_RUNTIME_RESERVE_BYTES + 3 * per_image,
        };

        assert_eq!(
            recommended_directml_batch_size_for_memory(8 * super::GIB, Some(memory)),
            3
        );
        assert_eq!(
            recommended_directml_batch_size_for_memory(8 * super::GIB, None),
            recommended_directml_batch_size(8 * super::GIB)
        );
    }

    #[test]
    fn retained_buffers_are_detected_before_a_smaller_batch_runs() {
        let fresh = super::DIRECTML_RESIDENT_STACK_BYTES
            + super::DIRECTML_RUNTIME_RESERVE_BYTES
            + super::MEASURED_ACTIVATION_BYTES_PER_IMAGE;
        let memory = |usage: u64| super::AdapterMemoryUsage {
            budget_bytes: 8 * super::GIB,
            current_usage_bytes: usage,
            available_bytes: 8 * super::GIB - usage.min(8 * super::GIB),
        };

        assert!(!super::sessions_hold_retained_memory(memory(fresh)));
        assert!(!super::sessions_hold_retained_memory(memory(0)));
        assert!(super::sessions_hold_retained_memory(memory(
            fresh + super::MEASURED_ACTIVATION_BYTES_PER_IMAGE
        )));
        assert!(super::sessions_hold_retained_memory(memory(
            14 * super::GIB
        )));
    }

    #[test]
    fn bundled_model_weight_bytes_match_the_shipped_graphs() {
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/models");
        let expected = [
            ("siglip2-base-patch16-224/model_int8.onnx", 378_000_135u64),
            ("subject-yolo11l/yolo11l_640.onnx", 101_664_695),
            ("places365-resnet18/resnet18_places365.onnx", 45_575_731),
            ("subject-yunet/face_detection_yunet_2023mar.onnx", 232_589),
        ];
        let mut total = 0u64;
        for (relative, size) in expected {
            let metadata = std::fs::metadata(manifest.join(relative))
                .unwrap_or_else(|error| panic!("{relative} is missing: {error}"));
            assert_eq!(metadata.len(), size, "{relative} changed size");
            total += size;
        }
        assert_eq!(total, super::BUNDLED_MODEL_WEIGHT_BYTES);
    }

    #[cfg(windows)]
    #[test]
    fn windows_detection_returns_a_consistent_provider_contract() {
        let capabilities = super::detect_gpu_capabilities();
        assert!(
            [
                "hardware_detected",
                "integrated_only",
                "no_gpu",
                "detection_failed"
            ]
            .contains(&capabilities.status.as_str())
        );
        assert_eq!(
            capabilities.dedicated_gpu_available,
            capabilities.selected_adapter_index.is_some()
        );
        assert_eq!(capabilities.directml.state, "not_configured");
        if let Some(selected_index) = capabilities.selected_adapter_index {
            let selected = capabilities
                .adapters
                .iter()
                .find(|adapter| adapter.index == selected_index)
                .expect("selected adapter must be present in the enumeration");
            assert!(selected.is_discrete_candidate);
            assert!(!selected.is_software);
        }
    }
}

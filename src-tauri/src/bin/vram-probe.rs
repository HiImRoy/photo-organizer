//! Measure the real DirectML video-memory cost of the bundled model stack.
//!
//! The production batch budget used to assume "weights == file size" and a
//! guessed per-image activation cost. Both are wrong on DirectML, so this probe
//! loads one classifier, runs a list of batch sizes in a single process and
//! reports the adapter's local video memory after loading, at peak during each
//! batch size, and after the run. The "after" column is what exposes buffers
//! that are never released when the batch size goes back down.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use clap::Parser;
use photo_organizer_lib::gpu::{detect_gpu_capabilities, query_adapter_memory_usage};
use photo_organizer_lib::semantic::{
    DEFAULT_TOPIC_MODEL, ExecutionBackend, OpenVocabularyClipClassifier, SemanticClassifier,
    TopicModelKind, discover_benchmark_thumbnails, topic_model_resource_dir,
};

#[derive(Debug, Parser)]
#[command(
    name = "vram-probe",
    about = "Measure DirectML video memory per batch size for a bundled classifier"
)]
struct Arguments {
    /// Directory holding application-owned grid-640-v1 thumbnails.
    #[arg(long, value_name = "DIR")]
    images: PathBuf,

    /// Comma separated batch sizes, run in order inside one process.
    #[arg(long, default_value = "1,8,24")]
    batch_sizes: String,

    /// Profile id, e.g. siglip2-base or siglip2-so400m-patch14-384.
    #[arg(long, value_name = "ID")]
    profile: Option<String>,

    #[arg(long, value_name = "DIR")]
    model_dir: Option<PathBuf>,

    #[arg(long, value_name = "onnxruntime.dll")]
    runtime: Option<PathBuf>,
}

struct VramSampler {
    stop: Arc<AtomicBool>,
    peak: Arc<AtomicU64>,
    handle: Option<thread::JoinHandle<()>>,
}

impl VramSampler {
    fn start(adapter_index: u32) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let peak = Arc::new(AtomicU64::new(0));
        let stop_flag = Arc::clone(&stop);
        let peak_value = Arc::clone(&peak);
        let handle = thread::spawn(move || {
            while !stop_flag.load(Ordering::Relaxed) {
                if let Some(memory) = query_adapter_memory_usage(adapter_index) {
                    peak_value.fetch_max(memory.current_usage_bytes, Ordering::Relaxed);
                }
                thread::sleep(Duration::from_millis(150));
            }
        });
        Self {
            stop,
            peak,
            handle: Some(handle),
        }
    }

    fn take_peak(&self) -> u64 {
        self.peak.swap(0, Ordering::Relaxed)
    }

    fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn mib(bytes: u64) -> f64 {
    bytes as f64 / 1024.0 / 1024.0
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("vram-probe: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let arguments = Arguments::parse();
    let batch_sizes: Vec<usize> = arguments
        .batch_sizes
        .split(',')
        .filter_map(|value| value.trim().parse::<usize>().ok())
        .filter(|value| *value >= 1)
        .collect();
    if batch_sizes.is_empty() {
        return Err("--batch-sizes must list at least one positive integer".into());
    }

    let images = discover_benchmark_thumbnails(&arguments.images);
    if images.is_empty() {
        return Err("--images contains no application-owned grid-640-v1 thumbnails".into());
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let topic_model = arguments
        .profile
        .as_deref()
        .and_then(TopicModelKind::parse)
        .unwrap_or(DEFAULT_TOPIC_MODEL);
    let model_dir = arguments.model_dir.unwrap_or_else(|| {
        topic_model_resource_dir(
            &manifest_dir
                .join("resources")
                .join("models")
                .join("siglip2-base-patch16-224"),
            topic_model,
        )
    });
    let runtime = arguments.runtime.unwrap_or_else(|| {
        manifest_dir
            .join("resources")
            .join("runtime")
            .join("onnxruntime.dll")
    });

    let capabilities = detect_gpu_capabilities();
    let adapter_index = capabilities
        .selected_adapter_index
        .ok_or("no discrete adapter was detected")?;
    let baseline =
        query_adapter_memory_usage(adapter_index).ok_or("could not query adapter video memory")?;
    println!(
        "adapter {adapter_index}: budget {:.0} MiB, usage before load {:.0} MiB",
        mib(baseline.budget_bytes),
        mib(baseline.current_usage_bytes)
    );

    let sampler = VramSampler::start(adapter_index);
    let classifier = OpenVocabularyClipClassifier::load_with_backend(
        topic_model,
        &model_dir,
        &runtime,
        ExecutionBackend::DirectMl,
    )?;
    sampler.take_peak();
    let after_load = query_adapter_memory_usage(adapter_index)
        .map(|memory| memory.current_usage_bytes)
        .unwrap_or(0);
    println!("after load: {:.0} MiB", mib(after_load));

    println!("batch,peak_mib,after_mib,delta_per_image_mib");
    let mut previous_after = after_load;
    for batch_size in batch_sizes {
        let chunk: Vec<PathBuf> = images.iter().take(batch_size).cloned().collect();
        let result = classifier.classify_batch(&chunk, ExecutionBackend::DirectMl);
        let peak = sampler.take_peak();
        let after = query_adapter_memory_usage(adapter_index)
            .map(|memory| memory.current_usage_bytes)
            .unwrap_or(0);
        let delta = mib(after.saturating_sub(previous_after)) / batch_size as f64;
        println!("{batch_size},{:.0},{:.0},{delta:.1}", mib(peak), mib(after),);
        previous_after = after;
        if let Err(error) = result {
            println!("  batch {batch_size} failed: {error}");
        }
    }

    drop(classifier);
    thread::sleep(Duration::from_millis(800));
    let after_drop = query_adapter_memory_usage(adapter_index)
        .map(|memory| memory.current_usage_bytes)
        .unwrap_or(0);
    println!("after dropping the sessions: {:.0} MiB", mib(after_drop));

    sampler.stop();
    Ok(())
}

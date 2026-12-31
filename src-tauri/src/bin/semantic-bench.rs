//! Measure the per-image cost of one bundled topic model profile.
//!
//! Loads the profile exactly like the application does, encodes a couple of
//! text prompts once, then times `classify_batch` over the given images and
//! prints throughput. Used to compare SigLIP 2 SO400M/14-384 against
//! SigLIP 2 Base/16-224 on the same thumbnails.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use clap::Parser;
use photo_organizer_lib::semantic::{
    ExecutionBackend, OpenVocabularyClipClassifier, SemanticClassifier, TopicModelKind,
    topic_model_resource_dir,
};

#[derive(Debug, Parser)]
#[command(name = "semantic-bench", about = "Time one topic model profile")]
struct Arguments {
    /// File with one image path per line.
    #[arg(long, value_name = "FILE")]
    list: PathBuf,

    /// Profile id, e.g. siglip2-base or siglip2-so400m-patch14-384.
    #[arg(long, value_name = "ID")]
    profile: String,

    #[arg(long, value_name = "N", default_value_t = 8)]
    batch: usize,

    #[arg(long, value_name = "DIR")]
    model_dir: Option<PathBuf>,

    #[arg(long, value_name = "onnxruntime.dll")]
    runtime: Option<PathBuf>,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("semantic-bench: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let arguments = Arguments::parse();
    let list = std::fs::read_to_string(&arguments.list)?;
    let images: Vec<PathBuf> = list
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .collect();
    if images.is_empty() {
        return Err("--list contains no paths".into());
    }
    let topic_model = TopicModelKind::parse(&arguments.profile)
        .ok_or_else(|| format!("unknown profile: {}", arguments.profile))?;

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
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

    let load_started = Instant::now();
    let classifier = OpenVocabularyClipClassifier::load_with_backend(
        topic_model,
        &model_dir,
        &runtime,
        ExecutionBackend::DirectMl,
    )?;
    let load_elapsed = load_started.elapsed();

    let text_started = Instant::now();
    let prompts = vec!["a photo of a person".to_string()];
    let embeddings = classifier.encode_text(&prompts)?;
    let text_elapsed = text_started.elapsed();
    if embeddings.is_empty() {
        return Err("text encoder returned no embeddings".into());
    }

    let batch = arguments.batch.max(1);
    let mut dimensions = 0;
    let started = Instant::now();
    for chunk in images.chunks(batch) {
        let outputs = classifier.classify_batch(chunk, ExecutionBackend::DirectMl)?;
        for output in &outputs {
            dimensions = output.embedding.len();
        }
    }
    let elapsed = started.elapsed();
    let seconds = elapsed.as_secs_f64();
    println!("profile: {}", topic_model.id());
    println!("images: {}", images.len());
    println!("batch: {batch}");
    println!("embedding dimensions: {dimensions}");
    println!("load seconds: {:.2}", load_elapsed.as_secs_f64());
    println!("text seconds: {:.2}", text_elapsed.as_secs_f64());
    println!("vision seconds: {seconds:.2}");
    println!("images per second: {:.2}", images.len() as f64 / seconds);
    println!(
        "milliseconds per image: {:.1}",
        seconds * 1000.0 / images.len() as f64
    );
    Ok(())
}

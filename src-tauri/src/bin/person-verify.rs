//! Check whether the SigLIP 2 SO400M embedding can separate real people from
//! the false positives YOLO11l produces on hands, feet and objects.
//!
//! Prints, per image, the best cosine similarity against a set of person
//! prompts and against a set of distractor prompts, plus the margin.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use photo_organizer_lib::semantic::{
    ExecutionBackend, OpenVocabularyClipClassifier, SemanticClassifier, TopicModelKind,
};

const PERSON_PROMPTS: [&str; 8] = [
    "a photo of a person",
    "a photo of people",
    "a portrait of a person",
    "a photo of a crowd of people",
    "a photo of a man",
    "a photo of a woman",
    "a photo of a child",
    "a photo of a group of people",
];

const DISTRACTOR_PROMPTS: [&str; 17] = [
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

#[derive(Debug, Parser)]
#[command(name = "person-verify", about = "Score person vs distractor prompts")]
struct Arguments {
    /// File with one image path per line.
    #[arg(long, value_name = "FILE")]
    list: PathBuf,

    #[arg(long, value_name = "DIR")]
    model_dir: Option<PathBuf>,

    #[arg(long, value_name = "onnxruntime.dll")]
    runtime: Option<PathBuf>,
}

fn cosine(left: &[f32], right: &[f32]) -> f32 {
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

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("person-verify: {error}");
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

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let model_dir = arguments.model_dir.unwrap_or_else(|| {
        manifest_dir
            .join("resources")
            .join("models")
            .join("siglip2-so400m-patch14-384")
    });
    let runtime = arguments.runtime.unwrap_or_else(|| {
        manifest_dir
            .join("resources")
            .join("runtime")
            .join("onnxruntime.dll")
    });

    let classifier = OpenVocabularyClipClassifier::load_with_backend(
        TopicModelKind::Siglip2So400m14_384,
        &model_dir,
        &runtime,
        ExecutionBackend::DirectMl,
    )?;

    let person_queries: Vec<String> = PERSON_PROMPTS.iter().map(|p| (*p).to_string()).collect();
    let distractor_queries: Vec<String> = DISTRACTOR_PROMPTS
        .iter()
        .map(|p| (*p).to_string())
        .collect();
    let person_embeddings = classifier.encode_text(&person_queries)?;
    let distractor_embeddings = classifier.encode_text(&distractor_queries)?;

    println!("index,person,destractor,margin,path");
    for (index, chunk) in images.chunks(8).enumerate() {
        let outputs = classifier.classify_batch(chunk, ExecutionBackend::DirectMl)?;
        for (offset, output) in outputs.iter().enumerate() {
            let person = person_embeddings
                .iter()
                .map(|embedding| cosine(&output.embedding, embedding))
                .fold(f32::MIN, f32::max);
            let distractor = distractor_embeddings
                .iter()
                .map(|embedding| cosine(&output.embedding, embedding))
                .fold(f32::MIN, f32::max);
            println!(
                "{},{person:.4},{distractor:.4},{:.4},{}",
                index * 8 + offset,
                person - distractor,
                chunk[offset].display()
            );
        }
    }
    Ok(())
}

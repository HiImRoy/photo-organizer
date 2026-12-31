//! Re-run subject analysis (YOLO11l + YuNet) for every asset and rewrite the
//! stored subject labels, without touching semantic rows.
//!
//! The desktop pipeline runs four models per asset, and SigLIP2 SO400M
//! dominates the cost. This tool only needs YOLO11l and YuNet, so it restores
//! YOLO-only person labels in a fraction of a full re-analysis. It writes
//! through `Repository::save_subject_results`, so the stored rows are exactly
//! what the desktop pipeline would have written.
//!
//! Close the desktop app before running it: both processes write the same
//! SQLite file.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::Parser;
use photo_organizer_lib::db::{Repository, SemanticAssetCandidate};
use photo_organizer_lib::semantic::ExecutionBackend;
use photo_organizer_lib::subject::{SubjectClassifier, SubjectModel};
use rusqlite::Connection;

#[derive(Debug, Parser)]
#[command(name = "subject-refresh", about = "Re-run YOLO subject analysis only")]
struct Arguments {
    /// Path to photo-organizer.sqlite3.
    #[arg(long, value_name = "FILE")]
    db: PathBuf,

    /// Thumbnails directory that holds the `grid-640-v1` analysis images.
    #[arg(long, value_name = "DIR")]
    thumbnails: PathBuf,

    /// Only process the first N assets (for a throughput probe).
    #[arg(long, value_name = "N")]
    limit: Option<usize>,

    /// Images per inference batch.
    #[arg(long, value_name = "N", default_value_t = 16)]
    batch: usize,

    /// Write nothing; only report how many assets would be processed.
    #[arg(long)]
    dry_run: bool,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("subject-refresh: {error}");
            ExitCode::FAILURE
        }
    }
}

fn load_candidates(
    db: &Path,
    thumbnails: &Path,
    limit: Option<usize>,
) -> Result<Vec<SemanticAssetCandidate>, Box<dyn std::error::Error>> {
    let connection = Connection::open(db)?;
    let mut statement = connection.prepare(
        "SELECT a.id, a.absolute_path, a.fingerprint, t.cache_path
         FROM assets a
         JOIN thumbnails t
           ON t.asset_id=a.id AND t.spec=?1 AND t.status='ready'
          AND t.source_modified_at=a.modified_at AND t.source_size=a.file_size
         ORDER BY a.id ASC",
    )?;
    let rows = statement.query_map([photo_organizer_lib::imaging::THUMBNAIL_SPEC], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
        ))
    })?;

    let thumbnails = thumbnails.canonicalize()?;
    let mut candidates = Vec::new();
    let mut rejected = 0_usize;
    for row in rows {
        let (id, absolute_path, fingerprint, cache_path) = row?;
        let analysis_path = PathBuf::from(&cache_path);
        // Never analyse anything outside the thumbnail directory: the same
        // guard the desktop worker applies before it opens a cache entry.
        let inside = analysis_path
            .parent()
            .and_then(|parent| parent.canonicalize().ok())
            .is_some_and(|parent| parent == thumbnails);
        if !inside || !analysis_path.is_file() {
            rejected += 1;
            continue;
        }
        candidates.push(SemanticAssetCandidate {
            id,
            absolute_path: PathBuf::from(absolute_path),
            analysis_path,
            fingerprint,
            model_name: photo_organizer_lib::subject::MODEL_NAME.into(),
            model_version: photo_organizer_lib::subject::MODEL_VERSION.into(),
            analysis_version: photo_organizer_lib::subject::ANALYSIS_VERSION.into(),
            taxonomy_version: photo_organizer_lib::subject::TAXONOMY_VERSION.into(),
        });
        if limit.is_some_and(|limit| candidates.len() >= limit) {
            break;
        }
    }
    if rejected > 0 {
        eprintln!(
            "skipped {rejected} assets whose analysis thumbnail is missing or outside {thumbnails:?}"
        );
    }
    Ok(candidates)
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let arguments = Arguments::parse();
    if arguments.batch == 0 {
        return Err("--batch must be at least 1".into());
    }
    let candidates = load_candidates(&arguments.db, &arguments.thumbnails, arguments.limit)?;
    println!("assets to analyse: {}", candidates.len());
    if arguments.dry_run || candidates.is_empty() {
        return Ok(());
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let model_dir = manifest_dir
        .join("resources")
        .join("models")
        .join("subject-yolo11l");
    let face_model_dir = manifest_dir
        .join("resources")
        .join("models")
        .join("subject-yunet");
    let runtime = manifest_dir
        .join("resources")
        .join("runtime")
        .join("onnxruntime.dll");
    let classifier = SubjectModel::load_with_backend(
        &model_dir,
        &face_model_dir,
        &runtime,
        ExecutionBackend::DirectMl,
    )?;

    let repository = Repository::new(&arguments.db);
    let started = Instant::now();
    let mut processed = 0_usize;
    let mut person_labels = 0_usize;
    let mut skipped = 0_usize;

    for chunk in candidates.chunks(arguments.batch) {
        let paths: Vec<PathBuf> = chunk
            .iter()
            .map(|candidate| candidate.analysis_path.clone())
            .collect();
        let outputs = classifier.classify_batch(&paths, ExecutionBackend::DirectMl)?;
        if outputs.len() != chunk.len() {
            return Err(format!(
                "subject model returned {} results for {} images",
                outputs.len(),
                chunk.len()
            )
            .into());
        }
        let entries: Vec<(&SemanticAssetCandidate, _)> = chunk.iter().zip(outputs.iter()).collect();
        let (completed, chunk_skipped) = repository.save_subject_results(&entries)?;
        processed += completed;
        skipped += chunk_skipped;
        person_labels += outputs
            .iter()
            .filter(|output| {
                output.predictions.iter().any(|prediction| {
                    prediction.label_id == "single_person"
                        || prediction.label_id == "multiple_people"
                })
            })
            .count();

        if processed % (arguments.batch * 20) < arguments.batch {
            let elapsed = started.elapsed().as_secs_f64();
            println!(
                "processed {processed}/{} person={person_labels} skipped={skipped} {:.2} images/s",
                candidates.len(),
                processed as f64 / elapsed.max(f64::EPSILON)
            );
        }
    }

    let elapsed = started.elapsed().as_secs_f64();
    println!(
        "done: processed={processed} person_labels={person_labels} skipped={skipped} elapsed={elapsed:.1}s ({:.2} images/s)",
        processed as f64 / elapsed.max(f32::EPSILON as f64)
    );
    Ok(())
}

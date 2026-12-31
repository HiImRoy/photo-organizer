# 0115 — GPU analysis batch capacity adjustment

**Status: implemented; high-capacity 128-image hardware smoke not performed.**

## Goal

Raise the optional DirectML analysis batch ceiling for dedicated GPUs while
keeping the saved default at 4, preserving CPU limits, and backing off safely
when the model reports an image-batch memory/capacity failure.

## Assumptions and scope

- The DirectML adapter tier is an initial ceiling based on DXGI dedicated
  memory; it is not a live VRAM budget and cannot account for display use or
  other applications.
- A batch-size preference is a target maximum. DirectML can split a failed
  batch, lower the remaining task's size, and continue on the same GPU. If a
  single-thumbnail capacity failure remains, use the existing CPU fallback.
- Only explicit ONNX Runtime/DirectML memory-capacity signals from the batched
  SigLIP image inference path qualify for this special GPU backoff. Other
  inference errors keep the existing CPU fallback behavior.
- Inputs remain canonical application-owned `grid-640-v1` thumbnails; no source
  image decoding or full-resolution pixel buffers are introduced.

## Changes made

1. Keep the normal DirectML tiers at 2/4/8/16/24/32 and CPU max 8. Preserve the
   default 4. Add explicit 48/64/96/128 high-capacity targets, available only
   when DirectML is ready and the adapter tier is at least 24 (7.5 GiB).
   Selecting one opts into a target above the ordinary tier; it does not claim
   that the adapter has that much free memory.
2. Mark recognized ORT/DirectML allocation-capacity errors on batched topic
   image inference so a multi-image DirectML failure reaches worker-level
   splitting before permanent CPU fallback.
3. Persist a reduced batch ceiling for the rest of that task after a typed
   capacity failure. Clamp to CPU's existing limit if the classifier has to
   fall back to CPU. Keep subject detection's current per-image behavior.
4. Settings preserves a saved high target when GPU is disabled, while showing
   the effective CPU/adapter limit for a new task. Explain automatic downshift
   and that pause/cancel waits for the current model batch to return.
5. Apply the same native cap to library analysis and single-photo reanalysis;
   update current-functionality and architecture guidance.

## Verification record

- Earlier bounded DirectML smoke on the RTX 3060 Ti used 24 synthetic
  `grid-640-v1` inputs, 24 warm-up samples, and 24 measured samples. It reported
  0 failed batches or samples, 27.24 ms per image, and 36.71 images per second;
  this validates the ordinary 24 target only, not the new high-capacity path.
  The temporary synthetic copies were removed after that smoke.
- This change: `cargo test --offline --lib gpu::tests` passed 7/7, including the
  8 GiB 128-target gate, lower-tier gate, and CPU cap. The targeted Settings and
  settings suites passed 12/12; TypeScript typecheck passed. Rust formatting,
  Prettier checks for changed files, and `git diff --check` passed.
- No 128-image hardware smoke was run, so this change makes no 128-target
  throughput claim. Full Rust, full frontend suites, lint, and package/build
  checks were not rerun for this focused change.
- The full library test run passed 248 of 255 tests (4 ignored). It also
  reported two Windows junction/symlink privilege failures and a catalog
  fixture mismatch (expected 13 entries, found 17). The junction test passed
  when isolated with escalation; the symlink test still requires an OS
  privilege unavailable to the normal run. The catalog mismatch is unrelated
  to this batch change and comes from another shared-worktree taxonomy update.
- All-target Clippy reports the existing `clippy::type_complexity` warning in
  `src-tauri/src/db.rs:11094`; library-only Clippy passed.

## Risks and limits

- DXGI reports dedicated-memory capacity, not free memory. High-capacity targets
  may downshift immediately on a busy or smaller-memory workload, and the
  current 128-image hardware path remains unmeasured. Pause/cancel waits until
  an in-flight batch returns.
- Generic non-capacity DirectML inference errors continue to use CPU fallback.
- Real application-sized libraries and long-run memory behavior remain a
  separate hardware acceptance item.

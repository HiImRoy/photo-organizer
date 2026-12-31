# Project Instructions

## Project goal

Build a local-first desktop photo management application.

The application scans a user-selected directory recursively, analyzes images,
stores virtual classifications in a local database, previews and sorts images,
and generates safe file organization plans.

The application must not modify the original directory during normal browsing
or analysis.

## Product principles

1. Classification results and physical directory structure must remain separate.
2. A single image may have multiple labels and continuous feature values.
3. All destructive or filesystem-changing actions require a preview.
4. Copy is the default organization operation.
5. Moving, renaming, overwriting, and rollback require explicit safety checks.
6. The application should work locally without requiring a cloud service.
7. Do not add accounts, cloud synchronization, or a remote backend unless requested.
8. Do not silently change architecture or add production dependencies.
9. Import, thumbnail generation, image decoding for analysis, feature extraction,
   and model inference must use application-owned thumbnails or bounded thumbnail
   derivatives. The original file may only be touched for filesystem metadata,
   fingerprinting, EXIF/embedded-preview metadata, and a controlled decoder path
   that emits the requested thumbnail size; a full-resolution source pixel buffer
   must never enter the import, analysis, or model pipeline.
10. Adjacent controls in the same action group must use one shared control
    specification. They must have the same height, baseline, padding rhythm,
    border thickness, corner radius, and spacing; primary/secondary variants
    may differ in color or emphasis only. A square button next to a rounded
    button, or buttons with visibly different heights or vertical alignment,
    is a UI defect and must not be introduced.

### UI control-group consistency invariant

This is a project-wide visual contract, not a preference for a single button
style. Every adjacent button group (dialog footers, toolbar actions, filter
controls, pagination and card actions) must use a shared component class or
shared tokenized variant for geometry. Before adding a new action, check the
computed height, border radius, border, line-height, and flex alignment against
its neighboring actions in both dark and light themes. When changing shared
control geometry, check mixed primary/secondary actions in dark and light themes
at a narrow desktop width; unrelated visual changes do not require the full
viewport matrix.
The left navigation rail is a structural layout boundary, not a third card:
its outer shell must remain transparent and borderless when the direct
“图库” and “筛选” modules already provide their own single silhouettes.

Visible buttons must use the shared rounded control geometry (`--control-radius`)
and must not use square corners (`border-radius: 0`). This includes icon-only
buttons, close buttons, toolbar actions, filter controls, pagination, card
actions, workflow actions, and dialog footers. Circular selection/color
indicators are the only intentional exception and must be explicitly styled as
circular states rather than square buttons.

### Gallery density, keyboard selection, and panel resizing

- Keep photo cards focused on the image, filename, and a small number of useful
  labels. Detailed continuous analysis values belong in the inspector unless a
  task explicitly needs them on the card. Keep file metadata readable and
  compact; allow related fields to wrap instead of forcing a crowded row.
- Keep current-image focus separate from batch selection. Space toggles an
  explicitly focused grid card or filmstrip photo; when focus is on the
  non-interactive gallery surface or document body and a photo is active, it
  falls back to that photo in grid or single-preview mode. Switching view
  modes returns focus to the gallery. Preserve the active preview and other
  selected IDs.
  Ignore key repeats, Shift/Ctrl/Meta/Alt, IME composition, text editing,
  native non-gallery controls, dialogs/workflows, and organization mode.
- Use soft neutral grays for light-theme workspace surfaces with readable text
  and a neutral backdrop around photos. UI surface colors must not tint or
  otherwise distort the apparent image color.
- Major workspace panels share one `--workspace-panel-gap` token. Keep
  panel-resize hit targets inside that gap and separate from scroll tracks and
  thumbs so resizing and vertical scrolling remain independently usable.

### Thumbnail-only processing invariant

This is a cross-checkpoint project rule, not an optimization that may be
relaxed for convenience. Every import, analysis, and decode path must consume
an application-owned thumbnail or a bounded thumbnail derivative. A source
image may be opened only to read metadata/fingerprint data or to ask a bounded
decoder for the target thumbnail; it must not be fully decoded, resized from a
full-resolution pixel buffer, or passed to a feature extractor or model. The
only explicit exception is a user-initiated `original` preview in the current
viewer, which is never reused by import, analysis, or model inference.

Implementation review must be able to identify the thumbnail input at every
import/analysis/decode boundary. Passing an original-image path to a feature
extractor, preprocessor, model, batch retry, or recovery task is a violation;
tests must cover the boundary with a high-resolution fixture and verify that no
full-resolution source pixel buffer is created.

## Tentative architecture

- Desktop shell: Tauri
- Frontend: React and TypeScript
- Image analysis: Python
- Image processing: OpenCV, Pillow, NumPy
- Metadata: ExifTool
- AI inference: ONNX Runtime
- Local database: SQLite
- Communication: typed IPC or a packaged local sidecar

This architecture is tentative. Significant changes require an ADR in
`docs/decisions/` explaining alternatives, costs, and migration impact.

## Engineering workflow

For complex features, create or update an execution plan under `docs/plans/`
before implementation.

Each implementation task must:

1. Inspect existing code and documentation.
2. State assumptions.
3. Keep the change limited to the current milestone.
4. Add or update tests for behavior changes. Documentation- or comment-only
   changes do not require new tests or code-test runs.
5. Select verification from the risk-based matrix below; do not treat every
   check as mandatory for every change.
6. Review the final diff.
7. Update relevant documentation.
8. Report relevant skipped checks and unresolved blockers honestly.

### Risk-based verification

Use one verification owner for each change. The main agent reviews and accepts
the result but reuses the owner's passing evidence instead of rerunning the
same suite. Run one focused pass based on scope:

- Documentation or comment only: check formatting on changed documents and run
  `git diff --check`; no code tests, lint, type checks, or builds.
- Small UI or CSS change: run one focused regression check when behavior or DOM
  contracts change. For a visual change, inspect one representative scenario in
  the affected theme and viewport. Shared control-geometry changes also cover
  mixed primary/secondary actions in dark and light themes at a narrow desktop
  width.
- Shared TypeScript change: run the typecheck and affected tests once; include
  known consumers only when the shared behavior affects them.
- Native, IPC, database, import, or analysis change: run the directly affected
  suite or check once, plus a frontend check only when the changed contract
  reaches the frontend. Keep filesystem tests within `test-data/` or test-owned
  temporary directories.
- Expand to full suites or broader static/build checks only when shared
  contracts, migrations, safety boundaries, cross-module behavior, or required
  CI/release gates make focused coverage insufficient.
- Startup or packaging code/configuration changes must preserve the manual
  launch contract below and pass `scripts/manual-build-start.ps1 -CheckOnly`
  and a frontend build. A production build that already builds the frontend
  counts for that check; do not run a duplicate standalone frontend build.
  Packaging-only acceptance follows the existing release gates. Installer
  generation remains separately authorized below.

If a relevant check fails, isolate it once to determine whether the failure is
reproducible. Fix failures caused by the change; report reproducible blockers
with evidence and identify unrelated baseline or environment failures without
repeated remediation or rerunning the same suite. Never weaken tests or hide
output. Report material skipped checks and unresolved blockers.

### Manual launch contract

`启动 PhotoOrganizer.cmd` is the canonical manual build-and-launch entry for
desktop acceptance testing. It must remain usable from a fresh Windows terminal.
Any change to Node/Rust prerequisites, package scripts, Tauri configuration,
startup environment variables, WebView2 workarounds, data paths, bundled model
resources, or build/start commands must update this entry, its implementation in
`scripts/manual-build-start.ps1`, and the README instructions in the same task.

Changes that affect startup or packaging are not complete until
`scripts/manual-build-start.ps1 -CheckOnly` and a frontend build have been
verified. A production build that already builds the frontend satisfies the
frontend check. Do not replace this entry with a browser-only development
command.

### Installer generation authorization

Generate or copy installer artifacts only when the user explicitly asks for
installer generation. Code changes, bug fixes, verification, acceptance, and
preparation requests do not by themselves authorize building or copying an
installer. These tasks may still run the development checks required by the
risk-based verification matrix, including frontend-only checks when appropriate.

### Local Windows packaging tool cache policy

- Before local Windows packaging, check for working installed tools and complete
  Tauri caches, then reuse them. Reuse NSIS where applicable; use WiX only when
  MSI output is requested, and reuse a cached offline WebView2 installer when
  needed. Preserve working caches.
- Avoid commands that automatically download or refresh tools that are already
  available and working.
- If a required component is missing or unusable and a download is necessary,
  ask before downloading and identify the exact component.
- If Tauri attempts a download despite a suitable cache, prefer the verified
  cached tool with the freshly built executable and the same Tauri
  bundle settings.
  Do not change product or installation behavior to bypass the download.

## Safety constraints

- Never operate on personal photo directories during development.
- Use only fixtures under `test-data/` for filesystem tests.
- Never overwrite an existing target file.
- Never delete original files.
- Do not implement permanent deletion in the MVP.
- File operations must support dry-run mode.
- File operations must be logged before execution.
- Paths containing Chinese, Cyrillic, spaces, and Unicode must be tested.
- Metadata must not be written back to original images in the MVP.

## MVP scope

The MVP includes:

- Select a root directory.
- Recursively scan JPEG, PNG, and WebP files.
- Read basic metadata.
- Generate and cache thumbnails.
- Store assets in SQLite.
- Extract brightness, contrast, saturation, and dominant-color features.
- Classify broad semantic categories such as portrait, landscape, product,
  architecture, animal, food, screenshot, document, and unknown.
- Filter, group, and sort by metadata and extracted features.
- Preview target folder structures and generated filenames.
- Copy selected files into a new directory.
- Detect naming conflicts.
- Record operations and support rollback of generated copies.

The MVP excludes:

- Face identity recognition.
- Cloud synchronization.
- Video.
- Permanent deletion.
- Automatic modification of originals.
- Full professional RAW development.
- Model training.
- Subscription or account systems.

## Definition of done

A task is complete only when:

- Required behavior is implemented.
- Verification appropriate to the change has passed: behavior changes include
  relevant tests; documentation/comment-only changes need no code tests; lint,
  type checks, visual checks, and builds are required when the matrix says they
  cover the changed area.
- No original test fixture is unexpectedly modified.
- User-visible behavior is documented.
- The final diff has been reviewed.
- Material skipped checks and unresolved blockers are reported honestly.

## Agent delegation and ownership

- For all subsequent code-development work and trivial execution tasks, the
  main agent must delegate the actual implementation or execution to a
  subagent configured with model `gpt-6-luna` and `reasoning_effort=max`.
- The main agent remains responsible for planning, scope and boundary
  definition, review, integration, and final acceptance/verification.
  Delegation does not transfer accountability.
- Before parallel work starts, explicitly assign file ownership and
  non-overlapping responsibilities to each subagent. A subagent may edit only
  its assigned files; coordinate shared files sequentially to prevent
  concurrent overwrites.
- If a subagent with the required model and reasoning setting is unavailable,
  report that limitation truthfully and stop or request direction as
  appropriate. Never claim that delegation occurred, and never silently
  substitute another model or reasoning setting.

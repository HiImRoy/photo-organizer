# 0114 — Remove decorative pointer motion

## Goal

Remove pointer-triggered lift, sink, scale, photo enlargement, and floating-shadow changes across the desktop UI while retaining clear hover, pressed, selected, and keyboard-focus feedback.

## Scope and assumptions

- Audit the shared stylesheet and component styles for hover/active transforms and state-dependent shadow depth.
- Prefer deleting or flattening the defining declarations; do not reset transforms globally because several transforms center controls or implement user-driven preview zoom.
- Keep purposeful overlay visibility, focus, selection, validation, drawer entry, progress, drag, and zoom behavior. Hover reveals may change opacity without moving their anchored geometry.
- Use color, border, background, and opacity feedback for ordinary pointer states. Keep selected/pressed states distinguishable and honor reduced-motion settings.

## Implementation

1. Review existing CSS cascade and current UI guidance, including shared controls, gallery cards, photo overlays, workflow result cards, and organization actions.
2. Remove decorative state-dependent transforms and shadow changes at the responsible definitions, keeping fixed-position and user-controlled transforms intact.
3. Update the UI guidelines with a short source-linked rule, then review the changed-file diff and run scoped formatting/build checks.

## Acceptance and verification

- Hovering or pressing ordinary controls, cards, and result photos does not translate, scale, enlarge, or change their floating shadow depth.
- Main gallery and workflow mark controls keep the same anchor position while opacity reveals them; keyboard focus and active selection remain visible.
- Centering, resize/drag, icon orientation, and explicit preview zoom still work; reduced-motion mode does not break fixed overlay positioning.
- Format changed files, run `git diff --check`, and run the frontend build. Report visual checks not performed and any remaining motion outside this scope.

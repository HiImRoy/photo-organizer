# 0116 — Thumbnail context actions

## Goal

Expose the existing selection actions from right-clicked thumbnails in the
grouped and virtual grids and the single-preview filmstrip.

## Assumptions and scope

- Opening a menu never changes the current preview or batch selection.
- A clicked selected asset scopes actions to the captured selection; an
  unselected asset scopes them to itself.
- Existing collection eligibility and workflow behavior remain authoritative.
- The menu is local UI only and adds no filesystem operations.

## Implementation and verification

- Route the clicked asset and pointer through the existing gallery components
  into an App-owned menu; clamp its fixed position and support Escape/outside
  dismissal.
- Reuse existing dialogs, batch classification, collection actions, and
  workflow tools with explicit scoped IDs. Context duplicate review filters to
  groups containing a scoped asset and retains all members of those groups.
- Add focused scope/position tests and document the interaction.

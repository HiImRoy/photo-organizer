export interface ContextMenuPoint {
  x: number;
  y: number;
}

export interface ContextMenuSize {
  width: number;
  height: number;
}

export function assetContextActionIds(clickedAssetId: number, selectedAssetIds: number[]) {
  return selectedAssetIds.includes(clickedAssetId)
    ? Array.from(new Set(selectedAssetIds))
    : [clickedAssetId];
}

export function filterContextDuplicateGroups<TGroup extends { assets: Array<{ id: number }> }>(
  groups: TGroup[],
  scopedAssetIds: number[],
) {
  const scope = new Set(scopedAssetIds);
  return groups.filter((group) => group.assets.some((asset) => scope.has(asset.id)));
}

export function clampContextMenuPoint(
  point: ContextMenuPoint,
  menu: ContextMenuSize,
  viewport: ContextMenuSize,
  margin = 8,
): ContextMenuPoint {
  const maxX = Math.max(margin, viewport.width - menu.width - margin);
  const maxY = Math.max(margin, viewport.height - menu.height - margin);
  return {
    x: Math.max(margin, Math.min(point.x, maxX)),
    y: Math.max(margin, Math.min(point.y, maxY)),
  };
}

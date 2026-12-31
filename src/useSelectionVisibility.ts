import { useEffect, useMemo, useRef, useState } from "react";
import { fetchMatchingAssetIds } from "./api";
import type { AssetQueryV1 } from "./types";

export function useSelectionVisibility(
  query: AssetQueryV1,
  scopeKey: string,
  selectedIds: number[],
) {
  const queryRef = useRef(query);
  queryRef.current = query;
  const [result, setResult] = useState<{
    key: string;
    ids?: Set<number>;
    error?: string;
  } | null>(null);
  const [includeKey, setIncludeKey] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const enabled = selectedIds.length > 0;
  useEffect(() => {
    setIncludeKey(null);
  }, [scopeKey, enabled]);
  useEffect(() => {
    if (!enabled) return;
    let current = true;
    void fetchMatchingAssetIds(queryRef.current).then(
      (ids) => {
        if (current) setResult({ key: scopeKey, ids: new Set(ids) });
      },
      (error: unknown) => {
        if (current)
          setResult({
            key: scopeKey,
            error: error instanceof Error ? error.message : String(error),
          });
      },
    );
    return () => {
      current = false;
    };
  }, [enabled, scopeKey, attempt]);
  const current = result?.key === scopeKey ? result : null;
  const ready = !enabled || !!current?.ids;
  const visibleIds = useMemo(
    () => (ready ? selectedIds.filter((id) => current?.ids?.has(id)) : []),
    [ready, selectedIds, current],
  );
  const hiddenCount = ready ? selectedIds.length - visibleIds.length : 0;
  const includeHidden = includeKey === scopeKey;
  const targetIds = useMemo(
    () => (ready ? (includeHidden ? selectedIds : visibleIds) : []),
    [ready, includeHidden, selectedIds, visibleIds],
  );
  return {
    ready,
    error: current?.error,
    visibleIds,
    hiddenCount,
    includeHidden,
    targetIds,
    setIncludeHidden: (value: boolean) => setIncludeKey(value ? scopeKey : null),
    retry: () => {
      setResult(null);
      setAttempt((value) => value + 1);
    },
  };
}

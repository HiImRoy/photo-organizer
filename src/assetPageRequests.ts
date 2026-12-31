import { fetchAssets } from "./api";
import type { AssetPage, AssetQueryV1 } from "./types";

const MAX_CONCURRENT_ASSET_PAGE_REQUESTS = 4;

type QueuedRequest = {
  key: string;
  query: AssetQueryV1;
  priority: number;
  order: number;
  shouldRun: Array<() => boolean>;
  hasUnconditionalSubscriber: boolean;
  resolve: (page: AssetPage) => void;
  reject: (reason: unknown) => void;
};

const queuedRequests: QueuedRequest[] = [];
const queuedByKey = new Map<string, QueuedRequest>();
const pendingByKey = new Map<string, Promise<AssetPage>>();
let runningRequests = 0;
let requestOrder = 0;

/** Share a small, priority-aware IPC budget across grid and bulk page reads. */
export function requestAssetPage(
  query: AssetQueryV1,
  priority = 1,
  refreshKey = 0,
  shouldRun?: () => boolean,
): Promise<AssetPage> {
  const key = JSON.stringify([refreshKey, query]);
  const existing = pendingByKey.get(key);
  if (existing) {
    const queued = queuedByKey.get(key);
    if (queued) {
      queued.priority = Math.min(queued.priority, priority);
      if (shouldRun) queued.shouldRun.push(shouldRun);
      else queued.hasUnconditionalSubscriber = true;
    }
    return existing;
  }

  const request = new Promise<AssetPage>((resolve, reject) => {
    const queued: QueuedRequest = {
      key,
      query,
      priority,
      order: requestOrder++,
      shouldRun: shouldRun ? [shouldRun] : [],
      hasUnconditionalSubscriber: shouldRun === undefined,
      resolve,
      reject,
    };
    queuedRequests.push(queued);
    queuedByKey.set(key, queued);
  });
  pendingByKey.set(key, request);
  pumpRequests();
  return request;
}

function pumpRequests() {
  while (runningRequests < MAX_CONCURRENT_ASSET_PAGE_REQUESTS && queuedRequests.length > 0) {
    queuedRequests.sort(
      (left, right) => left.priority - right.priority || left.order - right.order,
    );
    const request = queuedRequests.shift();
    if (!request) return;
    queuedByKey.delete(request.key);
    if (
      !request.hasUnconditionalSubscriber &&
      !request.shouldRun.some((subscriberShouldRun) => subscriberShouldRun())
    ) {
      pendingByKey.delete(request.key);
      request.reject(new Error("stale asset page request"));
      continue;
    }
    runningRequests += 1;

    void fetchAssets(request.query)
      .then(request.resolve, request.reject)
      .finally(() => {
        runningRequests -= 1;
        pendingByKey.delete(request.key);
        pumpRequests();
      });
  }
}

import { afterEach, describe, expect, it, vi } from "vitest";

import { fetchAssets } from "./api";
import { createAssetQueryV1 } from "./query";
import type { AssetPage, AssetQueryV1 } from "./types";
import { requestAssetPage } from "./assetPageRequests";

vi.mock("./api", () => ({ fetchAssets: vi.fn() }));

const fetchAssetsMock = vi.mocked(fetchAssets);

function queryForPage(page: number): AssetQueryV1 {
  return { ...createAssetQueryV1(1), page, pageSize: 20 };
}

function pageForQuery(query: AssetQueryV1): AssetPage {
  return { items: [], total: 100, page: query.page, pageSize: query.pageSize };
}

describe("requestAssetPage", () => {
  afterEach(() => {
    vi.resetAllMocks();
  });

  it("keeps a queued explicit consumer when stale grid prefetch dedupes onto its page", async () => {
    const resolvers = new Map<number, (page: AssetPage) => void>();
    fetchAssetsMock.mockImplementation(
      (query) =>
        new Promise((resolve) => {
          resolvers.set(query.page, resolve);
        }),
    );

    const occupyingRequests = Array.from({ length: 4 }, (_, index) =>
      requestAssetPage(queryForPage(index + 1)),
    );
    expect(fetchAssetsMock).toHaveBeenCalledTimes(4);

    const pageSix = queryForPage(6);
    const staleGridRequest = requestAssetPage(pageSix, 2, 0, () => false);
    const explicitRangeRequest = requestAssetPage(pageSix, 0);
    const bothConsumers = Promise.allSettled([staleGridRequest, explicitRangeRequest]);

    expect(staleGridRequest).toBe(explicitRangeRequest);
    resolvers.get(1)?.(pageForQuery(queryForPage(1)));

    await vi.waitFor(() => {
      expect(fetchAssetsMock).toHaveBeenCalledWith(expect.objectContaining({ page: 6 }));
    });

    for (let page = 2; page <= 4; page += 1) {
      resolvers.get(page)?.(pageForQuery(queryForPage(page)));
    }
    resolvers.get(6)?.(pageForQuery(pageSix));

    const [occupyingResults, consumerResults] = await Promise.all([
      Promise.allSettled(occupyingRequests),
      bothConsumers,
    ]);
    expect(occupyingResults.every((result) => result.status === "fulfilled")).toBe(true);
    expect(consumerResults.every((result) => result.status === "fulfilled")).toBe(true);
  });
});

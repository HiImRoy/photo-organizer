import { beforeEach, describe, expect, it, vi } from "vitest";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: invokeMock,
  isTauri: () => true,
}));

import {
  cancelCopyExport,
  createOrganizationPlanV2,
  fetchAssets,
  fetchCaptureMetadataOptions,
  confirmCopyExportRollback,
  getCopyExportJob,
  getCopyExportRuntimeStatus,
  grantOrganizationTargetParent,
  listRecentOrganizationPlansV2,
  listRecentCopyExportJobs,
  preflightCopyExport,
  previewCopyExportResume,
  previewCopyExportRollback,
  reconcileCopyExportItem,
  readOrganizationPlanV2,
  resumeCopyExport,
  startCopyExport,
} from "./api";
import { assetQueryFromV1, createAssetQueryV1 } from "./query";
import {
  emptyAssetFilter,
  type CopyExportRules,
  type CreateOrganizationPlanV2Request,
} from "./types";

const rules: CopyExportRules = {
  version: "copy-export-rules-v2",
  layout: "preserve_original",
  conflictPolicy: "block",
  missingCaptureTimePolicy: "filename_then_unknown_folder",
  markUnknownTimeInFlat: true,
  fileName: {
    enabled: false,
    segments: ["capture_date", "capture_time", "original_stem"],
    dateFormat: "yyyy-MM-dd",
    timeFormat: "HH-mm-ss",
    separator: "_",
    prefix: "",
    suffix: "",
    invalidCharPolicy: "block",
  },
};

beforeEach(() => invokeMock.mockReset());

describe("safe copy organization IPC clients", () => {
  it("converts the V1 capture filter query before requesting a field facet", async () => {
    const query = {
      ...createAssetQueryV1(7),
      sort: "file_name" as const,
      direction: "asc" as const,
      page: 4,
      filter: {
        ...emptyAssetFilter,
        search: "coast",
        captureMetadata: {
          ...emptyAssetFilter.captureMetadata!,
          camera: ["FUJIFILM X-T5"],
          lens: ["XF16-55mmF2.8"],
        },
      },
    };
    invokeMock.mockResolvedValue([]);

    await fetchCaptureMetadataOptions(query, "shutter");

    expect(invokeMock).toHaveBeenCalledWith("query_capture_metadata_options", {
      query: assetQueryFromV1({ ...query, page: 1, pageSize: 120 }),
      field: "shutter",
    });
  });

  it("preserves color sorting in the full asset query sent to the backend", async () => {
    const query = {
      ...createAssetQueryV1(7),
      sort: "color_saturation" as const,
      sortColor: "cyan" as const,
      direction: "asc" as const,
      page: 2,
    };
    invokeMock.mockResolvedValue({ items: [], total: 0, page: 2, pageSize: 120 });

    await fetchAssets(query);

    expect(invokeMock).toHaveBeenCalledWith("query_assets", {
      query: assetQueryFromV1({ ...query, pageSize: 120 }),
    });
  });

  it("grants the user-selected existing parent directory", async () => {
    invokeMock.mockResolvedValue({ grantId: "grant-1", displayPath: "D:/Exports" });

    await expect(grantOrganizationTargetParent("D:/Exports")).resolves.toEqual({
      grantId: "grant-1",
      displayPath: "D:/Exports",
    });
    expect(invokeMock).toHaveBeenCalledWith("grant_organization_target_parent", {
      path: "D:/Exports",
    });
  });

  it("sends a full query scope and explicit child directory to plan creation", async () => {
    const request: CreateOrganizationPlanV2Request = {
      scope: {
        kind: "query",
        query: assetQueryFromV1({ ...createAssetQueryV1(null), page: 1, pageSize: 120 }),
      },
      target: { parentGrantId: "grant-1", childName: "整理结果" },
      rules,
    };
    invokeMock.mockResolvedValue({ planId: "plan-1", status: "ready" });

    await createOrganizationPlanV2(request);

    expect(invokeMock).toHaveBeenCalledWith("create_organization_plan_v2", request);
  });

  it("reads plan pages and recent plan summaries from the durable store", async () => {
    invokeMock.mockResolvedValue({
      summary: {},
      items: [],
      itemTotal: 0,
      itemPage: 2,
      itemPageSize: 50,
    });
    await readOrganizationPlanV2("plan-1", 2, 50);
    expect(invokeMock).toHaveBeenNthCalledWith(1, "read_organization_plan_v2", {
      planId: "plan-1",
      itemPage: 2,
      itemPageSize: 50,
    });

    invokeMock.mockResolvedValue([]);
    await listRecentOrganizationPlansV2(12);
    expect(invokeMock).toHaveBeenNthCalledWith(2, "list_recent_organization_plans", { limit: 12 });
  });

  it("uses the confirmed preflight and copy job IPC contracts", async () => {
    invokeMock.mockResolvedValue({ authorizationToken: "token-1" });
    await preflightCopyExport("plan-1", "copy");
    expect(invokeMock).toHaveBeenLastCalledWith("copy_export_preflight", {
      resourceId: "plan-1",
      operation: "copy",
    });

    invokeMock.mockResolvedValue({ jobId: "job-1", accepted: true });
    await startCopyExport("plan-1", "token-1");
    expect(invokeMock).toHaveBeenLastCalledWith("copy_export_start", {
      planId: "plan-1",
      authorizationToken: "token-1",
    });

    invokeMock.mockResolvedValue(null);
    await getCopyExportJob("job-1", 2, 100);
    expect(invokeMock).toHaveBeenLastCalledWith("copy_export_get_job", {
      jobId: "job-1",
      itemPage: 2,
      itemPageSize: 100,
    });
    await getCopyExportRuntimeStatus("job-1");
    expect(invokeMock).toHaveBeenLastCalledWith("copy_export_runtime_status", { jobId: "job-1" });
    await listRecentCopyExportJobs(10);
    expect(invokeMock).toHaveBeenLastCalledWith("copy_export_list_recent_jobs", { limit: 10 });
    await cancelCopyExport("job-1");
    expect(invokeMock).toHaveBeenLastCalledWith("copy_export_cancel", { jobId: "job-1" });
  });

  it("keeps resume, item reconciliation, and rollback behind their preview contracts", async () => {
    invokeMock.mockResolvedValue({ authorizationToken: "resume-token" });
    await previewCopyExportResume("job-1");
    expect(invokeMock).toHaveBeenLastCalledWith("copy_export_resume_preview", { jobId: "job-1" });
    await resumeCopyExport("job-1", "resume-token");
    expect(invokeMock).toHaveBeenLastCalledWith("copy_export_resume", {
      jobId: "job-1",
      authorizationToken: "resume-token",
    });

    await reconcileCopyExportItem("job-1", 4, "keep_quarantined");
    expect(invokeMock).toHaveBeenLastCalledWith("copy_export_reconcile_item", {
      jobId: "job-1",
      ordinal: 4,
      decision: "keep_quarantined",
    });
    await previewCopyExportRollback("job-1");
    expect(invokeMock).toHaveBeenLastCalledWith("copy_export_rollback_preview", { jobId: "job-1" });
    await confirmCopyExportRollback("job-1", "rollback-token");
    expect(invokeMock).toHaveBeenLastCalledWith("copy_export_confirm_rollback", {
      jobId: "job-1",
      authorizationToken: "rollback-token",
    });
  });
});

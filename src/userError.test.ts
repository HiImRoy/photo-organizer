import { describe, expect, it } from "vitest";

import { displayPath, parseUserFacingError, userErrorText } from "./userError";

describe("parseUserFacingError", () => {
  it("reads the structured payload sent by the copy-export commands", () => {
    const payload = JSON.stringify({
      kind: "user_facing",
      code: "target_overlaps_protected_root",
      title: "目标位置在受保护的目录里",
      reason: "目标位置 S:\\照片筛选\\结果 位于 S:\\照片筛选 之内。",
      suggestion: "请选择该目录之外的位置。",
      detail: "target_overlaps_protected_root: ...",
    });
    const error = parseUserFacingError(payload);
    expect(error.code).toBe("target_overlaps_protected_root");
    expect(error.title).toBe("目标位置在受保护的目录里");
    expect(error.suggestion).toBe("请选择该目录之外的位置。");
    expect(error.detail).toContain("target_overlaps_protected_root");
  });

  it("wraps plain strings and thrown errors", () => {
    expect(parseUserFacingError("copy plan is not ready for execution").title).toBe("操作失败");
    expect(parseUserFacingError(new Error("boom")).reason).toBe("boom");
    expect(parseUserFacingError("{}").reason).toBe("{}");
  });

  it("keeps a readable single-line rendering", () => {
    const text = userErrorText(
      JSON.stringify({
        kind: "user_facing",
        title: "标题",
        reason: "原因",
        suggestion: "建议",
      }),
    );
    expect(text).toBe("标题 原因 建议");
  });
});

describe("displayPath", () => {
  it("strips extended-length prefixes", () => {
    expect(displayPath("\\\\?\\S:\\照片筛选\\结果")).toBe("S:\\照片筛选\\结果");
    expect(displayPath("\\\\?\\UNC\\nas\\share")).toBe("\\\\nas\\share");
    expect(displayPath("D:\\plain")).toBe("D:\\plain");
  });
});

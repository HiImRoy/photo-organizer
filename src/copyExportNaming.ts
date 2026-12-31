import type { CopyExportFileNameRules } from "./types";

/** Default renaming rules; renaming stays off until the user turns it on. */
export const DEFAULT_FILE_NAME_RULES: CopyExportFileNameRules = {
  enabled: false,
  segments: ["capture_date", "capture_time", "original_stem"],
  dateFormat: "yyyy-MM-dd",
  timeFormat: "HH-mm-ss",
  separator: "_",
  prefix: "",
  suffix: "",
  invalidCharPolicy: "block",
};

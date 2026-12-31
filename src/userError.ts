/**
 * Structured, user-facing failures.
 *
 * The copy-export backend answers with a JSON payload that carries a Chinese
 * title, reason and suggestion plus the original English text in `detail`.
 * Anything else (plain strings, thrown errors) is normalized into the same
 * shape so the UI never has to show a raw internal message.
 */

export interface UserFacingError {
  code: string;
  title: string;
  reason: string;
  suggestion: string;
  detail: string;
}

const FALLBACK_TITLE = "操作失败";

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function text(value: unknown): string {
  return typeof value === "string" ? value.trim() : "";
}

function plainMessage(reason: unknown): string {
  if (reason instanceof Error) return reason.message;
  if (typeof reason === "string") return reason;
  if (isRecord(reason) && typeof reason.message === "string") return reason.message;
  return String(reason);
}

export function parseUserFacingError(reason: unknown): UserFacingError {
  const raw = plainMessage(reason).trim();
  if (raw.startsWith("{")) {
    try {
      const parsed: unknown = JSON.parse(raw);
      if (isRecord(parsed) && parsed.kind === "user_facing") {
        const title = text(parsed.title) || FALLBACK_TITLE;
        const reasonText = text(parsed.reason) || raw;
        return {
          code: text(parsed.code) || "unknown",
          title,
          reason: reasonText,
          suggestion: text(parsed.suggestion),
          detail: text(parsed.detail) || raw,
        };
      }
    } catch {
      // Not JSON after all; fall through to the plain-text shape.
    }
  }
  return {
    code: "unknown",
    title: FALLBACK_TITLE,
    reason: raw || "未知错误。",
    suggestion: "",
    detail: raw,
  };
}

/** Flat single-line rendering for places that only accept a string. */
export function userErrorText(reason: unknown): string {
  const error = parseUserFacingError(reason);
  const parts = [error.title, error.reason, error.suggestion].filter((part) => part.length > 0);
  return parts.join(" ");
}

/** Drop the Windows extended-length prefix from a path for display. */
export function displayPath(path: string): string {
  if (path.startsWith("\\\\?\\UNC\\")) return `\\\\${path.slice("\\\\?\\UNC\\".length)}`;
  if (path.startsWith("\\\\?\\")) return path.slice("\\\\?\\".length);
  return path;
}

import { invoke, isTauri } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

export interface LocalMaintenancePlan {
  kind: "backup" | "restore";
  sourcePath: string;
  destinationPath: string;
  fileCount: number;
  estimatedBytes: number;
  authorizationToken: string;
}

export async function chooseMaintenanceDirectory(): Promise<string | null> {
  if (!isTauri()) return null;
  const selected = await open({ directory: true, multiple: false, title: "选择文件夹" });
  return typeof selected === "string" ? selected : null;
}

export function previewLocalBackup(parentPath: string): Promise<LocalMaintenancePlan> {
  return invoke("preview_local_backup", { parentPath });
}

export function previewLocalRestore(
  backupPath: string,
  parentPath: string,
): Promise<LocalMaintenancePlan> {
  return invoke("preview_local_restore", { backupPath, parentPath });
}

export function executeLocalMaintenance(plan: LocalMaintenancePlan): Promise<void> {
  return invoke("execute_local_maintenance", { plan });
}

export function getCatalogId(): Promise<string> {
  if (!isTauri()) return Promise.resolve("browser-local-catalog");
  return invoke("get_catalog_id");
}

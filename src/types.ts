export type CategoryId =
  | "system_temp"
  | "browser_cache"
  | "old_downloads"
  | "dev_artifacts";

export interface ScanItem {
  path: string;
  name: string;
  sizeBytes: number;
  category: CategoryId;
  isDir: boolean;
  modifiedDaysAgo: number | null;
  reason: string;
}

export interface CategorySummary {
  id: CategoryId;
  title: string;
  description: string;
  totalBytes: number;
  itemCount: number;
  items: ScanItem[];
}

export interface DiskOverview {
  name: string;
  mountPoint: string;
  isPrimary: boolean;
  totalBytes: number;
  usedBytes: number;
  availableBytes: number;
  usedPercent: number;
}

export interface ScanProgress {
  stage: string;
  currentCategory: string;
  scannedItems: number;
  reclaimableBytes: number;
  percent: number;
}

export interface ScanResult {
  disk: DiskOverview;
  categories: CategorySummary[];
  totalReclaimableBytes: number;
  totalItems: number;
  scanDurationMs: number;
}

export interface ScanOptions {
  targetDrive: string | null;
  downloadsOlderThanDays: number;
  largeInstallerMb: number;
  devRootPath: string | null;
  devStaleDays: number;
}

export interface CleanItemRequest {
  path: string;
  category: CategoryId;
  sizeBytes: number;
}

export interface SkippedItem {
  path: string;
  reason: string;
}

export interface CleanSummary {
  freedBytes: number;
  movedCount: number;
  skippedItems: SkippedItem[];
}
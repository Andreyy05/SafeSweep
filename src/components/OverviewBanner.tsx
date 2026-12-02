import { HardDrive, Sparkles, Clock } from "lucide-react";
import type { DiskOverview, ScanProgress } from "../types";
import { formatBytes, formatDuration } from "../utils";

interface OverviewBannerProps {
  disks: DiskOverview[];
  selectedDrive: string | null;
  onSelectDrive: (mountPoint: string) => void;
  disk: DiskOverview | null;
  reclaimableBytes: number;
  totalItems: number;
  selectedBytes: number;
  selectedCount: number;
  scanDurationMs: number | null;
  isScanning: boolean;
  progress: ScanProgress | null;
}

export function OverviewBanner({
  disks,
  selectedDrive,
  onSelectDrive,
  disk,
  reclaimableBytes,
  totalItems,
  selectedBytes,
  selectedCount,
  scanDurationMs,
  isScanning,
  progress,
}: OverviewBannerProps) {
  const usedPercent = disk?.usedPercent ?? 0;
  const reclaimablePercent =
    disk && disk.totalBytes > 0
      ? Math.min((reclaimableBytes / disk.totalBytes) * 100, usedPercent)
      : 0;
  const baseUsedPercent = Math.max(0, usedPercent - reclaimablePercent);

  return (
    <section className="rounded-xl bg-[#121215] border border-[#27272A] p-5 space-y-4">
      {/* Connected Drives Selector */}
      {disks.length > 0 && (
        <div className="flex flex-wrap items-center gap-2 pb-3.5 border-b border-[#27272A]">
          <span className="text-[11px] uppercase tracking-wider text-zinc-500 mr-1">
            Drives
          </span>
          {disks.map((d) => {
            const active =
              (selectedDrive && d.mountPoint.toLowerCase() === selectedDrive.toLowerCase()) ||
              (!selectedDrive && d.isPrimary);
            return (
              <button
                key={d.mountPoint}
                type="button"
                disabled={isScanning}
                onClick={() => onSelectDrive(d.mountPoint)}
                className={`flex items-center gap-2 px-3 py-1.5 rounded-lg text-xs border transition-colors cursor-pointer disabled:opacity-50 ${
                  active
                    ? "bg-emerald-500/10 border-emerald-500/40 text-emerald-300"
                    : "bg-[#09090B] border-[#27272A] text-zinc-400 hover:text-zinc-200 hover:border-zinc-600"
                }`}
              >
                <HardDrive className="w-3.5 h-3.5 shrink-0" />
                <span className="font-mono-num font-medium">{d.mountPoint}</span>
                <span className="text-[11px] text-zinc-500 hidden sm:inline">
                  {d.name}
                </span>
                <span className="font-mono-num text-[11px] opacity-80">
                  {d.usedPercent.toFixed(0)}%
                </span>
              </button>
            );
          })}
        </div>
      )}

      <div className="grid grid-cols-1 md:grid-cols-12 gap-6 items-center">
        <div className="md:col-span-7 space-y-3">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-sm font-medium text-zinc-200">
              <HardDrive className="w-4 h-4 text-zinc-400" />
              <span>{disk?.isPrimary ? "Primary Drive" : disk?.name ?? "Selected Drive"}</span>
              {disk && (
                <span className="font-mono-num text-xs px-1.5 py-0.5 rounded bg-zinc-800/80 text-zinc-300 border border-[#27272A]">
                  {disk.mountPoint}
                </span>
              )}
            </div>
            {disk ? (
              <span className="font-mono-num text-xs text-zinc-400">
                {formatBytes(disk.usedBytes)} used of {formatBytes(disk.totalBytes)}{" "}
                <span className="text-zinc-500">({disk.usedPercent.toFixed(1)}%)</span>
              </span>
            ) : (
              <span className="font-mono-num text-xs text-zinc-500">Reading drive...</span>
            )}
          </div>

          <div className="h-2.5 w-full rounded-full bg-zinc-900 border border-[#27272A] overflow-hidden flex">
            <div
              className="h-full bg-zinc-400 transition-all duration-500"
              style={{ width: `${baseUsedPercent}%` }}
            />
            {reclaimablePercent > 0 && (
              <div
                className="h-full bg-emerald-500 transition-all duration-500"
                style={{ width: `${Math.max(reclaimablePercent, 0.8)}%` }}
                title={`Reclaimable: ${formatBytes(reclaimableBytes)}`}
              />
            )}
          </div>

          <div className="flex flex-wrap items-center gap-4 text-xs text-zinc-400">
            <span className="flex items-center gap-1.5">
              <span className="w-2 h-2 rounded-full bg-zinc-400" />
              Used space
            </span>
            <span className="flex items-center gap-1.5">
              <span className="w-2 h-2 rounded-full bg-emerald-500" />
              Reclaimable
            </span>
            {disk && (
              <span className="ml-auto font-mono-num text-zinc-400">
                {formatBytes(disk.availableBytes)} free
              </span>
            )}
          </div>
        </div>

        <div className="md:col-span-5 md:border-l md:border-[#27272A] md:pl-6 flex flex-col justify-center">
          <div className="flex items-center justify-between text-xs text-zinc-400 mb-1">
            <span className="flex items-center gap-1.5">
              <Sparkles className="w-3.5 h-3.5 text-emerald-400" />
              Reclaimable Space
            </span>
            {scanDurationMs !== null && !isScanning && (
              <span className="flex items-center gap-1 font-mono-num text-zinc-500">
                <Clock className="w-3 h-3" />
                {formatDuration(scanDurationMs)}
              </span>
            )}
          </div>

          <div className="flex items-baseline gap-2.5">
            <span className="font-mono-num text-3xl font-semibold tracking-tight text-zinc-50">
              {formatBytes(reclaimableBytes)}
            </span>
            <span className="font-mono-num text-xs text-zinc-500">
              {totalItems} {totalItems === 1 ? "item" : "items"}
            </span>
          </div>

          <div className="mt-1.5 text-xs text-zinc-400 font-mono-num">
            {selectedCount > 0 ? (
              <span className="text-emerald-400">
                {formatBytes(selectedBytes)} selected ({selectedCount}{" "}
                {selectedCount === 1 ? "item" : "items"})
              </span>
            ) : (
              <span className="text-zinc-500">Read-only dry run — select items to move to Trash</span>
            )}
          </div>
        </div>
      </div>

      {isScanning && progress && (
        <div className="mt-4 pt-4 border-t border-[#27272A] space-y-2">
          <div className="flex items-center justify-between text-xs">
            <span className="text-zinc-300">
              Scanning <span className="text-emerald-400 font-medium">{progress.currentCategory}</span>...
            </span>
            <span className="font-mono-num text-zinc-400">
              {progress.scannedItems} items · {formatBytes(progress.reclaimableBytes)} · {progress.percent}%
            </span>
          </div>
          <div className="h-1.5 w-full rounded-full bg-zinc-900 overflow-hidden">
            <div
              className="h-full bg-emerald-500 transition-all duration-300"
              style={{ width: `${progress.percent}%` }}
            />
          </div>
        </div>
      )}
    </section>
  );
}
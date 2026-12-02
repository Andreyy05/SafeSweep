import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import {
  ShieldCheck,
  ScanSearch,
  Trash2,
  SlidersHorizontal,
  AlertCircle,
} from "lucide-react";

import type {
  CleanItemRequest,
  CleanSummary,
  DiskOverview,
  ScanItem,
  ScanOptions,
  ScanProgress,
  ScanResult,
} from "./types";
import { formatBytes } from "./utils";
import { OverviewBanner } from "./components/OverviewBanner";
import { CategoryCard } from "./components/CategoryCard";
import { ConfirmModal } from "./components/ConfirmModal";
import { CleanupResultBanner } from "./components/CleanupResultBanner";

export function App() {
  const [disks, setDisks] = useState<DiskOverview[]>([]);
  const [disk, setDisk] = useState<DiskOverview | null>(null);
  const [scanResult, setScanResult] = useState<ScanResult | null>(null);
  const [isScanning, setIsScanning] = useState(false);
  const [progress, setProgress] = useState<ScanProgress | null>(null);
  const [selectedPaths, setSelectedPaths] = useState<Set<string>>(new Set());
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [isCleaning, setIsCleaning] = useState(false);
  const [cleanSummary, setCleanSummary] = useState<CleanSummary | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const [options, setOptions] = useState<ScanOptions>({
    targetDrive: null,
    downloadsOlderThanDays: 30,
    largeInstallerMb: 100,
    devRootPath: null,
    devStaleDays: 30,
  });

  const refreshDisks = useCallback(async (activeMount?: string | null) => {
    try {
      const all = await invoke<DiskOverview[]>("get_all_disks");
      setDisks(all);
      const current =
        (activeMount &&
          all.find((d) => d.mountPoint.toLowerCase() === activeMount.toLowerCase())) ||
        all[0] ||
        null;
      setDisk(current);
      if (!activeMount && current) {
        setOptions((prev) =>
          prev.targetDrive ? prev : { ...prev, targetDrive: current.mountPoint }
        );
      }
    } catch (err) {
      console.error("Failed to load disks:", err);
    }
  }, []);

  useEffect(() => {
    refreshDisks(null);
  }, [refreshDisks]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen<ScanProgress>("scan-progress", (event) => {
      setProgress(event.payload);
    }).then((fn) => {
      unlisten = fn;
    });

    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const handleScan = useCallback(
    async (overrideOptions?: ScanOptions) => {
      const activeOpts = overrideOptions ?? options;
      setErrorMsg(null);
      setCleanSummary(null);
      setIsScanning(true);
      setProgress({
        stage: "starting",
        currentCategory: "Initializing",
        scannedItems: 0,
        reclaimableBytes: 0,
        percent: 5,
      });

      try {
        const result = await invoke<ScanResult>("scan_system", {
          options: activeOpts,
        });
        setScanResult(result);
        setDisk(result.disk);
        setSelectedPaths(new Set());
        refreshDisks(result.disk.mountPoint);
      } catch (err) {
        setErrorMsg(String(err));
      } finally {
        setIsScanning(false);
      }
    },
    [options, refreshDisks]
  );

  const handleSelectDrive = useCallback(
    (mountPoint: string) => {
      const chosen = disks.find(
        (d) => d.mountPoint.toLowerCase() === mountPoint.toLowerCase()
      );
      if (chosen) {
        setDisk(chosen);
      }
      const nextOptions: ScanOptions = { ...options, targetDrive: mountPoint };
      setOptions(nextOptions);
      setScanResult(null);
      setSelectedPaths(new Set());
      setCleanSummary(null);
    },
    [disks, options]
  );

  const handlePickDevFolder = useCallback(async () => {
    setErrorMsg(null);
    try {
      const picked = await open({
        directory: true,
        multiple: false,
        title: "Select Root Projects Folder (e.g., ~/Projects)",
      });
      if (typeof picked === "string" && picked.length > 0) {
        const validated = await invoke<string>("validate_dev_folder", {
          path: picked,
        });
        const nextOptions: ScanOptions = { ...options, devRootPath: validated };
        setOptions(nextOptions);
        await handleScan(nextOptions);
      }
    } catch (err) {
      setErrorMsg(String(err));
    }
  }, [options, handleScan]);

  const handleClearDevFolder = useCallback(() => {
    setOptions((prev) => ({ ...prev, devRootPath: null }));
  }, []);

  const handleToggleItem = useCallback((path: string) => {
    setSelectedPaths((prev) => {
      const next = new Set(prev);
      if (next.has(path)) {
        next.delete(path);
      } else {
        next.add(path);
      }
      return next;
    });
  }, []);

  const handleToggleCategory = useCallback(
    (items: ScanItem[], selectAll: boolean) => {
      setSelectedPaths((prev) => {
        const next = new Set(prev);
        for (const item of items) {
          if (selectAll) {
            next.add(item.path);
          } else {
            next.delete(item.path);
          }
        }
        return next;
      });
    },
    []
  );

  const handleRevealItem = useCallback(async (path: string) => {
    try {
      await invoke("reveal_in_file_manager", { path });
    } catch (err) {
      setErrorMsg(String(err));
    }
  }, []);

  const selectedRequests = useMemo<CleanItemRequest[]>(() => {
    if (!scanResult) return [];
    const list: CleanItemRequest[] = [];
    for (const cat of scanResult.categories) {
      for (const item of cat.items) {
        if (selectedPaths.has(item.path)) {
          list.push({
            path: item.path,
            category: item.category,
            sizeBytes: item.sizeBytes,
          });
        }
      }
    }
    return list;
  }, [scanResult, selectedPaths]);

  const selectedBytes = useMemo(
    () => selectedRequests.reduce((acc, r) => acc + r.sizeBytes, 0),
    [selectedRequests]
  );

  const handleConfirmClean = useCallback(async () => {
    if (selectedRequests.length === 0) return;
    setIsCleaning(true);
    setErrorMsg(null);

    try {
      const approvedDevRoot =
        options.devRootPath ?? (disk && !disk.isPrimary ? disk.mountPoint : null);

      const summary = await invoke<CleanSummary>("clean_selected_items", {
        items: selectedRequests,
        approvedDevRoot,
      });
      setCleanSummary(summary);
      setConfirmOpen(false);
      setSelectedPaths(new Set());

      const refreshed = await invoke<ScanResult>("scan_system", { options });
      setScanResult(refreshed);
      setDisk(refreshed.disk);
      refreshDisks(refreshed.disk.mountPoint);
    } catch (err) {
      setErrorMsg(String(err));
      setConfirmOpen(false);
    } finally {
      setIsCleaning(false);
    }
  }, [selectedRequests, options, disk, refreshDisks]);

  const activeDriveLabel = disk?.mountPoint ?? "System";

  return (
    <div className="min-h-screen bg-[#09090B] text-zinc-100 flex flex-col">
      <header className="sticky top-0 z-30 bg-[#09090B]/90 backdrop-blur-md border-b border-[#27272A]">
        <div className="max-w-5xl mx-auto px-6 h-16 flex items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="w-8 h-8 rounded-lg bg-emerald-500/10 border border-emerald-500/25 flex items-center justify-center">
              <ShieldCheck className="w-4.5 h-4.5 text-emerald-400" />
            </div>
            <div>
              <h1 className="text-sm font-semibold tracking-tight text-zinc-50 leading-none">
                SafeSweep
              </h1>
              <p className="text-[11px] text-zinc-500 mt-1 leading-none">
                Defensive Storage Cleaner
              </p>
            </div>
          </div>

          <div className="flex items-center gap-3">
            <span className="hidden sm:inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-medium bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
              <span className="w-1.5 h-1.5 rounded-full bg-emerald-400" />
              Safe Mode: Moves to Trash
            </span>

            <button
              type="button"
              onClick={() => handleScan()}
              disabled={isScanning || isCleaning}
              className="flex items-center gap-2 px-4 py-2 rounded-lg text-xs font-medium bg-zinc-100 hover:bg-white text-zinc-950 transition-colors cursor-pointer disabled:opacity-50"
            >
              <ScanSearch className={`w-3.5 h-3.5 ${isScanning ? "animate-pulse" : ""}`} />
              {isScanning ? "Scanning..." : `Scan ${activeDriveLabel}`}
            </button>
          </div>
        </div>
      </header>

      <main className="flex-1 max-w-5xl w-full mx-auto px-6 py-6 space-y-5 pb-28">
        <OverviewBanner
          disks={disks}
          selectedDrive={options.targetDrive}
          onSelectDrive={handleSelectDrive}
          disk={disk}
          reclaimableBytes={scanResult?.totalReclaimableBytes ?? 0}
          totalItems={scanResult?.totalItems ?? 0}
          selectedBytes={selectedBytes}
          selectedCount={selectedRequests.length}
          scanDurationMs={scanResult?.scanDurationMs ?? null}
          isScanning={isScanning}
          progress={progress}
        />

        {errorMsg && (
          <div className="flex items-start gap-2.5 rounded-xl bg-red-500/10 border border-red-500/25 p-3.5 text-xs text-red-200">
            <AlertCircle className="w-4 h-4 text-red-400 shrink-0 mt-0.5" />
            <span className="flex-1">{errorMsg}</span>
          </div>
        )}

        {cleanSummary && (
          <CleanupResultBanner
            summary={cleanSummary}
            onDismiss={() => setCleanSummary(null)}
          />
        )}

        <div className="flex flex-wrap items-center justify-between gap-3 px-1 text-xs text-zinc-400">
          <div className="flex items-center gap-2 text-zinc-300 font-medium">
            <SlidersHorizontal className="w-3.5 h-3.5 text-zinc-500" />
            <span>Scan Rules</span>
          </div>
          <div className="flex flex-wrap items-center gap-4">
            <label className="flex items-center gap-2">
              <span className="text-zinc-500">Downloads older than</span>
              <select
                value={options.downloadsOlderThanDays}
                onChange={(e) =>
                  setOptions((prev) => ({
                    ...prev,
                    downloadsOlderThanDays: Number(e.target.value),
                  }))
                }
                className="font-mono-num bg-[#121215] border border-[#27272A] rounded-md px-2 py-1 text-zinc-200 focus:outline-none focus:border-zinc-500"
              >
                <option value={14}>14 days</option>
                <option value={30}>30 days</option>
                <option value={60}>60 days</option>
                <option value={90}>90 days</option>
              </select>
            </label>

            <label className="flex items-center gap-2">
              <span className="text-zinc-500">Stale dev projects</span>
              <select
                value={options.devStaleDays}
                onChange={(e) =>
                  setOptions((prev) => ({
                    ...prev,
                    devStaleDays: Number(e.target.value),
                  }))
                }
                className="font-mono-num bg-[#121215] border border-[#27272A] rounded-md px-2 py-1 text-zinc-200 focus:outline-none focus:border-zinc-500"
              >
                <option value={14}>14+ days</option>
                <option value={30}>30+ days</option>
                <option value={60}>60+ days</option>
                <option value={90}>90+ days</option>
              </select>
            </label>
          </div>
        </div>

        {scanResult ? (
          <div className="space-y-3">
            {scanResult.categories.map((cat) => (
              <CategoryCard
                key={cat.id}
                category={cat}
                selectedPaths={selectedPaths}
                onToggleItem={handleToggleItem}
                onToggleCategory={handleToggleCategory}
                onRevealItem={handleRevealItem}
                devRootPath={options.devRootPath}
                onPickDevFolder={
                  cat.id === "dev_artifacts" ? handlePickDevFolder : undefined
                }
                onClearDevFolder={
                  cat.id === "dev_artifacts" ? handleClearDevFolder : undefined
                }
              />
            ))}
          </div>
        ) : (
          <div className="rounded-xl bg-[#121215] border border-[#27272A] p-12 text-center space-y-3">
            <div className="w-11 h-11 rounded-xl bg-zinc-900 border border-[#27272A] flex items-center justify-center mx-auto">
              <ScanSearch className="w-5 h-5 text-zinc-400" />
            </div>
            <div className="space-y-1">
              <h2 className="text-sm font-medium text-zinc-200">
                Ready for a Read-Only Scan on {activeDriveLabel}
              </h2>
              <p className="text-xs text-zinc-500 max-w-md mx-auto">
                Click <span className="text-zinc-300 font-medium">Scan {activeDriveLabel}</span> to
                analyze reclaimable files on this drive. Nothing is modified until you confirm.
              </p>
            </div>
            <div className="pt-2">
              <button
                type="button"
                onClick={() => handleScan()}
                disabled={isScanning}
                className="inline-flex items-center gap-2 px-4 py-2 rounded-lg text-xs font-medium bg-emerald-500 hover:bg-emerald-400 text-zinc-950 transition-colors cursor-pointer disabled:opacity-50"
              >
                <ScanSearch className="w-3.5 h-3.5" />
                {isScanning ? "Scanning..." : `Start Dry-Run Scan (${activeDriveLabel})`}
              </button>
            </div>
          </div>
        )}
      </main>

      {selectedRequests.length > 0 && (
        <div className="fixed bottom-0 inset-x-0 z-30 bg-[#121215]/95 backdrop-blur-md border-t border-[#27272A]">
          <div className="max-w-5xl mx-auto px-6 h-16 flex items-center justify-between gap-4">
            <div className="flex items-center gap-3 text-xs">
              <span className="font-mono-num text-sm font-semibold text-zinc-50">
                {formatBytes(selectedBytes)}
              </span>
              <span className="text-zinc-400">
                across{" "}
                <span className="font-mono-num text-zinc-200">
                  {selectedRequests.length}
                </span>{" "}
                {selectedRequests.length === 1 ? "item" : "items"} selected
              </span>
              <button
                type="button"
                onClick={() => setSelectedPaths(new Set())}
                className="text-zinc-500 hover:text-zinc-300 underline underline-offset-2 cursor-pointer"
              >
                Clear
              </button>
            </div>

            <button
              type="button"
              onClick={() => setConfirmOpen(true)}
              disabled={isCleaning || isScanning}
              className="flex items-center gap-2 px-4 py-2 rounded-lg text-xs font-medium bg-emerald-500 hover:bg-emerald-400 text-zinc-950 transition-colors cursor-pointer disabled:opacity-50"
            >
              <Trash2 className="w-3.5 h-3.5" />
              Move to Trash
            </button>
          </div>
        </div>
      )}

      <ConfirmModal
        open={confirmOpen}
        selectedCount={selectedRequests.length}
        selectedBytes={selectedBytes}
        isCleaning={isCleaning}
        onCancel={() => setConfirmOpen(false)}
        onConfirm={handleConfirmClean}
      />
    </div>
  );
}

export default App;
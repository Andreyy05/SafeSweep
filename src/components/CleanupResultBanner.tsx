import { useState } from "react";
import { CheckCircle2, AlertTriangle, ChevronDown, ChevronRight, X } from "lucide-react";
import type { CleanSummary } from "../types";
import { formatBytes } from "../utils";

interface CleanupResultBannerProps {
  summary: CleanSummary;
  onDismiss: () => void;
}

export function CleanupResultBanner({ summary, onDismiss }: CleanupResultBannerProps) {
  const [showSkipped, setShowSkipped] = useState(false);

  return (
    <div className="rounded-xl bg-[#121215] border border-emerald-500/30 p-4 space-y-3">
      <div className="flex items-start justify-between gap-3">
        <div className="flex items-start gap-3">
          <CheckCircle2 className="w-5 h-5 text-emerald-400 shrink-0 mt-0.5" />
          <div>
            <h3 className="text-sm font-medium text-zinc-100">
              Moved{" "}
              <span className="font-mono-num text-emerald-400">
                {summary.movedCount}
              </span>{" "}
              {summary.movedCount === 1 ? "item" : "items"} to Trash (
              <span className="font-mono-num text-emerald-400">
                {formatBytes(summary.freedBytes)}
              </span>
              )
            </h3>
            <p className="text-xs text-zinc-400 mt-0.5">
              Items can be restored anytime from your OS Recycle Bin / Trash.
            </p>
          </div>
        </div>
        <button
          type="button"
          onClick={onDismiss}
          className="p-1 rounded-md text-zinc-500 hover:text-zinc-200 hover:bg-zinc-800 cursor-pointer"
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      {summary.skippedItems.length > 0 && (
        <div className="rounded-lg bg-amber-500/[0.06] border border-amber-500/20 px-3 py-2">
          <button
            type="button"
            onClick={() => setShowSkipped((prev) => !prev)}
            className="w-full flex items-center justify-between text-xs text-amber-300 cursor-pointer"
          >
            <span className="flex items-center gap-2">
              <AlertTriangle className="w-3.5 h-3.5 text-amber-400" />
              <span className="font-mono-num">{summary.skippedItems.length}</span>{" "}
              {summary.skippedItems.length === 1 ? "item was" : "items were"} safely skipped
              (locked or in use)
            </span>
            {showSkipped ? (
              <ChevronDown className="w-3.5 h-3.5" />
            ) : (
              <ChevronRight className="w-3.5 h-3.5" />
            )}
          </button>

          {showSkipped && (
            <ul className="mt-2 pt-2 border-t border-amber-500/20 space-y-1.5 max-h-40 overflow-y-auto">
              {summary.skippedItems.map((skip) => (
                <li key={skip.path} className="text-[11px] font-mono-num">
                  <div className="text-zinc-300 truncate">{skip.path}</div>
                  <div className="text-amber-400/80">{skip.reason}</div>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </div>
  );
}
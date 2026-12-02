import { ShieldCheck, Trash2, X } from "lucide-react";
import { formatBytes } from "../utils";

interface ConfirmModalProps {
  open: boolean;
  selectedCount: number;
  selectedBytes: number;
  isCleaning: boolean;
  onCancel: () => void;
  onConfirm: () => void;
}

export function ConfirmModal({
  open,
  selectedCount,
  selectedBytes,
  isCleaning,
  onCancel,
  onConfirm,
}: ConfirmModalProps) {
  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-xs p-4">
      <div className="w-full max-w-md rounded-xl bg-[#121215] border border-[#27272A] shadow-2xl overflow-hidden">
        <div className="flex items-center justify-between px-5 py-4 border-b border-[#27272A]">
          <div className="flex items-center gap-2.5">
            <span className="p-1.5 rounded-lg bg-emerald-500/10 border border-emerald-500/20">
              <Trash2 className="w-4 h-4 text-emerald-400" />
            </span>
            <h2 className="text-sm font-semibold text-zinc-100">
              Confirm Move to Trash
            </h2>
          </div>
          <button
            type="button"
            onClick={onCancel}
            disabled={isCleaning}
            className="p-1 rounded-md text-zinc-500 hover:text-zinc-200 hover:bg-zinc-800 transition-colors cursor-pointer disabled:opacity-40"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-4">
          <div className="grid grid-cols-2 gap-3">
            <div className="rounded-lg bg-[#09090B] border border-[#27272A] p-3.5">
              <div className="text-[11px] uppercase tracking-wider text-zinc-500">
                Selected Size
              </div>
              <div className="font-mono-num text-xl font-semibold text-zinc-50 mt-1">
                {formatBytes(selectedBytes)}
              </div>
            </div>
            <div className="rounded-lg bg-[#09090B] border border-[#27272A] p-3.5">
              <div className="text-[11px] uppercase tracking-wider text-zinc-500">
                Items to Move
              </div>
              <div className="font-mono-num text-xl font-semibold text-zinc-50 mt-1">
                {selectedCount}
              </div>
            </div>
          </div>

          <div className="flex items-start gap-2.5 rounded-lg bg-emerald-500/[0.06] border border-emerald-500/20 p-3 text-xs text-emerald-200/90">
            <ShieldCheck className="w-4 h-4 text-emerald-400 shrink-0 mt-0.5" />
            <p className="leading-relaxed">
              <strong className="text-emerald-300 font-medium">100% Recoverable:</strong>{" "}
              SafeSweep never permanently deletes files. Every path is re-validated by the
              Rust safety guard and moved to your OS Recycle Bin / Trash. Locked files are
              safely skipped.
            </p>
          </div>
        </div>

        <div className="flex items-center justify-end gap-2.5 px-5 py-3.5 bg-[#0D0D10] border-t border-[#27272A]">
          <button
            type="button"
            onClick={onCancel}
            disabled={isCleaning}
            className="px-3.5 py-2 rounded-lg text-xs font-medium text-zinc-300 hover:text-zinc-100 hover:bg-zinc-800 border border-[#27272A] transition-colors cursor-pointer disabled:opacity-40"
          >
            Cancel
          </button>
          <button
            type="button"
            onClick={onConfirm}
            disabled={isCleaning}
            className="flex items-center gap-1.5 px-4 py-2 rounded-lg text-xs font-medium bg-emerald-500 hover:bg-emerald-400 text-zinc-950 transition-colors cursor-pointer disabled:opacity-50"
          >
            <Trash2 className="w-3.5 h-3.5" />
            {isCleaning ? "Moving to Trash..." : "Move to Trash"}
          </button>
        </div>
      </div>
    </div>
  );
}
import { useState } from "react";
import {
  ChevronDown,
  ChevronRight,
  Folder,
  File,
  FolderOpen,
  Trash2,
  Globe,
  Download,
  Code2,
  FolderSearch,
  X,
} from "lucide-react";
import type { CategoryId, CategorySummary, ScanItem } from "../types";
import { formatBytes } from "../utils";

interface CategoryCardProps {
  category: CategorySummary;
  selectedPaths: Set<string>;
  onToggleItem: (path: string) => void;
  onToggleCategory: (items: ScanItem[], selectAll: boolean) => void;
  onRevealItem: (path: string) => void;
  devRootPath?: string | null;
  onPickDevFolder?: () => void;
  onClearDevFolder?: () => void;
}

function getCategoryIcon(id: CategoryId) {
  switch (id) {
    case "system_temp":
      return <Trash2 className="w-4 h-4 text-amber-400" />;
    case "browser_cache":
      return <Globe className="w-4 h-4 text-sky-400" />;
    case "old_downloads":
      return <Download className="w-4 h-4 text-violet-400" />;
    case "dev_artifacts":
      return <Code2 className="w-4 h-4 text-emerald-400" />;
  }
}

export function CategoryCard({
  category,
  selectedPaths,
  onToggleItem,
  onToggleCategory,
  onRevealItem,
  devRootPath,
  onPickDevFolder,
  onClearDevFolder,
}: CategoryCardProps) {
  const [expanded, setExpanded] = useState(false);

  const selectedInCat = category.items.filter((i) => selectedPaths.has(i.path));
  const allSelected =
    category.items.length > 0 && selectedInCat.length === category.items.length;
  const someSelected =
    selectedInCat.length > 0 && selectedInCat.length < category.items.length;
  const selectedBytes = selectedInCat.reduce((acc, i) => acc + i.sizeBytes, 0);

  return (
    <div className="rounded-xl bg-[#121215] border border-[#27272A] overflow-hidden transition-colors hover:border-zinc-700">
      <div className="flex items-center gap-3 px-4 py-3.5">
        <input
          type="checkbox"
          checked={allSelected}
          ref={(el) => {
            if (el) el.indeterminate = someSelected;
          }}
          disabled={category.items.length === 0}
          onChange={() => onToggleCategory(category.items, !allSelected)}
          aria-label={`Select all in ${category.title}`}
          className="h-4 w-4 rounded border-zinc-700 bg-zinc-900 accent-emerald-500 cursor-pointer disabled:opacity-30 disabled:cursor-not-allowed"
        />

        <button
          type="button"
          onClick={() => setExpanded((prev) => !prev)}
          className="flex-1 flex items-center gap-3 text-left min-w-0 cursor-pointer"
        >
          <span className="p-2 rounded-lg bg-zinc-900 border border-[#27272A] shrink-0">
            {getCategoryIcon(category.id)}
          </span>

          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2">
              <h3 className="text-sm font-medium text-zinc-100 truncate">
                {category.title}
              </h3>
              <span className="font-mono-num text-[11px] px-1.5 py-0.5 rounded bg-zinc-900 text-zinc-400 border border-[#27272A]">
                {category.itemCount} {category.itemCount === 1 ? "item" : "items"}
              </span>
              {selectedInCat.length > 0 && (
                <span className="font-mono-num text-[11px] px-1.5 py-0.5 rounded bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
                  {formatBytes(selectedBytes)} selected
                </span>
              )}
            </div>
            <p className="text-xs text-zinc-500 truncate mt-0.5">
              {category.description}
            </p>
          </div>
        </button>

        {category.id === "dev_artifacts" && onPickDevFolder && (
          <div className="flex items-center gap-1.5 shrink-0">
            <button
              type="button"
              onClick={onPickDevFolder}
              className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium bg-zinc-900 hover:bg-zinc-800 text-zinc-200 border border-[#27272A] transition-colors cursor-pointer"
            >
              <FolderSearch className="w-3.5 h-3.5 text-emerald-400" />
              {devRootPath ? "Change Folder" : "Pick Projects Folder"}
            </button>
            {devRootPath && onClearDevFolder && (
              <button
                type="button"
                onClick={onClearDevFolder}
                title="Clear custom projects folder"
                className="p-1.5 rounded-lg text-zinc-500 hover:text-zinc-200 hover:bg-zinc-800 border border-transparent hover:border-[#27272A] transition-colors cursor-pointer"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            )}
          </div>
        )}

        <button
          type="button"
          onClick={() => setExpanded((prev) => !prev)}
          className="flex items-center gap-3 shrink-0 pl-2 cursor-pointer"
        >
          <span className="font-mono-num text-sm font-medium text-zinc-100">
            {formatBytes(category.totalBytes)}
          </span>
          {expanded ? (
            <ChevronDown className="w-4 h-4 text-zinc-400" />
          ) : (
            <ChevronRight className="w-4 h-4 text-zinc-400" />
          )}
        </button>
      </div>

      {expanded && (
        <div className="border-t border-[#27272A] bg-[#0D0D10]">
          {category.items.length === 0 ? (
            <div className="px-4 py-6 text-center text-xs text-zinc-500">
              {category.id === "dev_artifacts" && !devRootPath
                ? "Pick a projects folder above and run a scan to find stale node_modules, target, .venv, or __pycache__ directories."
                : "No reclaimable items found in this category."}
            </div>
          ) : (
            <div className="max-h-80 overflow-y-auto divide-y divide-[#1E1E22]">
              {category.items.map((item) => {
                const checked = selectedPaths.has(item.path);
                return (
                  <div
                    key={item.path}
                    className={`flex items-center gap-3 px-4 py-2.5 text-xs transition-colors ${
                      checked ? "bg-emerald-500/[0.04]" : "hover:bg-zinc-900/60"
                    }`}
                  >
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() => onToggleItem(item.path)}
                      aria-label={`Select ${item.name}`}
                      className="h-3.5 w-3.5 rounded border-zinc-700 bg-zinc-900 accent-emerald-500 cursor-pointer shrink-0"
                    />

                    {item.isDir ? (
                      <Folder className="w-3.5 h-3.5 text-zinc-400 shrink-0" />
                    ) : (
                      <File className="w-3.5 h-3.5 text-zinc-500 shrink-0" />
                    )}

                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2">
                        <span className="font-medium text-zinc-200 truncate">
                          {item.name}
                        </span>
                        <span className="text-[11px] text-zinc-500 truncate hidden sm:inline">
                          · {item.reason}
                        </span>
                      </div>
                      <div
                        className="font-mono-num text-[11px] text-zinc-600 truncate"
                        title={item.path}
                      >
                        {item.path}
                      </div>
                    </div>

                    <span className="font-mono-num text-zinc-200 shrink-0 w-20 text-right">
                      {formatBytes(item.sizeBytes)}
                    </span>

                    <button
                      type="button"
                      onClick={() => onRevealItem(item.path)}
                      title="Open in Explorer / Finder"
                      className="p-1.5 rounded-md text-zinc-500 hover:text-zinc-100 hover:bg-zinc-800 border border-transparent hover:border-[#27272A] transition-colors shrink-0 cursor-pointer"
                    >
                      <FolderOpen className="w-3.5 h-3.5" />
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
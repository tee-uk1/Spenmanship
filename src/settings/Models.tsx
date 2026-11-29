import { api, formatBytes, type DownloadProgress, type ModelEntry } from "../api";
import { Button } from "./ui";

export function Models({
  models,
  active,
  progress,
  errors,
  onChanged,
  onError,
}: {
  models: ModelEntry[];
  active: string | null;
  progress: Record<string, DownloadProgress>;
  errors: Record<string, string>;
  onChanged: () => void;
  onError: (id: string, msg: string) => void;
}) {
  const download = async (id: string) => {
    onError(id, "");
    const p = api.downloadModel(id);
    onChanged();
    try {
      await p;
    } catch (e) {
      onError(id, String(e));
    }
    onChanged();
  };

  return (
    <ul className="space-y-3">
      {models.map((m) => {
        const p = progress[m.id];
        const pct = p ? Math.floor((p.downloaded / Math.max(p.total, 1)) * 100) : 0;
        const isActive = active === m.id && m.installed;
        return (
          <li
            key={m.id}
            className={`rounded-xl border p-4 ${
              isActive ? "border-nib bg-teal-50/60 dark:bg-teal-500/10" : "border-black/10 dark:border-white/10"
            }`}
          >
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div className="min-w-0">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="font-medium">{m.name}</span>
                  {m.recommended && (
                    <span className="rounded-full bg-amber-100 px-2 py-0.5 text-xs font-medium text-amber-900 dark:bg-amber-500/20 dark:text-amber-200">
                      Recommended for this PC
                    </span>
                  )}
                  {isActive && (
                    <span className="rounded-full bg-nib px-2 py-0.5 text-xs font-medium text-white">In use</span>
                  )}
                </div>
                <p className="mt-1 text-sm text-black/60 dark:text-white/60">{m.notes}</p>
                <p className="mt-1 text-xs text-black/50 dark:text-white/50">
                  {formatBytes(m.size)} · Speed: {m.speed} · Accuracy: {m.accuracy}
                  {m.engine === "llama" ? "" : ` · ${m.english_only ? "English only" : "~100 languages"}`}
                  {m.bundled ? " · Included with Spenmanship" : ""}
                </p>
              </div>
              <div className="flex shrink-0 gap-2">
                {m.downloading ? (
                  <Button label={`Cancel downloading ${m.name}`} onClick={() => api.cancelDownload(m.id)}>
                    Cancel
                  </Button>
                ) : m.installed ? (
                  <>
                    {!isActive && (
                      <Button
                        kind="primary"
                        label={`Use ${m.name}`}
                        onClick={() => api.selectModel(m.id).then(onChanged, (e) => onError(m.id, String(e)))}
                      >
                        Use
                      </Button>
                    )}
                    {!m.bundled && (
                      <Button
                        kind="danger"
                        label={`Delete ${m.name}`}
                        onClick={() => api.deleteModel(m.id).then(onChanged, (e) => onError(m.id, String(e)))}
                      >
                        Delete
                      </Button>
                    )}
                  </>
                ) : (
                  <Button kind={m.recommended ? "primary" : "secondary"} label={`Download ${m.name}`} onClick={() => download(m.id)}>
                    Download
                  </Button>
                )}
              </div>
            </div>
            {m.downloading && (
              <div className="mt-3">
                <div
                  className="h-2 overflow-hidden rounded-full bg-black/10 dark:bg-white/10"
                  role="progressbar"
                  aria-label={`Downloading ${m.name}`}
                  aria-valuenow={pct}
                  aria-valuemin={0}
                  aria-valuemax={100}
                >
                  <div className="h-full bg-nib transition-[width]" style={{ width: `${pct}%` }} />
                </div>
                <p className="mt-1 text-xs text-black/50 dark:text-white/50">
                  {p ? `${formatBytes(p.downloaded)} of ${formatBytes(p.total)}` : "Starting…"} — checked with SHA-256 when done
                </p>
              </div>
            )}
            {errors[m.id] && <p className="mt-2 text-sm text-red-700 dark:text-red-300">{errors[m.id]}</p>}
          </li>
        );
      })}
    </ul>
  );
}

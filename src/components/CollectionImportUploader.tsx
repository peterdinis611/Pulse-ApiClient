import {
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
  type DragEvent,
} from "react";
import { createPortal } from "react-dom";
import {
  CheckCircle2,
  FileJson,
  FileUp,
  FolderOpen,
  LoaderCircle,
  X,
  XCircle,
} from "lucide-react";
import {
  inspectCollectionImport,
  type CollectionImportInspection,
} from "@/lib/collection-io";
import { toast } from "@/lib/toast";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

const FORMATS = ["Pulse", "Postman", "Bruno", "Insomnia", "HAR", "OpenAPI"] as const;

type Phase = "idle" | "dragging" | "reading" | "importing" | "success" | "error";

type CollectionImportUploaderProps = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  importCollections: (raw: string) => void | Promise<void>;
  /** Prefer HAR accept list when opened from “Import HAR…”. */
  preferHar?: boolean;
};

export function CollectionImportUploader({
  open,
  onOpenChange,
  importCollections,
  preferHar = false,
}: CollectionImportUploaderProps) {
  const titleId = useId();
  const inputRef = useRef<HTMLInputElement>(null);
  const [phase, setPhase] = useState<Phase>("idle");
  const [fileName, setFileName] = useState<string | null>(null);
  const [inspection, setInspection] = useState<CollectionImportInspection | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const dragDepth = useRef(0);

  const reset = useCallback(() => {
    setPhase("idle");
    setFileName(null);
    setInspection(null);
    setErrorMessage(null);
    dragDepth.current = 0;
    if (inputRef.current) inputRef.current.value = "";
  }, []);

  useEffect(() => {
    if (!open) {
      reset();
      return;
    }
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && phase !== "reading" && phase !== "importing") {
        onOpenChange(false);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onOpenChange, phase, reset]);

  const processFile = async (file: File) => {
    setFileName(file.name);
    setPhase("reading");
    setErrorMessage(null);
    setInspection(null);
    try {
      const raw = await file.text();
      const next = inspectCollectionImport(raw);
      setInspection(next);
      if (next.format === "unknown") {
        setPhase("error");
        setErrorMessage("Unrecognized file. Use Pulse, Postman, Bruno, Insomnia, HAR, or OpenAPI.");
        return;
      }

      setPhase("importing");
      // Brief beat so the scan animation reads before a fast import snaps shut.
      await new Promise((resolve) => window.setTimeout(resolve, 420));
      await importCollections(raw);
      setPhase("success");

      const detailParts = [next.label];
      if (next.collectionCount > 0) {
        detailParts.push(
          next.collectionCount === 1 ? "1 collection" : `${next.collectionCount} collections`,
        );
      }
      if (next.requestCount > 0) {
        detailParts.push(
          next.requestCount === 1 ? "1 request" : `${next.requestCount} requests`,
        );
      }
      toast.success("Imported", `${detailParts.join(" · ")} · ${file.name}`);
      window.setTimeout(() => onOpenChange(false), 900);
    } catch (error) {
      setPhase("error");
      setErrorMessage(error instanceof Error ? error.message : "Could not read that file.");
      toast.error(
        "Import failed",
        error instanceof Error ? error.message : "Could not read that file.",
      );
    }
  };

  const onDragEnter = (event: DragEvent) => {
    event.preventDefault();
    event.stopPropagation();
    dragDepth.current += 1;
    if (phase === "idle" || phase === "error" || phase === "success") {
      setPhase("dragging");
    }
  };

  const onDragLeave = (event: DragEvent) => {
    event.preventDefault();
    event.stopPropagation();
    dragDepth.current = Math.max(0, dragDepth.current - 1);
    if (dragDepth.current === 0 && phase === "dragging") {
      setPhase("idle");
    }
  };

  const onDragOver = (event: DragEvent) => {
    event.preventDefault();
    event.stopPropagation();
  };

  const onDrop = (event: DragEvent) => {
    event.preventDefault();
    event.stopPropagation();
    dragDepth.current = 0;
    const file = event.dataTransfer.files?.[0];
    if (file) void processFile(file);
    else setPhase("idle");
  };

  if (!open) return null;

  const busy = phase === "reading" || phase === "importing";
  const accept = preferHar
    ? ".har,application/json,.json"
    : "application/json,.json,.yaml,.yml,.har";

  return createPortal(
    <div className="fixed inset-0 z-[80] flex items-center justify-center px-4 py-8">
      <button
        type="button"
        className="collection-uploader-backdrop absolute inset-0 bg-background/75 backdrop-blur-[3px]"
        aria-label="Close import"
        disabled={busy}
        onClick={() => {
          if (!busy) onOpenChange(false);
        }}
      />

      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        className="collection-uploader-panel relative z-[81] w-full max-w-lg overflow-hidden rounded-2xl border border-border/80 bg-card shadow-2xl"
      >
        <div className="flex items-start justify-between gap-3 border-b border-border/60 px-5 py-4">
          <div>
            <p className="text-[10px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
              Transfer
            </p>
            <h2 id={titleId} className="mt-1 text-heading">
              {preferHar ? "Import HAR" : "Import collections"}
            </h2>
          </div>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="size-8 shrink-0"
            disabled={busy}
            onClick={() => onOpenChange(false)}
            aria-label="Close"
          >
            <X className="size-4" />
          </Button>
        </div>

        <div className="space-y-4 p-5">
          <div
            className={cn(
              "collection-uploader-drop relative overflow-hidden rounded-xl border-2 border-dashed px-4 py-10 text-center transition-[border-color,background,transform] duration-300",
              phase === "dragging" && "collection-uploader-drop--hot scale-[1.01]",
              phase === "reading" || phase === "importing"
                ? "border-primary/50 bg-primary/[0.04]"
                : phase === "success"
                  ? "border-success/45 bg-success/[0.06]"
                  : phase === "error"
                    ? "border-destructive/45 bg-destructive/[0.05]"
                    : "border-border/80 bg-muted/20 hover:border-primary/40 hover:bg-primary/[0.03]",
            )}
            onDragEnter={onDragEnter}
            onDragLeave={onDragLeave}
            onDragOver={onDragOver}
            onDrop={onDrop}
          >
            {(phase === "reading" || phase === "importing") && (
              <span className="collection-uploader-scan" aria-hidden />
            )}
            {phase === "dragging" && <span className="collection-uploader-orbit" aria-hidden />}

            <div className="relative z-[1] flex flex-col items-center gap-3">
              <DropIcon phase={phase} />
              <div className="space-y-1">
                <p className="text-body font-medium text-foreground">
                  {phase === "dragging"
                    ? "Drop to import"
                    : phase === "reading"
                      ? "Reading file…"
                      : phase === "importing"
                        ? "Merging into workspace…"
                        : phase === "success"
                          ? "Imported"
                          : phase === "error"
                            ? "Import failed"
                            : "Drop a collection file here"}
                </p>
                <p className="text-[12px] text-muted-foreground">
                  {fileName
                    ? fileName
                    : preferHar
                      ? "HAR from DevTools, Charles, or a proxy"
                      : "or click to browse · auto-detects format"}
                </p>
              </div>

              {phase === "idle" || phase === "dragging" || phase === "error" ? (
                <Button
                  type="button"
                  size="sm"
                  className="mt-1"
                  onClick={() => inputRef.current?.click()}
                >
                  <FolderOpen className="size-3.5" />
                  Choose file
                </Button>
              ) : null}
            </div>
          </div>

          <div className="flex flex-wrap gap-1.5" aria-label="Supported formats">
            {FORMATS.map((format, index) => {
              const active =
                inspection &&
                (inspection.label.toLowerCase().includes(format.toLowerCase()) ||
                  (format === "Pulse" && inspection.format.startsWith("pulse")));
              return (
                <span
                  key={format}
                  className={cn(
                    "collection-uploader-chip inline-flex items-center rounded-md border px-2 py-0.5 font-mono text-[10px] uppercase tracking-wide",
                    active
                      ? "border-primary/40 bg-primary/15 text-primary"
                      : "border-border/70 bg-muted/40 text-muted-foreground",
                  )}
                  style={{ animationDelay: `${80 + index * 45}ms` }}
                >
                  {format}
                </span>
              );
            })}
          </div>

          {(inspection || errorMessage) && (
            <div
              className={cn(
                "collection-uploader-status rounded-lg border px-3 py-2.5 text-[12px]",
                phase === "error"
                  ? "border-destructive/30 bg-destructive/10 text-destructive"
                  : phase === "success"
                    ? "border-success/30 bg-success/10 text-success"
                    : "border-border/70 bg-muted/30 text-muted-foreground",
              )}
            >
              {errorMessage ? (
                <p>{errorMessage}</p>
              ) : inspection ? (
                <p className="flex flex-wrap items-center gap-x-2 gap-y-1">
                  <span className="font-medium text-foreground">{inspection.label}</span>
                  {inspection.collectionCount > 0 && (
                    <span>
                      {inspection.collectionCount} collection
                      {inspection.collectionCount === 1 ? "" : "s"}
                    </span>
                  )}
                  {inspection.requestCount > 0 && (
                    <span>
                      {inspection.requestCount} request
                      {inspection.requestCount === 1 ? "" : "s"}
                    </span>
                  )}
                </p>
              ) : null}
            </div>
          )}
        </div>

        <input
          ref={inputRef}
          type="file"
          accept={accept}
          hidden
          onChange={(event) => {
            const file = event.target.files?.[0];
            if (file) void processFile(file);
          }}
        />
      </div>
    </div>,
    document.body,
  );
}

function DropIcon({ phase }: { phase: Phase }) {
  const wrap = "flex size-14 items-center justify-center rounded-2xl border";
  if (phase === "reading" || phase === "importing") {
    return (
      <span className={cn(wrap, "border-primary/30 bg-primary/10 text-primary")}>
        <LoaderCircle className="size-6 animate-spin" />
      </span>
    );
  }
  if (phase === "success") {
    return (
      <span className={cn(wrap, "collection-uploader-pop border-success/35 bg-success/15 text-success")}>
        <CheckCircle2 className="size-6" />
      </span>
    );
  }
  if (phase === "error") {
    return (
      <span className={cn(wrap, "border-destructive/35 bg-destructive/10 text-destructive")}>
        <XCircle className="size-6" />
      </span>
    );
  }
  if (phase === "dragging") {
    return (
      <span className={cn(wrap, "collection-uploader-bob border-primary/40 bg-primary/15 text-primary")}>
        <FileUp className="size-6" />
      </span>
    );
  }
  return (
    <span className={cn(wrap, "border-border/80 bg-background/60 text-muted-foreground")}>
      <FileJson className="size-6" />
    </span>
  );
}

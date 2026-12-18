import { useState } from "react";
import { Download, FileUp, FileJson, Upload } from "lucide-react";
import { summarizeWorkspaceExport, workspaceExportFilename } from "@/lib/collection-io";
import { downloadJson } from "@/lib/download";
import { toast } from "@/lib/toast";
import { Button } from "@/components/ui/button";
import { CollectionImportUploader } from "@/components/CollectionImportUploader";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { TooltipIconButton, TooltipWrap } from "@/components/TooltipIconButton";
import { cn } from "@/lib/utils";

type ExplorerTransferMenuProps = {
  collectionCount: number;
  requestCount: number;
  exportCollections: () => string;
  importCollections: (raw: string) => void | Promise<void>;
  onOpenApiExplorer?: () => void;
  className?: string;
};

export function ExplorerTransferMenu({
  collectionCount,
  requestCount,
  exportCollections,
  importCollections,
  onOpenApiExplorer,
  className,
}: ExplorerTransferMenuProps) {
  const [uploaderOpen, setUploaderOpen] = useState(false);
  const [preferHar, setPreferHar] = useState(false);
  const hasCollections = collectionCount > 0;
  const exportSummary = summarizeWorkspaceExport(collectionCount, requestCount);

  const openUploader = (har = false) => {
    setPreferHar(har);
    setUploaderOpen(true);
  };

  const handleExportAll = () => {
    if (!hasCollections) {
      toast.info("Nothing to export", "Create or import a collection first.");
      return;
    }
    const filename = workspaceExportFilename();
    downloadJson(exportCollections(), filename);
    toast.success("Exported all collections", `${exportSummary} → ${filename}`);
  };

  return (
    <div className={cn("flex items-center gap-0.5", className)} data-tour="openapi-import">
      <TooltipIconButton
        variant="ghost"
        size="icon"
        className="size-7 text-muted-foreground hover:text-foreground"
        label="Import collection (Pulse, Postman, Bruno, Insomnia, HAR, OpenAPI)"
        onClick={() => openUploader(false)}
      >
        <Upload className="size-3.5" />
      </TooltipIconButton>

      <DropdownMenu>
        <TooltipWrap label={hasCollections ? `Export all · ${exportSummary}` : "Export all"}>
          <DropdownMenuTrigger asChild>
            <Button
              type="button"
              variant="ghost"
              size="icon"
              className="size-7 text-muted-foreground hover:text-foreground"
              aria-label="Export collections"
            >
              <Download className="size-3.5" />
            </Button>
          </DropdownMenuTrigger>
        </TooltipWrap>
        <DropdownMenuContent align="end" className="w-64">
          <DropdownMenuLabel className="font-normal text-muted-foreground">
            Workspace export
          </DropdownMenuLabel>
          <DropdownMenuItem disabled={!hasCollections} onClick={handleExportAll}>
            <Download className="size-3.5" />
            <span className="flex min-w-0 flex-col items-start gap-0.5">
              <span>Export all collections</span>
              <span className="text-[11px] font-normal text-muted-foreground">
                {hasCollections ? `${exportSummary} · Pulse JSON` : "No collections yet"}
              </span>
            </span>
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem onClick={() => openUploader(false)}>
            <FileUp className="size-3.5" />
            <span className="flex min-w-0 flex-col items-start gap-0.5">
              <span>Import file…</span>
              <span className="text-[11px] font-normal text-muted-foreground">
                Drag & drop · auto-detects format
              </span>
            </span>
          </DropdownMenuItem>
          <DropdownMenuItem onClick={() => openUploader(true)}>
            <FileJson className="size-3.5" />
            <span className="flex min-w-0 flex-col items-start gap-0.5">
              <span>Import HAR…</span>
              <span className="text-[11px] font-normal text-muted-foreground">
                Browser / proxy capture → requests
              </span>
            </span>
          </DropdownMenuItem>
          {onOpenApiExplorer && (
            <DropdownMenuItem onClick={onOpenApiExplorer}>
              <FileUp className="size-3.5" />
              <span className="flex min-w-0 flex-col items-start gap-0.5">
                <span>OpenAPI explorer…</span>
                <span className="text-[11px] font-normal text-muted-foreground">
                  Browse operations, open as YAML requests
                </span>
              </span>
            </DropdownMenuItem>
          )}
        </DropdownMenuContent>
      </DropdownMenu>

      <CollectionImportUploader
        open={uploaderOpen}
        onOpenChange={setUploaderOpen}
        importCollections={importCollections}
        preferHar={preferHar}
      />
    </div>
  );
}

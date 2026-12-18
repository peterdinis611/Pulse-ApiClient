import { useMemo } from "react";
import { Cable, FlaskConical } from "lucide-react";
import { useApp } from "@/machines";
import { buildGrpcUrl, parseGrpcTarget } from "@/lib/protocol";
import { Badge } from "@/components/ui/badge";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

/**
 * Experimental gRPC foundation. Edits the request URL as `grpc://host/Service/Method`;
 * protobuf reflection and unary/streaming calls are not implemented yet.
 */
export function GrpcPanel() {
  const { request, updateRequest } = useApp();
  const target = useMemo(() => parseGrpcTarget(request.url), [request.url]);

  const patchTarget = (patch: Partial<typeof target>) => {
    const next = { ...target, ...patch };
    updateRequest({ url: buildGrpcUrl(next.host, next.service, next.method) });
  };

  return (
    <section className="flex h-full min-h-0 flex-col bg-surface-1/30" data-testid="grpc-panel">
      <div className="ui-panel-header flex-wrap gap-2">
        <div className="flex min-w-0 flex-1 items-center gap-2">
          <Cable className="size-3.5 text-muted-foreground" strokeWidth={1.5} />
          <span className="text-caption">gRPC</span>
          <Badge variant="outline" className="gap-1 font-mono text-[11px]">
            <FlaskConical className="size-3" strokeWidth={1.5} />
            experimental
          </Badge>
        </div>
      </div>

      <div className="min-h-0 flex-1 space-y-4 overflow-auto p-4">
        <div className="grid gap-3 md:grid-cols-[minmax(0,2fr)_minmax(0,2fr)_minmax(0,1.4fr)]">
          <div className="space-y-1.5">
            <Label htmlFor="grpc-host" className="text-caption">
              Host
            </Label>
            <Input
              id="grpc-host"
              className="font-mono text-[13px]"
              placeholder="localhost:50051"
              value={target.host}
              onChange={(event) => patchTarget({ host: event.target.value })}
            />
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="grpc-service" className="text-caption">
              Service
            </Label>
            <Input
              id="grpc-service"
              className="font-mono text-[13px]"
              placeholder="helloworld.Greeter"
              value={target.service}
              onChange={(event) => patchTarget({ service: event.target.value })}
            />
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="grpc-method" className="text-caption">
              Method
            </Label>
            <Input
              id="grpc-method"
              className="font-mono text-[13px]"
              placeholder="SayHello"
              value={target.method}
              onChange={(event) => patchTarget({ method: event.target.value })}
            />
          </div>
        </div>

        <p className="max-w-prose text-body text-muted-foreground">
          gRPC support is a stub for now: Pulse stores the target above on the request, but Send is
          disabled. Full protobuf reflection (service discovery, message editing, unary and
          streaming calls) is coming — HTTP, WebSocket, and SSE are unaffected.
        </p>
      </div>
    </section>
  );
}

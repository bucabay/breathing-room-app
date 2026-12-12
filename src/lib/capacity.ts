export interface CapacityAlert {
  kind: "disk" | "swap";
  severity: "warning" | "critical";
  title: string;
  body: string;
  action: "cleanup" | "restart";
  thresholdBytes: number;
  totalBytes?: number | null;
  availableBytes?: number | null;
  swapUsedBytes?: number | null;
  swapFileBytes?: number | null;
  swapFiles: number;
}

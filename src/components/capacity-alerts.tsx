import { AlertTriangle, ChevronRight, HardDrive, RotateCcw, X } from "lucide-react";
import type { CapacityAlert } from "@/lib/capacity";

/**
 * In-app companion to the system notification and menu-bar overlay. The disk
 * alert offers cleanup; the swap alert explains the supported restart remedy.
 * Dismissals are session-local and do not hide a later, more severe alert.
 */
export function CapacityAlertBanners({ alerts, onOpenSpace, onDismiss }: {
  alerts: CapacityAlert[];
  onOpenSpace: () => void;
  onDismiss: (kind: CapacityAlert["kind"]) => void;
}) {
  if (!alerts.length) return null;
  return <section className="capacity-alert-stack" aria-label="Storage alerts">
    {alerts.map(alert => <section className={`capacity-alert ${alert.severity}`} role="alert" key={alert.kind}>
      <span className="capacity-alert-icon">
        {alert.kind === "swap" ? <RotateCcw size={23} aria-hidden="true" /> : <AlertTriangle size={23} aria-hidden="true" />}
      </span>
      <div className="capacity-alert-copy">
        <strong>{alert.title}</strong>
        <p>{alert.body}</p>
      </div>
      <button type="button" className="text-button capacity-alert-action" onClick={onOpenSpace}>
        <HardDrive size={15} aria-hidden="true" />{alert.action === "restart" ? "How to fix" : "Find space"}<ChevronRight size={15} aria-hidden="true" />
      </button>
      <button type="button" className="icon-button" aria-label={`Dismiss ${alert.title}`} onClick={() => onDismiss(alert.kind)}><X size={16} /></button>
    </section>)}
  </section>;
}

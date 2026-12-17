import { useState } from "react";
import { Trash2 } from "lucide-react";
import { useApp } from "../store/AppContext";
import { ConfirmDialog } from "../components/ui/Dialog";

/** Shared "delete with optional confirmation" behaviour for the panel and the details page. */
export function useDeleteCredential() {
  const { deleteCredential, settings, credentials } = useApp();
  const [pending, setPending] = useState<string | null>(null);
  const target = credentials.find((c) => c.id === pending);

  const requestDelete = (id: string) => {
    if (settings.confirmDelete) setPending(id);
    else deleteCredential(id);
  };

  const dialog = (
    <ConfirmDialog
      open={!!target}
      title="Delete this item?"
      description={
        target
          ? `"${target.name}" will be removed from ${target.favorite ? "your favorites and " : ""}the vault. You can undo this action right after.`
          : undefined
      }
      confirmLabel="Delete"
      icon={Trash2}
      onClose={() => setPending(null)}
      onConfirm={() => {
        if (target) deleteCredential(target.id);
        setPending(null);
      }}
    />
  );

  return { requestDelete, dialog };
}
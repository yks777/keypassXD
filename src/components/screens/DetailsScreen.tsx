import { ArrowLeft, SearchX } from "lucide-react";
import { useApp } from "../../store/AppContext";
import { Button } from "../ui/Button";
import { EmptyState } from "../ui/EmptyState";
import { CredentialDetails } from "../credentials/CredentialDetails";
import { useDeleteCredential } from "../../hooks/useDeleteCredential";

export function DetailsScreen() {
  const { selected, backFromDetails, navigate } = useApp();
  const { requestDelete, dialog } = useDeleteCredential();

  if (!selected) {
    return (
      <div className="flex min-h-full flex-1 flex-col">
        <div className="px-[var(--pad-x)] pt-5">
          <Button variant="ghost" size="sm" leading={<ArrowLeft size={14} />} onClick={() => navigate("items")}>
            Back to items
          </Button>
        </div>
        <div className="flex flex-1 items-center justify-center px-[var(--pad-x)] py-10">
          <EmptyState
            icon={SearchX}
            title="No item selected"
            description="Choose an item from the list to view its full details."
            action={
              <Button size="sm" variant="primary" onClick={() => navigate("items")}>
                Browse items
              </Button>
            }
          />
        </div>
      </div>
    );
  }

  return (
    <div className="mx-auto flex w-full max-w-[960px] flex-1 flex-col px-[var(--pad-x)] py-5">
      <Button variant="ghost" size="sm" leading={<ArrowLeft size={14} />} onClick={backFromDetails} className="self-start">
        Back
      </Button>
      <div className="mt-3 flex-1 overflow-hidden rounded-xl border border-border bg-surface">
        <CredentialDetails
          credential={selected}
          onExpand={() => {}}
          onDelete={() => requestDelete(selected.id)}
          onClose={() => backFromDetails()}
          hideExpand
        />
      </div>
      {dialog}
    </div>
  );
}
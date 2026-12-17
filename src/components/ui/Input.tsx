import { useId, type InputHTMLAttributes, type ReactNode, type TextareaHTMLAttributes } from "react";
import { cn } from "../../lib/utils";

export const FIELD_LABEL = "text-[var(--text-xs)] font-medium text-secondary";

export interface InputProps extends InputHTMLAttributes<HTMLInputElement> {
  label?: string;
  hint?: string;
  error?: string;
  leading?: ReactNode;
  trailing?: ReactNode;
  mono?: boolean;
  sm?: boolean;
}

export const INPUT_BASE =
  "w-full rounded-lg border border-border bg-surface text-[var(--text-sm)] text-primary placeholder:text-muted transition-colors duration-150 hover:border-border-strong focus:border-border-strong focus:bg-elevated focus:outline-none disabled:opacity-40";

export function Input({ label, hint, error, leading, trailing, mono, sm, className, id, ...rest }: InputProps) {
  const autoId = useId();
  const inputId = id ?? autoId;
  const element = (
    <div className="relative flex items-center">
      {leading && (
        <span className="pointer-events-none absolute left-3 flex items-center text-muted">{leading}</span>
      )}
      <input
        id={inputId}
        className={cn(
          INPUT_BASE,
          sm ? "h-[var(--h-btn)] text-[var(--text-xs)]" : "h-[var(--h-input)]",
          "px-3",
          leading && "pl-[34px]",
          trailing && "pr-11",
          mono && "font-mono text-[var(--text-sm)]",
          error && "border-danger hover:border-danger focus:border-danger",
          className,
        )}
        {...rest}
      />
      {trailing && (
        <span className="absolute right-[5px] flex items-center gap-0.5">{trailing}</span>
      )}
    </div>
  );
  if (!label && !hint && !error) return element;
  return (
    <div className="flex flex-col gap-1.5">
      {label && (
        <label htmlFor={inputId} className={FIELD_LABEL}>
          {label}
        </label>
      )}
      {element}
      {error ? (
        <span className="text-[var(--text-xs)] text-danger">{error}</span>
      ) : hint ? (
        <span className="text-[var(--text-xs)] text-muted">{hint}</span>
      ) : null}
    </div>
  );
}

export interface TextareaProps extends TextareaHTMLAttributes<HTMLTextAreaElement> {
  label?: string;
  hint?: string;
  mono?: boolean;
}

export function Textarea({ label, hint, mono, className, id, ...rest }: TextareaProps) {
  const autoId = useId();
  const inputId = id ?? autoId;
  return (
    <div className="flex flex-col gap-1.5">
      {label && (
        <label htmlFor={inputId} className={FIELD_LABEL}>
          {label}
        </label>
      )}
      <textarea
        id={inputId}
        className={cn(
          INPUT_BASE,
          "min-h-[88px] resize-y px-3 py-2.5 leading-[var(--leading-normal)]",
          mono && "font-mono text-[var(--text-sm)]",
          className,
        )}
        {...rest}
      />
      {hint && <span className="text-[var(--text-xs)] text-muted">{hint}</span>}
    </div>
  );
}
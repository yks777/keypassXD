import { useState, type ReactNode } from "react";
import { Eye, EyeOff } from "lucide-react";
import { Input, type InputProps } from "./Input";
import { Tooltip } from "./Tooltip";
import { StrengthMeter } from "./StrengthMeter";
import { strengthOf } from "../../lib/password";

export interface PasswordInputProps extends Omit<InputProps, "trailing" | "type" | "value" | "onChange"> {
  value: string;
  onValueChange: (value: string) => void;
  showStrength?: boolean;
  trailing?: ReactNode;
  defaultVisible?: boolean;
}

export function PasswordInput({
  value,
  onValueChange,
  showStrength,
  trailing,
  defaultVisible = false,
  ...rest
}: PasswordInputProps) {
  const [visible, setVisible] = useState(defaultVisible);
  return (
    <div>
      <Input
        type={visible ? "text" : "password"}
        value={value}
        onChange={(e) => onValueChange(e.target.value)}
        autoComplete="new-password"
        spellCheck={false}
        mono
        trailing={
          <>
            {trailing}
            <Tooltip content={visible ? "Hide password" : "Reveal password"} side="bottom">
              <button
                type="button"
                tabIndex={-1}
                aria-label={visible ? "Hide password" : "Reveal password"}
                onClick={() => setVisible((v) => !v)}
                className="inline-flex h-[var(--h-icon-sm)] w-[var(--h-icon-sm)] items-center justify-center rounded-md text-muted transition-colors hover:bg-hover hover:text-primary"
              >
                {visible ? <EyeOff size={14} /> : <Eye size={14} />}
              </button>
            </Tooltip>
          </>
        }
        {...rest}
      />
      {showStrength && value && <StrengthMeter compact strength={strengthOf(value)} className="mt-1.5" />}
    </div>
  );
}
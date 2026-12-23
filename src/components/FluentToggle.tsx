import { Check, Loader2, Power } from "lucide-react";

interface FluentToggleProps {
  checked: boolean;
  onChange: (next: boolean) => void;
  disabled?: boolean;
  loading?: boolean;
  small?: boolean;
  large?: boolean;
  hero?: boolean;
  ariaLabel: string;
}

export function FluentToggle({
  checked,
  onChange,
  disabled,
  loading,
  small,
  large,
  hero,
  ariaLabel,
}: FluentToggleProps) {
  const isDisabled = Boolean(disabled || loading);

  if (hero) {
    return (
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-busy={loading ? true : undefined}
        aria-label={ariaLabel}
        disabled={isDisabled}
        className={`ag-hero-toggle${loading ? " loading" : ""}`}
        onClick={(e) => {
          e.stopPropagation();
          if (!isDisabled) onChange(!checked);
        }}
      >
        <span className="ag-hero-thumb">
          {loading ? (
            <Loader2 size={22} strokeWidth={2.6} className="spin" />
          ) : checked ? (
            <Check size={24} strokeWidth={3} />
          ) : (
            <Power size={20} strokeWidth={2.4} />
          )}
        </span>
      </button>
    );
  }

  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-busy={loading ? true : undefined}
      aria-label={ariaLabel}
      disabled={isDisabled}
      className={`toggle${small ? " sm" : ""}${large ? " lg" : ""}`}
      onClick={(e) => {
        e.stopPropagation();
        if (!isDisabled) onChange(!checked);
      }}
    />
  );
}

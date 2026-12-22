type InlineConfirmBarProps = {
  title: string;
  message: string;
  cancelLabel: string;
  confirmLabel: string;
  disabled?: boolean;
  onCancel: () => void;
  onConfirm: () => void;
  className?: string;
  textClassName?: string;
  actionsClassName?: string;
  cancelClassName?: string;
  confirmClassName?: string;
};

function joinClass(...names: Array<string | undefined>): string {
  return names.filter(Boolean).join(" ");
}

export default function InlineConfirmBar({
  title,
  message,
  cancelLabel,
  confirmLabel,
  disabled,
  onCancel,
  onConfirm,
  className,
  textClassName,
  actionsClassName,
  cancelClassName,
  confirmClassName,
}: InlineConfirmBarProps) {
  return (
    <div className={joinClass("inline-confirm", className)} role="alertdialog" aria-label={title}>
      <div className={joinClass("inline-confirm-text", textClassName)}>{message}</div>
      <div className={joinClass("inline-confirm-actions", actionsClassName)}>
        <button
          type="button"
          className={joinClass("inline-confirm-cancel", cancelClassName)}
          onClick={onCancel}
          disabled={disabled}
        >
          {cancelLabel}
        </button>
        <button
          type="button"
          className={joinClass("inline-confirm-action", confirmClassName)}
          onClick={onConfirm}
          disabled={disabled}
        >
          {confirmLabel}
        </button>
      </div>
    </div>
  );
}

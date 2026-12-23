import { useI18n } from "./i18n";
import { useModalFocus } from "./useModalFocus";

type UnsavedCloseDialogProps = {
  title: string;
  onCancel: () => void;
  onDiscard: () => void;
  onSaveAs: () => void;
};

export default function UnsavedCloseDialog({
  title,
  onCancel,
  onDiscard,
  onSaveAs,
}: UnsavedCloseDialogProps) {
  const { t } = useI18n();
  const modalRef = useModalFocus<HTMLElement>(onCancel);

  return (
    <div
      className="file-dialog-backdrop"
      role="presentation"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) {
          onCancel();
        }
      }}
    >
      <section
        ref={modalRef}
        className="file-dialog unsaved-dialog"
        role="alertdialog"
        aria-modal="true"
        aria-label={t("tabs.unsavedTitle", { title })}
        tabIndex={-1}
      >
        <div className="file-dialog-body">
          <div className="unsaved-title">
            {t("tabs.unsavedTitle", { title })}
          </div>
          <div className="file-dialog-actions">
            <button
              type="button"
              className="file-dialog-button"
              data-autofocus="true"
              onClick={onCancel}
            >
              {t("confirm.cancel")}
            </button>
            <button type="button" className="file-dialog-button" onClick={onDiscard}>
              {t("tabs.discard")}
            </button>
            <button
              type="button"
              className="file-dialog-button primary"
              onClick={onSaveAs}
            >
              {t("tabs.saveAs")}
            </button>
          </div>
        </div>
      </section>
    </div>
  );
}

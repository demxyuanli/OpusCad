import { useEffect } from "react";

import HelpPanel from "./HelpPanel";
import { useI18n } from "./i18n";
import { HelpIcon } from "./Icons";
import type { HarnessSnapshot } from "./types";

type HelpDialogProps = {
  harness: HarnessSnapshot | null;
  onClose: () => void;
};

export default function HelpDialog({ harness, onClose }: HelpDialogProps) {
  const { t } = useI18n();

  useEffect(() => {
    const handleKeyDown = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [onClose]);

  return (
    <div
      className="modal-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) {
          onClose();
        }
      }}
    >
      <div
        className="help-modal"
        role="dialog"
        aria-modal="true"
        aria-label={t("help.dialogTitle")}
      >
        <div className="help-modal-head">
          <div className="help-modal-heading">
            <span className="help-modal-icon">
              <HelpIcon size={15} />
            </span>
            <div>
              <div className="provider-modal-title">{t("help.dialogTitle")}</div>
              <div className="provider-modal-sub">{t("help.dialogSub")}</div>
            </div>
          </div>
          <button type="button" className="ghost-button" onClick={onClose}>
            {t("help.close")}
          </button>
        </div>
        <div className="help-modal-body">
          <HelpPanel harness={harness} />
        </div>
      </div>
    </div>
  );
}

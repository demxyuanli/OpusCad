import { useCallback, useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Window } from "@tauri-apps/api/window";

import { CloseIcon, CubeIcon, HelpIcon, MaximizeIcon, MinimizeIcon, RestoreIcon } from "./Icons";
import { useI18n } from "./i18n";

type TitlebarProps = {
  subtitle?: string;
  onOpenHelp: () => void;
};

function currentWindow(): Window | null {
  try {
    return getCurrentWindow();
  } catch {
    return null;
  }
}

function runWindowAction(action: (window: Window) => Promise<unknown>): void {
  const window = currentWindow();
  if (!window) {
    return;
  }
  try {
    action(window).catch(() => undefined);
  } catch {
    // Window actions are unavailable outside the desktop shell.
  }
}

function Titlebar({ subtitle, onOpenHelp }: TitlebarProps) {
  const { t } = useI18n();
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    const window = currentWindow();
    if (!window) {
      return;
    }
    let disposed = false;
    let unlisten: (() => void) | null = null;

    const sync = () => {
      window
        .isMaximized()
        .then((value) => {
          if (!disposed) {
            setMaximized(value);
          }
        })
        .catch(() => undefined);
    };

    sync();
    window
      .onResized(() => sync())
      .then((dispose) => {
        if (disposed) {
          dispose();
        } else {
          unlisten = dispose;
        }
      })
      .catch(() => undefined);

    return () => {
      disposed = true;
      if (unlisten) {
        unlisten();
      }
    };
  }, []);

  const handleMinimize = useCallback(() => {
    runWindowAction((window) => window.minimize());
  }, []);

  const handleToggleMaximize = useCallback(() => {
    runWindowAction((window) => window.toggleMaximize());
  }, []);

  const handleClose = useCallback(() => {
    runWindowAction((window) => window.close());
  }, []);

  return (
    <header className="titlebar" data-tauri-drag-region="deep">
      <div className="titlebar-brand" data-tauri-drag-region="deep">
        <span className="brand-mark">
          <CubeIcon size={15} />
        </span>
        <span className="brand-title">3DExplorer</span>
        {subtitle ? <span className="brand-sub">{subtitle}</span> : null}
      </div>
      <div className="window-controls">
        <button
          type="button"
          className="window-button titlebar-help"
          onClick={onOpenHelp}
          aria-label={t("titlebar.help")}
          title={t("titlebar.help")}
        >
          <HelpIcon size={15} />
        </button>
        <button
          type="button"
          className="window-button"
          onClick={handleMinimize}
          aria-label={t("titlebar.minimize")}
          title={t("titlebar.minimize")}
        >
          <MinimizeIcon size={12} />
        </button>
        <button
          type="button"
          className="window-button"
          onClick={handleToggleMaximize}
          aria-label={maximized ? t("titlebar.restore") : t("titlebar.maximize")}
          title={maximized ? t("titlebar.restore") : t("titlebar.maximize")}
        >
          {maximized ? <RestoreIcon size={12} /> : <MaximizeIcon size={12} />}
        </button>
        <button
          type="button"
          className="window-button close"
          onClick={handleClose}
          aria-label={t("titlebar.close")}
          title={t("titlebar.close")}
        >
          <CloseIcon size={12} />
        </button>
      </div>
    </header>
  );
}

export default Titlebar;

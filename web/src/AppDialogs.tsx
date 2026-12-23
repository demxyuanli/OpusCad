import AppearanceSettings from "./AppearanceSettings";
import type { AppearanceSettings as AppearanceState } from "./appearance";
import HelpDialog from "./HelpDialog";
import ProviderSettings from "./ProviderSettings";
import SessionHistoryDialog from "./SessionHistoryDialog";
import type {
  HarnessSnapshot,
  PublicProviderConfig,
  SessionBackupInfo,
  SessionHistory,
  SessionSearchHit,
} from "./types";

type AppDialogsProps = {
  providerOpen: boolean;
  provider: PublicProviderConfig | null;
  onCloseProvider: () => void;
  onProviderSaved: (saved: PublicProviderConfig) => void;
  appearanceOpen: boolean;
  appearance: AppearanceState;
  onCloseAppearance: () => void;
  onAppearanceSave: (next: AppearanceState) => void;
  onAppearancePreview: (next: AppearanceState | null) => void;
  helpOpen: boolean;
  harness: HarnessSnapshot | null;
  onCloseHelp: () => void;
  historyOpen: boolean;
  sessionHistory: SessionHistory | null;
  historyBusy: boolean;
  historySearchQuery: string;
  historySearchResults: SessionSearchHit[];
  historySearchBusy: boolean;
  onSearchHistory: (query: string) => void;
  backups: SessionBackupInfo[];
  errorText?: string;
  notice?: string;
  onBackupHistory: () => void;
  onRestoreBackup: (file: string) => void;
  onDeleteBackup: (file: string) => void;
  sending: boolean;
  onCloseHistory: () => void;
  onLoadHistory: () => void;
  onArchiveHistory: () => void;
  onRestoreHistory: (id: string) => void;
  onDeleteHistory: (id: string) => void;
  onDeleteActiveHistory: () => void;
  onClearHistory: () => void;
};

export default function AppDialogs({
  providerOpen,
  provider,
  onCloseProvider,
  onProviderSaved,
  appearanceOpen,
  appearance,
  onCloseAppearance,
  onAppearanceSave,
  onAppearancePreview,
  helpOpen,
  harness,
  onCloseHelp,
  historyOpen,
  sessionHistory,
  historyBusy,
  historySearchQuery,
  historySearchResults,
  historySearchBusy,
  onSearchHistory,
  backups,
  errorText,
  notice,
  onBackupHistory,
  onRestoreBackup,
  onDeleteBackup,
  sending,
  onCloseHistory,
  onLoadHistory,
  onArchiveHistory,
  onRestoreHistory,
  onDeleteHistory,
  onDeleteActiveHistory,
  onClearHistory,
}: AppDialogsProps) {
  return (
    <>
      {providerOpen ? (
        <ProviderSettings
          config={provider}
          onClose={onCloseProvider}
          onSaved={onProviderSaved}
        />
      ) : null}
      {appearanceOpen ? (
        <AppearanceSettings
          settings={appearance}
          onClose={onCloseAppearance}
          onSave={onAppearanceSave}
          onPreview={onAppearancePreview}
        />
      ) : null}
      {helpOpen ? <HelpDialog harness={harness} onClose={onCloseHelp} /> : null}
      {historyOpen ? (
        <SessionHistoryDialog
          history={sessionHistory}
          busy={historyBusy}
          searchQuery={historySearchQuery}
          searchResults={historySearchResults}
          searchBusy={historySearchBusy}
          onSearch={onSearchHistory}
          backups={backups}
          onBackup={onBackupHistory}
          onRestoreBackup={onRestoreBackup}
          onDeleteBackup={onDeleteBackup}
          sending={sending}
          errorText={errorText}
          notice={notice}
          onClose={onCloseHistory}
          onRefresh={onLoadHistory}
          onArchive={onArchiveHistory}
          onRestore={onRestoreHistory}
          onDelete={onDeleteHistory}
          onDeleteActive={onDeleteActiveHistory}
          onClear={onClearHistory}
        />
      ) : null}
    </>
  );
}

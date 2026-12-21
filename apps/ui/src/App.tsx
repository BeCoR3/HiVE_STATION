import { AlertTriangle, CheckCircle2, X } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { isTauriDesktop, stationApi } from './api/station';
import { FirstRunWizard } from './components/FirstRunWizard';
import {
  loadProfileCosmetics,
  ProfileStudioModal,
  saveProfileCosmetics,
  type ProfileCosmetics,
} from './components/ProfileStudioModal';
import { Sidebar } from './components/Sidebar';
import { TitleBar } from './components/TitleBar';
import type { Lang } from './i18n/strings';
import { t } from './i18n/strings';
import { CommunityPage } from './pages/CommunityPage';
import { LibraryPage } from './pages/LibraryPage';
import { ModsPage } from './pages/ModsPage';
import { MultiplayerPage } from './pages/MultiplayerPage';
import { SettingsPage } from './pages/SettingsPage';
import type {
  AppSettings,
  BootstrapState,
  NavSection,
  ThemeAccent,
  ThemeStyle,
} from './types/station';

export function App() {
  const [state, setState] = useState<BootstrapState | null>(null);
  const [nav, setNav] = useState<NavSection>('library');
  const [profileOpen, setProfileOpen] = useState(false);
  const [wizardOpen, setWizardOpen] = useState(false);
  const [windowFocused, setWindowFocused] = useState(true);
  const [gameRunning, setGameRunning] = useState(false);
  const [profile, setProfile] = useState<ProfileCosmetics>(() => loadProfileCosmetics());
  const [dismissedMigrationTs, setDismissedMigrationTs] = useState<number>(() => {
    try {
      const raw = localStorage.getItem('hive-station-dismissed-migration');
      return raw ? Number(raw) : 0;
    } catch {
      return 0;
    }
  });

  const refresh = useCallback(async () => {
    const next = await stationApi.getBootstrapState();
    setState(next);
  }, []);

  useEffect(() => {
    refresh().catch(() => {});
  }, [refresh]);

  useEffect(() => {
    function onKeyDown(e: KeyboardEvent) {
      if (e.ctrlKey && !e.altKey) {
        if (e.key === '1') setNav('library');
        else if (e.key === '2') setNav('multiplayer');
        else if (e.key === '3') setNav('community');
        else if (e.key === '4') setNav('mods');
        else if (e.key === '5') setNav('settings');
      } else if (e.key === 'F5') {
        e.preventDefault();
        refresh().catch(() => {});
      }
    }
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [refresh]);

  const themeStyle: ThemeStyle = state?.settings.themeStyle ?? 'cyber-hive';
  const themeAccent: ThemeAccent = state?.settings.themeAccent ?? 'gold';

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', themeStyle);
    document.documentElement.setAttribute('data-accent', themeAccent);
  }, [themeStyle, themeAccent]);

  // Pause all CSS/SVG animations and heavy blur automatically when unfocused, minimized, or playing
  useEffect(() => {
    const onFocus = () => setWindowFocused(true);
    const onBlur = () => setWindowFocused(false);
    const onVis = () => setWindowFocused(!document.hidden);
    window.addEventListener('focus', onFocus);
    window.addEventListener('blur', onBlur);
    document.addEventListener('visibilitychange', onVis);
    return () => {
      window.removeEventListener('focus', onFocus);
      window.removeEventListener('blur', onBlur);
      document.removeEventListener('visibilitychange', onVis);
    };
  }, []);

  useEffect(() => {
    const idle = !windowFocused || gameRunning;
    document.documentElement.setAttribute('data-perf-idle', idle ? 'true' : 'false');
  }, [windowFocused, gameRunning]);

  const lang: Lang = state?.settings.language === 'en' ? 'en' : 'pt-BR';
  const copy = t(lang);

  function handleSettingsUpdated(settings: AppSettings) {
    setState((prev) => (prev ? { ...prev, settings } : prev));
  }

  async function quickUpdateTheme(partial: Partial<AppSettings>) {
    if (!state) return;
    const optimistic = { ...state.settings, ...partial };
    handleSettingsUpdated(optimistic);
    try {
      const saved = await stationApi.saveSettings(optimistic);
      handleSettingsUpdated(saved);
    } catch {
      /* keep optimistic in web preview */
    }
  }

  function handleProfileChange(next: ProfileCosmetics) {
    setProfile(next);
    saveProfileCosmetics(next);
  }

  function dismissMigrationBanner(ts: number) {
    setDismissedMigrationTs(ts);
    try {
      localStorage.setItem('hive-station-dismissed-migration', String(ts));
    } catch {
      /* ignore storage errors */
    }
  }

  if (!state) {
    return (
      <div className="flex h-full items-center justify-center bg-[#060912] text-sm font-semibold text-amber-300">
        HiVE Station…
      </div>
    );
  }

  const mig = state.lastMigration;
  const hasMigrationActivity =
    !!mig &&
    (mig.selfInstalled ||
      mig.configMigrated ||
      mig.savesCopiedToVault > 0 ||
      mig.savesCopiedToPorts > 0 ||
      mig.sdksMigrated > 0 ||
      mig.settingsIniMigrated > 0 ||
      mig.legacyDirsCleaned.length > 0 ||
      mig.cleanupSkippedForSafety ||
      mig.errors.length > 0);
  const showMigrationBanner =
    hasMigrationActivity && mig !== null && mig.ranAtUnix !== dismissedMigrationTs;

  return (
    <div className="station-backdrop flex h-full w-full flex-col overflow-hidden text-slate-100">
      <TitleBar
        themeStyle={themeStyle}
        themeAccent={themeAccent}
        onChangeTheme={(style) => quickUpdateTheme({ themeStyle: style })}
        onChangeAccent={(accent) => quickUpdateTheme({ themeAccent: accent })}
      />

      <div className="relative z-10 flex min-h-0 flex-1 overflow-hidden">
        <Sidebar
          active={nav}
          onSelect={setNav}
          lang={lang}
          profile={profile}
          onOpenProfile={() => setProfileOpen(true)}
        />

        <main className="flex min-w-0 flex-1 flex-col overflow-hidden">
          {!isTauriDesktop() && (
            <div className="border-b border-amber-500/30 bg-amber-500/12 px-4 py-1.5 text-center text-[11px] text-amber-100">
              {copy.webPreviewBanner}
            </div>
          )}

          {showMigrationBanner && mig && (
            <div
              className={`flex flex-wrap items-center justify-between gap-3 border-b px-4 py-2 text-xs ${
                mig.cleanupSkippedForSafety || mig.errors.length > 0
                  ? 'border-amber-400/40 bg-amber-500/15 text-amber-100'
                  : 'border-emerald-400/35 bg-emerald-500/12 text-emerald-100'
              }`}
            >
              <div className="flex min-w-0 items-center gap-2">
                {mig.cleanupSkippedForSafety || mig.errors.length > 0 ? (
                  <AlertTriangle className="h-4 w-4 shrink-0 text-amber-300" />
                ) : (
                  <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-300" />
                )}
                <span className="truncate">
                  {lang === 'pt-BR'
                    ? `Instalação & Migração concluída: ${mig.savesSha256Verified} save(s) verificado(s) com SHA-256 · ${mig.legacyDirsCleaned.length} pasta(s) antiga(s) limpa(s)${mig.selfInstalled ? ' · instalado em %LOCALAPPDATA%\\HiVE Station' : ''}.`
                    : `Install & Migration complete: ${mig.savesSha256Verified} SHA-256 verified save(s) · ${mig.legacyDirsCleaned.length} legacy folder(s) cleaned${mig.selfInstalled ? ' · installed in %LOCALAPPDATA%\\HiVE Station' : ''}.`}
                </span>
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => setNav('settings')}
                  className="rounded-full border border-white/20 bg-white/10 px-3 py-1 text-[11px] font-bold hover:bg-white/20"
                >
                  {lang === 'pt-BR' ? 'Ver detalhes' : 'View details'}
                </button>
                <button
                  type="button"
                  aria-label="Fechar aviso"
                  onClick={() => dismissMigrationBanner(mig.ranAtUnix)}
                  className="rounded-full p-1 hover:bg-white/15"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          )}

          <div className="min-h-0 flex-1 overflow-y-auto">
            {nav === 'library' && (
              <LibraryPage
                state={state}
                lang={lang}
                onRefresh={refresh}
                onStateReplaced={setState}
                onSettingsUpdated={handleSettingsUpdated}
                onGameRunningChange={setGameRunning}
              />
            )}
            {nav === 'multiplayer' && (
              <MultiplayerPage
                state={state}
                lang={lang}
                onRefresh={refresh}
                onSettingsUpdated={handleSettingsUpdated}
                onGameRunningChange={setGameRunning}
              />
            )}
            {nav === 'community' && (
              <CommunityPage lang={lang} onOpenLibrary={() => setNav('library')} />
            )}
            {nav === 'mods' && <ModsPage lang={lang} />}
            {nav === 'settings' && (
              <SettingsPage
                state={state}
                lang={lang}
                onRefresh={refresh}
                onSettingsUpdated={handleSettingsUpdated}
                onOpenWizard={() => setWizardOpen(true)}
              />
            )}
          </div>
        </main>
      </div>

      {profileOpen && (
        <ProfileStudioModal
          profile={profile}
          onChange={handleProfileChange}
          onClose={() => setProfileOpen(false)}
        />
      )}

      {(wizardOpen || (isTauriDesktop() && !state.settings.firstRunCompleted)) && (
        <FirstRunWizard
          state={state}
          lang={lang}
          onSettingsUpdated={handleSettingsUpdated}
          onRefresh={refresh}
          onClose={() => setWizardOpen(false)}
          allowCloseWithoutCompleting={wizardOpen && state.settings.firstRunCompleted}
        />
      )}
    </div>
  );
}

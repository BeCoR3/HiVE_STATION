import {
  CheckCircle2,
  Cpu,
  Download,
  Droplets,
  FolderOpen,
  HardDrive,
  Hexagon,
  History,
  Loader2,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Sparkles,
  Wrench,
} from 'lucide-react';
import { useEffect, useState } from 'react';
import { isTauriDesktop, stationApi } from '../api/station';
import type { Lang } from '../i18n/strings';
import { t } from '../i18n/strings';
import type {
  AppSettings,
  BootstrapState,
  GameFileIntegrity,
  HardwareRig,
  PortableToolchainStatus,
  SaveBackupEntry,
  ScanReport,
  ThemeAccent,
  ThemeStyle,
  UpdateCheckResult,
} from '../types/station';

type SettingsTab = 'appearance' | 'general' | 'security' | 'saves' | 'storage' | 'about';

interface SettingsPageProps {
  state: BootstrapState;
  lang: Lang;
  onRefresh: () => Promise<void>;
  onSettingsUpdated: (settings: AppSettings) => void;
  onOpenWizard?: () => void;
}

const ACCENTS: Array<{ id: ThemeAccent; color: string; label: string }> = [
  { id: 'gold', color: '#F59E0B', label: 'Ouro Colmeia' },
  { id: 'cyan', color: '#38BDF8', label: 'Ciano Cyber' },
  { id: 'amethyst', color: '#A855F7', label: 'Ametista Neon' },
  { id: 'emerald', color: '#10B981', label: 'Esmeralda' },
  { id: 'silver', color: '#E2E8F0', label: 'Prata Vidro' },
];

export function SettingsPage({
  state,
  lang,
  onRefresh,
  onSettingsUpdated,
  onOpenWizard,
}: SettingsPageProps) {
  const copy = t(lang);
  const pt = lang === 'pt-BR';
  const [tab, setTab] = useState<SettingsTab>('appearance');
  const [draft, setDraft] = useState<AppSettings>(state.settings);
  const [integrity, setIntegrity] = useState<GameFileIntegrity | null>(null);
  const [rig, setRig] = useState<HardwareRig | null>(null);
  const [inspectorReport, setInspectorReport] = useState<ScanReport | null>(null);
  const [backups, setBackups] = useState<SaveBackupEntry[]>([]);
  const [updateInfo, setUpdateInfo] = useState<UpdateCheckResult | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [toolchain, setToolchain] = useState<PortableToolchainStatus | null>(null);
  const [toolchainBusy, setToolchainBusy] = useState<'mingit' | 'rust' | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setDraft(state.settings);
  }, [state.settings]);

  useEffect(() => {
    if (tab === 'saves') {
      stationApi
        .listSaveBackups()
        .then(setBackups)
        .catch(() => setBackups([]));
    } else if (tab === 'general' && isTauriDesktop()) {
      stationApi
        .inspectPortableToolchain()
        .then(setToolchain)
        .catch(() => setToolchain(null));
    }
  }, [tab]);

  const tabs: Array<{ id: SettingsTab; label: string }> = [
    { id: 'appearance', label: lang === 'pt-BR' ? 'Aparência & Temas' : 'Appearance & Themes' },
    { id: 'general', label: copy.tabGeneral },
    { id: 'security', label: copy.tabSecurity },
    { id: 'saves', label: copy.tabSaves },
    { id: 'storage', label: copy.tabStorage },
    { id: 'about', label: copy.tabAbout },
  ];

  async function save(next: AppSettings) {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const saved = await stationApi.saveSettings(next);
      setDraft(saved);
      onSettingsUpdated(saved);
      setNotice(lang === 'pt-BR' ? 'Configurações salvas.' : 'Settings saved.');
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function pickGameFolder() {
    setError(null);
    try {
      const picked = await stationApi.pickFolder(copy.gameFolderLabel);
      if (picked) {
        setDraft({ ...draft, gameFolder: picked });
      }
    } catch (err) {
      setError(String(err));
    }
  }

  async function verifyGameHash() {
    if (!draft.gameFolder) return;
    setBusy(true);
    setError(null);
    try {
      const res = await stationApi.verifyGameIntegrity(
        draft.gameFolder,
        draft.trustedGameSha256,
      );
      setIntegrity(res);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function detectHardware() {
    setBusy(true);
    setError(null);
    try {
      const res = await stationApi.detectHardwareOptIn();
      setRig(res);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function importLegacy(path: string) {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await stationApi.importLegacySaves(path);
      await onRefresh();
      setNotice(
        `Importados ${res.copiedToVault} arquivo(s) para o cofre (${res.backedUpFiles} backup(s)). Pasta antiga intacta.`,
      );
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function restoreBackup(name: string) {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const count = await stationApi.restoreSaveBackup(name);
      await onRefresh();
      setNotice(`Backup '${name}' restaurado (${count} arquivo(s) copiados com segurança).`);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function runAutoMigration() {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const rep = await stationApi.runInstallAndMigration();
      await onRefresh();
      const nextBackups = await stationApi.listSaveBackups().catch(() => []);
      setBackups(nextBackups);
      if (rep.errors.length > 0 || rep.cleanupSkippedForSafety) {
        setError(
          lang === 'pt-BR'
            ? `Migração concluída com alertas (${rep.errors.length}). Limpeza antiga pausada por segurança.`
            : `Migration finished with warnings (${rep.errors.length}). Legacy cleanup paused for safety.`,
        );
      } else {
        setNotice(
          lang === 'pt-BR'
            ? `Verificação concluída: ${rep.savesSha256Verified} save(s) validado(s) com SHA-256 · ${rep.legacyDirsCleaned.length} pasta(s) legada(s) limpa(s).`
            : `Verification complete: ${rep.savesSha256Verified} SHA-256 verified save(s) · ${rep.legacyDirsCleaned.length} legacy folder(s) cleaned.`,
        );
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function checkUpdatesManual() {
    setCheckingUpdate(true);
    setError(null);
    setNotice(null);
    try {
      const info = await stationApi.checkLauncherUpdates();
      setUpdateInfo(info);
      if (!info.hasUpdate) {
        setNotice(
          pt
            ? `Você já está na versão mais recente (v${info.currentVersion}).`
            : `You are already on the latest version (v${info.currentVersion}).`,
        );
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setCheckingUpdate(false);
    }
  }

  async function launchVerifiedUpdate() {
    if (
      !updateInfo?.installerUrl ||
      !updateInfo.installerName ||
      !updateInfo.expectedSha256
    ) {
      setError(
        pt
          ? 'Release sem instalador NSIS ou sem SHA256SUMS.txt verificado.'
          : 'Release is missing an NSIS installer or verified SHA256SUMS.txt.',
      );
      return;
    }
    setInstallingUpdate(true);
    setError(null);
    setNotice(null);
    try {
      const path = await stationApi.downloadAndLaunchUpdate(
        updateInfo.installerUrl,
        updateInfo.installerName,
        updateInfo.expectedSha256,
      );
      setNotice(
        pt
          ? `Instalador verificado (SHA-256) iniciado: ${path}`
          : `SHA-256 verified installer launched: ${path}`,
      );
    } catch (err) {
      setError(String(err));
    } finally {
      setInstallingUpdate(false);
    }
  }

  async function refreshToolchainStatus() {
    if (!isTauriDesktop()) return;
    try {
      const tc = await stationApi.inspectPortableToolchain();
      setToolchain(tc);
    } catch (err) {
      setError(String(err));
    }
  }

  async function installTool(kind: 'mingit' | 'rust') {
    setToolchainBusy(kind);
    setError(null);
    setNotice(null);
    try {
      const res =
        kind === 'mingit'
          ? await stationApi.installPortableMingit()
          : await stationApi.installPortableRust();
      await refreshToolchainStatus();
      setNotice(
        pt
          ? `${res.tool} instalado com sucesso em ${res.installedPath}`
          : `${res.tool} installed successfully at ${res.installedPath}`,
      );
    } catch (err) {
      setError(String(err));
    } finally {
      setToolchainBusy(null);
    }
  }

  return (
    <div className="mx-auto max-w-5xl space-y-5 p-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <h1 className="text-xl font-black text-white">{copy.settingsTitle}</h1>
        <div className="hive-panel flex flex-wrap gap-1 rounded-full p-1">
          {tabs.map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => setTab(item.id)}
              className={`rounded-full px-3.5 py-1.5 text-xs font-bold transition-all ${
                tab === item.id
                  ? 'accent-btn'
                  : 'text-slate-300 hover:bg-white/8 hover:text-white'
              }`}
            >
              {item.label}
            </button>
          ))}
        </div>
      </div>

      {notice && (
        <div className="rounded-2xl border border-emerald-400/40 bg-emerald-500/15 px-4 py-2.5 text-xs text-emerald-100">
          {notice}
        </div>
      )}
      {error && (
        <div className="rounded-2xl border border-red-500/45 bg-red-500/15 px-4 py-2.5 text-xs text-red-100">
          {error}
        </div>
      )}

      {/* TAB: APPEARANCE & THEMES (Cyber-Hive vs Liquid Glass + Accent Tones) */}
      {tab === 'appearance' && (
        <div className="space-y-5">
          <div className="hive-panel rounded-3xl p-6 space-y-4">
            <h2 className="text-sm font-bold text-white">
              {lang === 'pt-BR' ? 'Estilo Visual' : 'Visual Theme'}
            </h2>
            <div className="grid gap-4 md:grid-cols-2">
              {(
                [
                  [
                    'cyber-hive',
                    'Cyber-Hive (Padrão)',
                    'Colmeia cyberpunk futurista com malha hexagonal dourada e brilho neon gamer.',
                    Hexagon,
                  ],
                  [
                    'liquid-glass',
                    'Liquid Glass (iPhone / Moderno)',
                    'Vidro líquido translúcido com desfoque profundo, bordas especulares e orbs refratados.',
                    Droplets,
                  ],
                ] as Array<[ThemeStyle, string, string, typeof Hexagon]>
              ).map(([style, title, desc, Icon]) => {
                const active = draft.themeStyle === style;
                return (
                  <button
                    key={style}
                    type="button"
                    onClick={() => save({ ...draft, themeStyle: style })}
                    className={`rounded-2xl border p-5 text-left transition-all ${
                      active
                        ? 'accent-ring-active'
                        : 'border-white/12 bg-black/25 hover:border-white/25'
                    }`}
                  >
                    <div className="flex items-center justify-between">
                      <span className="inline-flex items-center gap-2 text-sm font-bold text-white">
                        <Icon className="h-4 w-4 text-amber-400" />
                        {title}
                      </span>
                      {active && (
                        <span className="rounded-full bg-amber-500/25 px-2.5 py-0.5 text-[10px] font-bold text-amber-200">
                          Ativo
                        </span>
                      )}
                    </div>
                    <p className="mt-2 text-xs leading-relaxed text-slate-300">{desc}</p>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="hive-panel rounded-3xl p-6 space-y-4">
            <h2 className="text-sm font-bold text-white">
              {lang === 'pt-BR' ? 'Tom / Paleta de Destaque' : 'Accent Tone'}
            </h2>
            <div className="flex flex-wrap gap-3">
              {ACCENTS.map((item) => {
                const active = draft.themeAccent === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => save({ ...draft, themeAccent: item.id })}
                    className={`inline-flex items-center gap-2.5 rounded-full border px-4 py-2 text-xs font-bold transition-all ${
                      active
                        ? 'accent-ring-active text-white'
                        : 'border-white/12 bg-black/25 text-slate-300 hover:border-white/25'
                    }`}
                  >
                    <span
                      className="h-3.5 w-3.5 rounded-full shadow-md"
                      style={{ backgroundColor: item.color }}
                    />
                    {item.label}
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      )}

      {tab === 'general' && (
        <div className="space-y-4">
        <div className="hive-panel space-y-5 rounded-3xl p-6">
          <div className="space-y-1.5">
            <label className="text-xs font-bold text-slate-200">{copy.languageLabel}</label>
            <div className="flex gap-2">
              {(['pt-BR', 'en'] as const).map((code) => (
                <button
                  key={code}
                  type="button"
                  onClick={() => save({ ...draft, language: code })}
                  className={`rounded-full border px-4 py-2 text-xs font-bold ${
                    draft.language === code
                      ? 'accent-ring-active text-white'
                      : 'border-white/12 bg-black/25 text-slate-300'
                  }`}
                >
                  {code === 'pt-BR' ? 'Português (Brasil)' : 'English'}
                </button>
              ))}
            </div>
          </div>

          <div className="space-y-2">
            <label className="text-xs font-bold text-slate-200">{copy.gameFolderLabel}</label>
            <div className="flex flex-wrap gap-2">
              <input
                type="text"
                value={draft.gameFolder ?? ''}
                onChange={(e) =>
                  setDraft({ ...draft, gameFolder: e.target.value || null })
                }
                placeholder="D:\\Games\\GTA6..."
                className="min-w-0 flex-1 rounded-full border border-white/12 bg-black/35 px-4 py-2 font-mono text-xs text-slate-100 focus:border-amber-400/50 focus:outline-none"
              />
              <button
                type="button"
                onClick={pickGameFolder}
                className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-white/8 px-4 py-2 text-xs font-semibold text-slate-100 hover:bg-white/15"
              >
                <FolderOpen className="h-3.5 w-3.5" />
                {copy.chooseFolderBtn}
              </button>
              <button
                type="button"
                disabled={busy || !draft.gameFolder}
                onClick={verifyGameHash}
                className="inline-flex items-center gap-1.5 rounded-full border border-sky-400/40 bg-sky-500/15 px-4 py-2 text-xs font-semibold text-sky-200 hover:bg-sky-500/25 disabled:opacity-40"
              >
                <ShieldCheck className="h-3.5 w-3.5" />
                {copy.verifyHashBtn}
              </button>
            </div>
          </div>

          <div className="space-y-1.5">
            <label className="text-xs font-bold text-slate-200">{copy.trustedHashLabel}</label>
            <input
              type="text"
              value={draft.trustedGameSha256 ?? ''}
              onChange={(e) =>
                setDraft({ ...draft, trustedGameSha256: e.target.value.trim() || null })
              }
              placeholder="64 hex chars..."
              className="w-full rounded-full border border-white/12 bg-black/35 px-4 py-2 font-mono text-xs text-slate-100 focus:border-amber-400/50 focus:outline-none"
            />
          </div>

          {integrity && (
            <div className="rounded-2xl border border-white/12 bg-black/40 p-3.5 font-mono text-xs text-slate-200">
              {integrity.status === 'missing' &&
                'game_scarlett_master.exe não encontrado nesta pasta.'}
              {integrity.status === 'digest_computed_no_reference' &&
                `SHA-256 calculado (sem referência configurada): ${integrity.actual}`}
              {integrity.status === 'match' &&
                `✔ SHA-256 CONFERE com a referência confiável: ${integrity.digest}`}
              {integrity.status === 'mismatch' &&
                `⚠ SHA-256 DIVERGENTE! Esperado: ${integrity.expected} | Atual: ${integrity.actual}`}
            </div>
          )}

          <div className="flex flex-wrap items-center justify-between gap-3 border-t border-white/10 pt-4">
            <button
              type="button"
              disabled={busy}
              onClick={detectHardware}
              className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-white/8 px-4 py-2 text-xs font-semibold text-slate-100 hover:bg-white/15"
            >
              <Cpu className="h-3.5 w-3.5 text-amber-400" />
              {copy.hardwareBtn}
            </button>

            <button
              type="button"
              disabled={busy}
              onClick={() => save(draft)}
              className="accent-btn rounded-full px-5 py-2 text-xs font-extrabold"
            >
              {copy.saveSettingsBtn}
            </button>
          </div>

          {rig && (
            <div className="rounded-2xl border border-white/10 bg-black/30 p-3.5 text-xs text-slate-200">
              <div>CPU: {rig.cpu || '—'}</div>
              <div>
                GPU: {rig.gpu || '—'} ({rig.gpuVendor}, {rig.vramGb} GB VRAM)
              </div>
              <div>RAM: {rig.ramGb} GB</div>
            </div>
          )}
        </div>

        {/* Manual Launcher Updates Card */}
        <div className="hive-panel space-y-4 rounded-3xl p-6">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              <Download className="h-4 w-4 text-sky-400" />
              <div>
                <h2 className="text-sm font-bold text-white">
                  {pt ? 'Atualizações do HiVE Station' : 'HiVE Station Updates'}
                </h2>
                <p className="text-[11px] text-slate-400">
                  {pt
                    ? `Versão atual: v${state.coreVersion} · Verificação 100% manual (zero auto-update silencioso).`
                    : `Current version: v${state.coreVersion} · 100% manual check (zero silent auto-update).`}
                </p>
              </div>
            </div>
            <button
              type="button"
              disabled={checkingUpdate || installingUpdate}
              onClick={checkUpdatesManual}
              className="inline-flex items-center gap-1.5 rounded-full border border-sky-400/40 bg-sky-500/15 px-4 py-2 text-xs font-bold text-sky-100 hover:bg-sky-500/25 disabled:opacity-45"
            >
              {checkingUpdate ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <RefreshCw className="h-3.5 w-3.5" />
              )}
              {pt ? 'Verificar atualizações' : 'Check for updates'}
            </button>
          </div>

          {updateInfo && (
            <div className="space-y-3 rounded-2xl border border-white/10 bg-black/35 p-4 text-xs text-slate-200">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="font-bold text-white">
                  {updateInfo.hasUpdate
                    ? pt
                      ? `Nova versão disponível: v${updateInfo.latestVersion}`
                      : `New version available: v${updateInfo.latestVersion}`
                    : pt
                      ? `Atualizado (v${updateInfo.currentVersion})`
                      : `Up to date (v${updateInfo.currentVersion})`}
                </div>
                {updateInfo.hasUpdate &&
                  updateInfo.installerUrl &&
                  updateInfo.installerName &&
                  updateInfo.expectedSha256 && (
                    <button
                      type="button"
                      disabled={installingUpdate}
                      onClick={launchVerifiedUpdate}
                      className="accent-btn inline-flex items-center gap-1.5 rounded-full px-4 py-1.5 text-xs font-extrabold disabled:opacity-50"
                    >
                      {installingUpdate ? (
                        <Loader2 className="h-3.5 w-3.5 animate-spin" />
                      ) : (
                        <ShieldCheck className="h-3.5 w-3.5" />
                      )}
                      {pt ? 'Baixar & Atualizar (SHA-256)' : 'Download & Update (SHA-256)'}
                    </button>
                  )}
              </div>
              {updateInfo.expectedSha256 && (
                <div className="truncate font-mono text-[10px] text-emerald-300">
                  SHA-256: {updateInfo.expectedSha256}
                </div>
              )}
              {updateInfo.releaseNotes && (
                <pre className="max-h-40 overflow-auto whitespace-pre-wrap rounded-xl border border-white/10 bg-black/50 p-3 font-mono text-[11px] text-slate-300">
                  {updateInfo.releaseNotes}
                </pre>
              )}
            </div>
          )}
        </div>

        {/* Portable Toolchain (MinGit + Rust) Card */}
        <div className="hive-panel space-y-4 rounded-3xl p-6">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              <Wrench className="h-4 w-4 text-amber-400" />
              <div>
                <h2 className="text-sm font-bold text-white">
                  {pt ? 'Ferramentas & Toolchain (Git + Rust)' : 'Tools & Toolchain (Git + Rust)'}
                </h2>
                <p className="text-[11px] text-slate-400">
                  {pt
                    ? 'Instalação portátil sem Admin dentro de %LOCALAPPDATA%\\HiVE Station\\tools\\.'
                    : 'Zero-Admin portable install inside %LOCALAPPDATA%\\HiVE Station\\tools\\.'}
                </p>
              </div>
            </div>
            <button
              type="button"
              onClick={refreshToolchainStatus}
              className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-white/8 px-3.5 py-1.5 text-xs font-semibold text-slate-200 hover:bg-white/15"
            >
              <RefreshCw className="h-3.5 w-3.5" />
              {pt ? 'Atualizar status' : 'Refresh status'}
            </button>
          </div>

          <div className="grid gap-3 md:grid-cols-2">
            {/* Git / MinGit */}
            <div className="flex flex-col justify-between gap-3 rounded-2xl border border-white/10 bg-black/30 p-4 text-xs">
              <div className="space-y-1">
                <div className="flex items-center justify-between">
                  <span className="font-bold text-white">Git / MinGit</span>
                  <span
                    className={`rounded-full px-2 py-0.5 text-[10px] font-bold ${
                      toolchain?.hasGit
                        ? 'bg-emerald-500/20 text-emerald-300'
                        : 'bg-amber-500/20 text-amber-300'
                    }`}
                  >
                    {toolchain?.hasGit
                      ? toolchain.gitIsPortable
                        ? pt
                          ? 'Portátil OK'
                          : 'Portable OK'
                        : 'OK'
                      : pt
                        ? 'Ausente'
                        : 'Missing'}
                  </span>
                </div>
                <div className="truncate font-mono text-[10px] text-slate-400">
                  {toolchain?.gitPath ?? (pt ? 'Não encontrado' : 'Not detected')}
                </div>
              </div>
              {!toolchain?.hasGit && (
                <button
                  type="button"
                  disabled={toolchainBusy !== null}
                  onClick={() => installTool('mingit')}
                  className="accent-btn inline-flex items-center justify-center gap-1.5 rounded-full px-4 py-1.5 text-xs font-bold disabled:opacity-50"
                >
                  {toolchainBusy === 'mingit' ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Download className="h-3.5 w-3.5" />
                  )}
                  {pt ? 'Instalar MinGit' : 'Install MinGit'}
                </button>
              )}
            </div>

            {/* Rust / Cargo */}
            <div className="flex flex-col justify-between gap-3 rounded-2xl border border-white/10 bg-black/30 p-4 text-xs">
              <div className="space-y-1">
                <div className="flex items-center justify-between">
                  <span className="font-bold text-white">Rust / Cargo</span>
                  <span
                    className={`rounded-full px-2 py-0.5 text-[10px] font-bold ${
                      toolchain?.hasRust
                        ? 'bg-emerald-500/20 text-emerald-300'
                        : 'bg-amber-500/20 text-amber-300'
                    }`}
                  >
                    {toolchain?.hasRust
                      ? toolchain.rustIsPortable
                        ? pt
                          ? 'Portátil OK'
                          : 'Portable OK'
                        : 'OK'
                      : pt
                        ? 'Ausente'
                        : 'Missing'}
                  </span>
                </div>
                <div className="truncate font-mono text-[10px] text-slate-400">
                  {toolchain?.cargoPath ?? (pt ? 'Não encontrado' : 'Not detected')}
                </div>
              </div>
              {!toolchain?.hasRust && (
                <button
                  type="button"
                  disabled={toolchainBusy !== null}
                  onClick={() => installTool('rust')}
                  className="accent-btn inline-flex items-center justify-center gap-1.5 rounded-full px-4 py-1.5 text-xs font-bold disabled:opacity-50"
                >
                  {toolchainBusy === 'rust' ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Download className="h-3.5 w-3.5" />
                  )}
                  {pt ? 'Instalar Rust' : 'Install Rust'}
                </button>
              )}
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 border-t border-white/10 pt-3 text-[11px] text-slate-300">
            <span>
              MSVC Linker:{' '}
              <strong className={toolchain?.hasMsvc ? 'text-emerald-300' : 'text-amber-300'}>
                {toolchain?.hasMsvc ? 'OK' : pt ? 'Ausente' : 'Missing'}
              </strong>{' '}
              · Windows SDK:{' '}
              <strong className={toolchain?.hasWindowsSdk ? 'text-emerald-300' : 'text-amber-300'}>
                {toolchain?.hasWindowsSdk ? 'OK' : pt ? 'Ausente' : 'Missing'}
              </strong>
            </span>
          </div>
        </div>

        {/* Re-open First-Run Setup Wizard Card */}
        {onOpenWizard && (
          <div className="hive-panel flex flex-wrap items-center justify-between gap-3 rounded-3xl p-5">
            <div className="flex items-center gap-2.5">
              <Sparkles className="h-4 w-4 text-amber-300" />
              <div>
                <div className="text-sm font-bold text-white">
                  {pt ? 'Assistente de Configuração Inicial' : 'First-Run Setup Wizard'}
                </div>
                <div className="text-[11px] text-slate-400">
                  {pt
                    ? 'Reabra o guia passo a passo para revisar pasta do jogo, SDKs e toolchain.'
                    : 'Re-open the step-by-step guide to review game folder, SDKs, and toolchain.'}
                </div>
              </div>
            </div>
            <button
              type="button"
              onClick={onOpenWizard}
              className="inline-flex items-center gap-1.5 rounded-full border border-amber-400/40 bg-amber-500/15 px-4 py-2 text-xs font-bold text-amber-100 hover:bg-amber-500/25"
            >
              <Sparkles className="h-3.5 w-3.5" />
              {pt ? 'Reabrir assistente' : 'Re-open wizard'}
            </button>
          </div>
        )}
        </div>
      )}

      {tab === 'security' && (
        <div className="hive-panel space-y-4 rounded-3xl p-6">
          <p className="text-xs text-slate-300">
            {lang === 'pt-BR'
              ? 'Execute a auditoria estática determinística em qualquer build com código-fonte baixado.'
              : 'Run the deterministic static audit on any locally synced build source.'}
          </p>
          <div className="flex flex-wrap gap-2">
            {state.ports
              .filter((p) => p.sourcePresent)
              .map((p) => (
                <button
                  key={p.entry.slug}
                  type="button"
                  onClick={async () => {
                    setError(null);
                    try {
                      const rep = await stationApi.auditPortSource(p.entry.slug);
                      setInspectorReport(rep);
                    } catch (err) {
                      setError(String(err));
                    }
                  }}
                  className="rounded-full border border-white/15 bg-white/8 px-4 py-2 text-xs font-semibold text-slate-100 hover:border-amber-400/50"
                >
                  {p.entry.name}
                </button>
              ))}
          </div>

          {inspectorReport && (
            <div className="rounded-2xl border border-white/10 bg-black/35 p-4 text-xs text-slate-200">
              <div className="font-bold">
                {inspectorReport.findings.length === 0
                  ? copy.auditCleanTitle
                  : `${inspectorReport.findings.length} alerta(s) encontrado(s)`}
              </div>
              <div className="mt-1 text-slate-400">
                {inspectorReport.filesScanned} arquivo(s) verificados em {inspectorReport.root}
              </div>
            </div>
          )}
        </div>
      )}

      {tab === 'saves' && (
        <div className="space-y-4">
          {/* Auto-Install & SHA-256 Verified Migration Status */}
          <div className="hive-panel rounded-3xl p-6 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-2">
                <ShieldCheck className="h-4 w-4 text-emerald-400" />
                <h2 className="text-sm font-bold text-white">
                  {lang === 'pt-BR'
                    ? 'Auto-Instalação & Migração Segura (SHA-256)'
                    : 'Auto-Install & Safe Migration (SHA-256)'}
                </h2>
              </div>
              <button
                type="button"
                disabled={busy}
                onClick={runAutoMigration}
                className="accent-btn rounded-full px-4 py-1.5 text-xs font-bold disabled:opacity-50"
              >
                {lang === 'pt-BR'
                  ? 'Re-verificar Instalação & Migrar Saves'
                  : 'Re-check Install & Migrate Saves'}
              </button>
            </div>
            <p className="text-xs leading-relaxed text-slate-300">
              {lang === 'pt-BR'
                ? 'Ao abrir em qualquer máquina ou conta Windows padrão (sem Admin), o HiVE Station se instala em %LOCALAPPDATA%\\HiVE Station\\bin\\, cria backup imutável de todos os saves antigos, valida cada arquivo com SHA-256 no Cofre e na pasta do port, e só limpa o launcher legado após 100% de integridade.'
                : 'On startup on any machine or standard Windows user account (no Admin), HiVE Station installs itself to %LOCALAPPDATA%\\HiVE Station\\bin\\, backs up all legacy saves, verifies every file with SHA-256 in the Vault and port folder, and only cleans legacy launcher folders after 100% verification.'}
            </p>
            {state.lastMigration && (
              <div className="space-y-1.5 rounded-2xl border border-white/10 bg-black/35 p-4 text-xs text-slate-200">
                <div className="flex flex-wrap gap-x-5 gap-y-1">
                  <span>
                    <strong className="text-emerald-300">
                      {state.lastMigration.savesSha256Verified}/{state.lastMigration.savesDiscovered}
                    </strong>{' '}
                    {lang === 'pt-BR' ? 'saves validados (SHA-256)' : 'saves verified (SHA-256)'}
                  </span>
                  <span>
                    <strong className="text-amber-300">
                      {state.lastMigration.savesCopiedToVault}
                    </strong>{' '}
                    {lang === 'pt-BR' ? 'no Cofre' : 'to Vault'}
                  </span>
                  <span>
                    <strong className="text-sky-300">
                      {state.lastMigration.savesCopiedToPorts}
                    </strong>{' '}
                    {lang === 'pt-BR' ? 'em pastas de port' : 'to port folders'}
                  </span>
                  <span>
                    <strong className="text-purple-300">
                      {state.lastMigration.legacyDirsCleaned.length}
                    </strong>{' '}
                    {lang === 'pt-BR' ? 'pastas legadas limpas' : 'legacy folders cleaned'}
                  </span>
                </div>
                {state.lastMigration.installedExePath && (
                  <div className="font-mono text-[11px] text-slate-400">
                    Binário instalado: {state.lastMigration.installedExePath}
                  </div>
                )}
                {state.lastMigration.safetyBackupDir && (
                  <div className="font-mono text-[11px] text-slate-400">
                    Backup imutável: {state.lastMigration.safetyBackupDir}
                  </div>
                )}
                {state.lastMigration.cleanupSkippedForSafety && (
                  <div className="text-amber-300">
                    ⚠ Limpeza automática da instalação antiga foi pausada por segurança até que todos os arquivos sejam verificados sem erros.
                  </div>
                )}
                {state.lastMigration.notes.length > 0 && (
                  <ul className="list-disc pl-4 text-[11px] text-slate-300">
                    {state.lastMigration.notes.map((n) => (
                      <li key={n}>{n}</li>
                    ))}
                  </ul>
                )}
              </div>
            )}
          </div>

          <div className="hive-panel flex flex-wrap items-center justify-between gap-3 rounded-3xl p-6">
            <div>
              <h2 className="text-sm font-bold text-white">{copy.vaultTitle}</h2>
              <p className="mt-1 font-mono text-xs text-slate-400">{state.savesVaultDir}</p>
              <div className="mt-2 text-xs text-slate-300">
                {state.vaultStats.files} arquivo(s) · {(state.vaultStats.bytes / 1024).toFixed(1)}{' '}
                KB
              </div>
            </div>
            <button
              type="button"
              onClick={() => stationApi.openManagedFolder('saves').catch(() => {})}
              className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-white/8 px-4 py-2 text-xs font-semibold text-slate-100 hover:bg-white/15"
            >
              <FolderOpen className="h-3.5 w-3.5" />
              Abrir Cofre
            </button>
          </div>

          {/* Timestamped Backups Restore */}
          <div className="hive-panel rounded-3xl p-6 space-y-3">
            <div className="flex items-center gap-2">
              <RotateCcw className="h-4 w-4 text-sky-400" />
              <h2 className="text-sm font-bold text-white">Backups Automáticos do Cofre</h2>
            </div>
            {backups.length === 0 ? (
              <p className="text-xs text-slate-400">Nenhum backup automático gerado ainda.</p>
            ) : (
              <div className="space-y-2">
                {backups.map((b) => (
                  <div
                    key={b.name}
                    className="flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-white/10 bg-black/30 p-3"
                  >
                    <div>
                      <div className="font-mono text-xs text-slate-100">{b.name}</div>
                      <div className="text-[11px] text-slate-400">
                        {b.files} arquivo(s) · {(b.bytes / 1024).toFixed(1)} KB
                      </div>
                    </div>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => restoreBackup(b.name)}
                      className="rounded-full border border-sky-400/40 bg-sky-500/15 px-3.5 py-1.5 text-xs font-semibold text-sky-200 hover:bg-sky-500/25"
                    >
                      Restaurar
                    </button>
                  </div>
                ))}
              </div>
            )}
          </div>

          {/* Legacy Migration */}
          <div className="hive-panel rounded-3xl p-6 space-y-3">
            <div className="flex items-center gap-2">
              <History className="h-4 w-4 text-amber-400" />
              <h2 className="text-sm font-bold text-white">{copy.legacyTitle}</h2>
            </div>
            {state.legacyLocations.length === 0 ? (
              <p className="text-xs text-slate-400">{copy.legacyEmpty}</p>
            ) : (
              <div className="space-y-2">
                {state.legacyLocations.map((loc) => (
                  <div
                    key={loc.path}
                    className="flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-white/10 bg-black/30 p-3"
                  >
                    <div>
                      <div className="font-mono text-xs text-slate-100">{loc.path}</div>
                      <div className="text-[11px] text-slate-400">
                        {loc.hasSaves ? 'Saves encontrados' : 'Sem pasta SharedSaves'}
                      </div>
                    </div>
                    {loc.hasSaves && (
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() => importLegacy(`${loc.path}\\SharedSaves`)}
                        className="accent-btn rounded-full px-3.5 py-1.5 text-xs font-bold"
                      >
                        {copy.importSavesBtn}
                      </button>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}

      {tab === 'storage' && (
        <div className="hive-panel space-y-4 rounded-3xl p-6">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              <HardDrive className="h-4 w-4 text-sky-400" />
              <h2 className="text-sm font-bold text-white">%LOCALAPPDATA%\HiVE Station</h2>
            </div>
            <div className="flex gap-2">
              <button
                type="button"
                onClick={() => stationApi.openManagedFolder('root').catch(() => {})}
                className="rounded-full border border-white/15 bg-white/8 px-3.5 py-1.5 text-xs font-semibold text-slate-100 hover:bg-white/15"
              >
                Abrir Raiz
              </button>
              <button
                type="button"
                onClick={() => stationApi.openManagedFolder('logs').catch(() => {})}
                className="rounded-full border border-white/15 bg-white/8 px-3.5 py-1.5 text-xs font-semibold text-slate-100 hover:bg-white/15"
              >
                Abrir Logs
              </button>
            </div>
          </div>
          <p className="text-xs leading-relaxed text-slate-300">{copy.storageDesc}</p>
          <div className="space-y-1.5 rounded-2xl border border-white/10 bg-black/35 p-4 font-mono text-[11px] text-slate-300">
            <div>Raiz: {state.runtimeRoot}</div>
            <div>Saves: {state.savesVaultDir}</div>
            <div>Quarentena: {state.quarantineDir}</div>
            <div>Logs: {state.logsDir}</div>
          </div>
        </div>
      )}

      {tab === 'about' && (
        <div className="hive-honeycomb-hero space-y-4 rounded-3xl p-6">
          <div className="relative z-10 space-y-4">
            <div className="flex items-center gap-2">
              <Sparkles className="h-5 w-5 text-amber-300" />
              <h2 className="text-base font-black text-white">{copy.aboutTitle}</h2>
            </div>
            <ul className="space-y-2.5 text-sm text-slate-100">
              {copy.aboutPoints.map((point) => (
                <li key={point} className="flex items-start gap-2.5">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-emerald-400" />
                  <span>{point}</span>
                </li>
              ))}
            </ul>
            <div className="border-t border-white/15 pt-3 text-xs text-slate-300">
              {state.appName} · hive-core v{state.coreVersion} · GPL-2.0-only
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

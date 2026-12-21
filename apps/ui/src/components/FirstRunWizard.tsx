import {
  AlertTriangle,
  ArrowLeft,
  ArrowRight,
  CheckCircle2,
  Cpu,
  Download,
  FolderOpen,
  Hexagon,
  Loader2,
  Rocket,
  ShieldCheck,
  Sparkles,
  Wrench,
  X,
} from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { isTauriDesktop, stationApi } from '../api/station';
import type { Lang } from '../i18n/strings';
import type {
  AppSettings,
  BootstrapState,
  GameFileIntegrity,
  HardwareRig,
  PortableToolchainStatus,
} from '../types/station';

interface FirstRunWizardProps {
  state: BootstrapState;
  lang: Lang;
  onSettingsUpdated: (settings: AppSettings) => void;
  onRefresh: () => Promise<void>;
  onClose: () => void;
  allowCloseWithoutCompleting?: boolean;
}

type TaskStatus = 'pending' | 'running' | 'done' | 'error' | 'skipped';

interface SetupTask {
  id: string;
  labelPt: string;
  labelEn: string;
  descPt: string;
  descEn: string;
  enabled: boolean;
  status: TaskStatus;
  detail?: string;
}

export function FirstRunWizard({
  state,
  lang,
  onSettingsUpdated,
  onRefresh,
  onClose,
  allowCloseWithoutCompleting = false,
}: FirstRunWizardProps) {
  const pt = lang === 'pt-BR';
  const [step, setStep] = useState<1 | 2 | 3 | 4>(1);
  const [acceptedTerms, setAcceptedTerms] = useState(state.settings.firstRunCompleted);
  const [gameFolder, setGameFolder] = useState<string>(state.settings.gameFolder ?? '');
  const [integrity, setIntegrity] = useState<GameFileIntegrity | null>(null);
  const [validatingGame, setValidatingGame] = useState(false);

  const [rig, setRig] = useState<HardwareRig | null>(null);
  const [toolchain, setToolchain] = useState<PortableToolchainStatus | null>(null);
  const [nvHeapMb, setNvHeapMb] = useState<number>(1024);
  const [tasks, setTasks] = useState<SetupTask[]>([]);
  const [installing, setInstalling] = useState(false);
  const [installLog, setInstallLog] = useState<string[]>([]);
  const [finishing, setFinishing] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const targetSlug = useMemo(() => {
    return (
      state.ports.find((p) => p.entry.officialLocked && !p.entry.quarantined)?.entry.slug ??
      'hivequeen-victory'
    );
  }, [state.ports]);

  useEffect(() => {
    if (step !== 3 || tasks.length > 0) return;

    async function initStep3() {
      let detectedRig: HardwareRig | null = null;
      let tc: PortableToolchainStatus | null = null;
      if (isTauriDesktop()) {
        try {
          detectedRig = await stationApi.detectHardwareOptIn();
        } catch {
          detectedRig = null;
        }
        try {
          tc = await stationApi.inspectPortableToolchain();
        } catch {
          tc = null;
        }
      }
      setRig(detectedRig);
      setToolchain(tc);

      const vendor = (detectedRig?.gpuVendor ?? '').toLowerCase();
      const isNvidia = vendor.includes('nvidia');
      const isAmd = vendor.includes('amd') || vendor.includes('radeon');
      const showNvidia = isNvidia || (!isNvidia && !isAmd);
      const showAmd = isAmd || (!isNvidia && !isAmd);

      const list: SetupTask[] = [
        {
          id: 'agility-d3d12',
          labelPt: 'Microsoft D3D12 Agility SDK 1.620.2',
          labelEn: 'Microsoft D3D12 Agility SDK 1.620.2',
          descPt: 'D3D12Core.dll e d3d12SDKLayers.dll (SHA-256 + Authenticode).',
          descEn: 'D3D12Core.dll and d3d12SDKLayers.dll (SHA-256 + Authenticode).',
          enabled: true,
          status: 'pending',
        },
      ];

      if (showNvidia) {
        list.push(
          {
            id: 'nvidia-dlss',
            labelPt: 'NVIDIA DLSS (NGX)',
            labelEn: 'NVIDIA DLSS (NGX)',
            descPt: 'Baixa nvngx_dlss.dll oficial e detecta DLSS-G/D do DriverStore.',
            descEn: 'Downloads official nvngx_dlss.dll and detects DriverStore DLSS-G/D.',
            enabled: isNvidia,
            status: 'pending',
          },
          {
            id: 'nvidia-streamline',
            labelPt: 'NVIDIA Streamline SDK x64',
            labelEn: 'NVIDIA Streamline SDK x64',
            descPt: 'Extrai as 6 DLLs sl.*.dll oficiais para Frame Gen / Reflex.',
            descEn: 'Extracts the 6 official sl.*.dll binaries for Frame Gen / Reflex.',
            enabled: isNvidia,
            status: 'pending',
          },
          {
            id: 'nv-profile',
            labelPt: 'Perfil de Driver NVIDIA (0x001ABC0F)',
            labelEn: 'NVIDIA Driver Profile (0x001ABC0F)',
            descPt: 'Escolha o tamanho do Shader Heap para bogdy.exe e larp.exe via NVAPI (pede UAC pontual se necessário).',
            descEn: 'Pick the Shader Heap size for bogdy.exe and larp.exe via NVAPI (prompts one-time UAC if needed).',
            enabled: isNvidia,
            status: 'pending',
          },
        );
      }

      if (showAmd) {
        list.push({
          id: 'amd-fsr',
          labelPt: 'AMD FidelityFX SDK (FSR)',
          labelEn: 'AMD FidelityFX SDK (FSR)',
          descPt: 'DLLs assinadas pela AMD com pinagem SHA-256 + WHQL.',
          descEn: 'AMD-signed DLLs verified with pinned SHA-256 + WHQL.',
          enabled: isAmd,
          status: 'pending',
        });
      }

      list.push(
        {
          id: 'mingit',
          labelPt: 'MinGit Portátil (Git sem Admin)',
          labelEn: 'Portable MinGit (Zero-Admin Git)',
          descPt: tc?.hasGit
            ? 'Já detectado neste computador.'
            : 'Necessário para clonar e auditar builds da comunidade.',
          descEn: tc?.hasGit
            ? 'Already detected on this PC.'
            : 'Needed to clone and audit community builds.',
          enabled: !tc?.hasGit,
          status: tc?.hasGit ? 'done' : 'pending',
          detail: tc?.gitPath ?? undefined,
        },
        {
          id: 'rust',
          labelPt: 'Rust / Cargo Portátil (sem Admin)',
          labelEn: 'Portable Rust / Cargo (Zero-Admin)',
          descPt: tc?.hasRust
            ? 'Já detectado neste computador.'
            : 'Permite compilar builds auditadas localmente.',
          descEn: tc?.hasRust
            ? 'Already detected on this PC.'
            : 'Enables compiling audited builds locally.',
          enabled: !tc?.hasRust,
          status: tc?.hasRust ? 'done' : 'pending',
          detail: tc?.cargoPath ?? undefined,
        },
      );

      setTasks(list);
    }

    initStep3().catch(() => {});
  }, [step, tasks.length, pt]);

  async function pickAndValidateGameFolder() {
    setError(null);
    try {
      const picked = await stationApi.pickFolder(
        pt ? 'Selecione a pasta do GTA VI' : 'Select GTA VI folder',
      );
      if (!picked) return;
      setGameFolder(picked);
      await validateGameFolder(picked);
    } catch (err) {
      setError(String(err));
    }
  }

  async function validateGameFolder(folder: string) {
    const trimmed = folder.trim();
    if (!trimmed) {
      setIntegrity(null);
      return;
    }
    setValidatingGame(true);
    setError(null);
    try {
      const res = await stationApi.verifyGameIntegrity(trimmed, state.settings.trustedGameSha256);
      setIntegrity(res);
      if (res.status !== 'missing') {
        const saved = await stationApi.saveSettings({
          ...state.settings,
          gameFolder: trimmed,
        });
        onSettingsUpdated(saved);
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setValidatingGame(false);
    }
  }

  function toggleTask(id: string) {
    if (installing) return;
    setTasks((prev) =>
      prev.map((item) =>
        item.id === id && item.status !== 'done'
          ? { ...item, enabled: !item.enabled }
          : item,
      ),
    );
  }

  async function runEssentialInstall() {
    if (!isTauriDesktop()) return;
    setInstalling(true);
    setError(null);
    setInstallLog([]);

    const queue = tasks.filter((t) => t.enabled && t.status !== 'done');
    for (const task of queue) {
      setTasks((prev) =>
        prev.map((item) =>
          item.id === task.id ? { ...item, status: 'running', detail: undefined } : item,
        ),
      );
      setInstallLog((prev) => [
        ...prev,
        `> ${pt ? task.labelPt : task.labelEn}...`,
      ]);

      try {
        if (
          task.id === 'agility-d3d12' ||
          task.id === 'nvidia-dlss' ||
          task.id === 'nvidia-streamline' ||
          task.id === 'amd-fsr'
        ) {
          const res = await stationApi.installOfficialSdk(targetSlug, task.id);
          const okCount = res.files.filter((f) => f.trusted).length;
          setInstallLog((prev) => [
            ...prev,
            ...res.log.slice(-3),
            `✔ ${okCount} DLL(s) verificadas`,
          ]);
          setTasks((prev) =>
            prev.map((item) =>
              item.id === task.id
                ? { ...item, status: 'done', detail: `${okCount} DLL(s) OK` }
                : item,
            ),
          );
        } else if (task.id === 'nv-profile') {
          const res = await stationApi.applyNvProfile(nvHeapMb);
          setInstallLog((prev) => [...prev, res.message]);
          setTasks((prev) =>
            prev.map((item) =>
              item.id === task.id
                ? {
                    ...item,
                    status: res.ok ? 'done' : res.nvidiaAvailable ? 'error' : 'skipped',
                    detail: res.message,
                  }
                : item,
            ),
          );
        } else if (task.id === 'mingit') {
          const res = await stationApi.installPortableMingit();
          setInstallLog((prev) => [...prev, ...res.log.slice(-2), `✔ ${res.installedPath}`]);
          setTasks((prev) =>
            prev.map((item) =>
              item.id === task.id
                ? { ...item, status: 'done', detail: res.versionTag ?? res.installedPath }
                : item,
            ),
          );
        } else if (task.id === 'rust') {
          const res = await stationApi.installPortableRust();
          setInstallLog((prev) => [...prev, ...res.log.slice(-2), `✔ ${res.installedPath}`]);
          setTasks((prev) =>
            prev.map((item) =>
              item.id === task.id
                ? { ...item, status: 'done', detail: res.installedPath }
                : item,
            ),
          );
        }
      } catch (err) {
        const msg = String(err);
        setInstallLog((prev) => [...prev, `✖ ${msg}`]);
        setTasks((prev) =>
          prev.map((item) =>
            item.id === task.id ? { ...item, status: 'error', detail: msg } : item,
          ),
        );
      }
    }

    try {
      const updatedTc = await stationApi.inspectPortableToolchain();
      setToolchain(updatedTc);
      await onRefresh();
    } catch {
      /* ignore refresh hiccup */
    } finally {
      setInstalling(false);
    }
  }

  async function finishWizard() {
    setFinishing(true);
    setError(null);
    try {
      if (isTauriDesktop()) {
        const saved = await stationApi.setFirstRunCompleted(true);
        onSettingsUpdated(saved);
        await onRefresh();
      } else {
        onSettingsUpdated({ ...state.settings, firstRunCompleted: true });
      }
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setFinishing(false);
    }
  }

  const selectedCount = tasks.filter((t) => t.enabled).length;
  const completedCount = tasks.filter(
    (t) => t.enabled && (t.status === 'done' || t.status === 'skipped'),
  ).length;
  const progressPct =
    selectedCount === 0 ? 0 : Math.round((completedCount / selectedCount) * 100);

  const mig = state.lastMigration;

  const stepsMeta = [
    { id: 1 as const, label: pt ? 'Boas-vindas' : 'Welcome' },
    { id: 2 as const, label: pt ? 'Pasta GTA VI' : 'GTA VI Folder' },
    { id: 3 as const, label: pt ? 'Componentes' : 'Components' },
    { id: 4 as const, label: pt ? 'Pronto' : 'Ready' },
  ];

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4 backdrop-blur-md">
      <div className="hive-panel relative flex max-h-[92vh] w-full max-w-3xl flex-col overflow-hidden rounded-3xl border border-white/20 shadow-2xl">
        {/* Header / Stepper */}
        <div className="hive-honeycomb-hero flex flex-wrap items-center justify-between gap-4 border-b border-white/10 px-6 py-5">
          <div className="relative z-10 flex items-center gap-3">
            <div className="flex h-11 w-11 items-center justify-center rounded-2xl border border-amber-300/45 bg-amber-400/20 shadow-lg">
              <Hexagon className="h-6 w-6 text-amber-300" />
            </div>
            <div>
              <div className="text-[10px] font-black uppercase tracking-widest text-amber-300">
                HiVE Station v{state.coreVersion}
              </div>
              <h1 className="text-lg font-black text-white">
                {pt ? 'Assistente de Configuração Inicial' : 'First-Run Setup Wizard'}
              </h1>
            </div>
          </div>

          <div className="relative z-10 flex items-center gap-2">
            {stepsMeta.map((s) => (
              <div
                key={s.id}
                className={`flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[10px] font-bold transition-all ${
                  step === s.id
                    ? 'bg-amber-400/25 text-amber-100 ring-1 ring-amber-300/60'
                    : step > s.id
                      ? 'bg-emerald-500/20 text-emerald-200'
                      : 'bg-white/5 text-slate-400'
                }`}
              >
                <span>{step > s.id ? '✔' : s.id}</span>
                <span className="hidden sm:inline">{s.label}</span>
              </div>
            ))}
            <button
              type="button"
              disabled={installing || finishing}
              onClick={finishWizard}
              className="ml-1 inline-flex items-center gap-1.5 rounded-full border border-emerald-400/45 bg-emerald-500/18 px-3.5 py-1.5 text-[11px] font-extrabold text-emerald-100 transition-colors hover:bg-emerald-500/28 disabled:opacity-45"
            >
              {finishing ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Rocket className="h-3.5 w-3.5" />
              )}
              {pt ? 'Pular e ir direto para a Biblioteca' : 'Skip straight to Library'}
            </button>
            {allowCloseWithoutCompleting && !installing && (
              <button
                type="button"
                aria-label="Fechar"
                onClick={onClose}
                className="ml-1 rounded-full p-1.5 text-slate-300 hover:bg-white/15 hover:text-white"
              >
                <X className="h-4 w-4" />
              </button>
            )}
          </div>
        </div>

        {/* Content */}
        <div className="min-h-0 flex-1 overflow-y-auto p-6 space-y-5">
          {error && (
            <div className="flex items-start gap-2 rounded-2xl border border-red-500/45 bg-red-500/15 px-4 py-3 text-xs text-red-100">
              <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-red-300" />
              <span>{error}</span>
            </div>
          )}

          {/* STEP 1: WELCOME + TERMS + MIGRATION SUMMARY */}
          {step === 1 && (
            <div className="space-y-4">
              <div>
                <h2 className="text-xl font-black text-white">
                  {pt
                    ? 'Bem-vindo ao HiVE Station!'
                    : 'Welcome to HiVE Station!'}
                </h2>
                <p className="mt-1.5 text-sm leading-relaxed text-slate-300">
                  {pt
                    ? 'Este assistente é totalmente opcional: você pode pular direto para a Biblioteca agora ou configurar tudo com 1 clique quando quiser. Nosso foco é simples — proteger você contra vulnerabilidades em ports e mods sem complicar sua experiência.'
                    : 'This setup wizard is completely optional: jump straight to your Library now or configure everything in 1 click whenever you like. Our focus is simple — keeping you protected against port and mod vulnerabilities without getting in your way.'}
                </p>
              </div>

              <div className="grid gap-3 sm:grid-cols-3">
                {[
                  {
                    icon: ShieldCheck,
                    color: 'text-emerald-300',
                    title: pt ? 'Proteção Contra Brechas' : 'Vulnerability Protection',
                    desc: pt
                      ? 'Scanner estático para ports/mods, quarentena automática e checagem SHA-256 + Authenticode.'
                      : 'Static scanner for ports/mods, automatic quarantine, and SHA-256 + Authenticode checks.',
                  },
                  {
                    icon: Sparkles,
                    color: 'text-amber-300',
                    title: pt ? 'Offline-First' : 'Offline-First',
                    desc: pt
                      ? 'Zero telemetria e zero download em segundo plano — a rede só roda quando você clica.'
                      : 'Zero telemetry and zero background downloads — network only runs when you click.',
                  },
                  {
                    icon: Cpu,
                    color: 'text-sky-300',
                    title: pt ? 'Zero Admin & Isolado' : 'Zero Admin & Isolated',
                    desc: pt
                      ? 'Tudo vive dentro de %LOCALAPPDATA%\\HiVE Station\\ com cache persistente entre updates.'
                      : 'Everything lives inside %LOCALAPPDATA%\\HiVE Station\\ with persistent cache across updates.',
                  },
                ].map(({ icon: Icon, color, title, desc }) => (
                  <div
                    key={title}
                    className="rounded-2xl border border-white/10 bg-black/30 p-4 space-y-1.5"
                  >
                    <Icon className={`h-5 w-5 ${color}`} />
                    <div className="text-xs font-bold text-white">{title}</div>
                    <p className="text-[11px] leading-relaxed text-slate-300">{desc}</p>
                  </div>
                ))}
              </div>

              {mig &&
                (mig.savesDiscovered > 0 ||
                  mig.legacyDirsCleaned.length > 0 ||
                  state.vaultStats.files > 0) && (
                  <div className="rounded-2xl border border-emerald-400/35 bg-emerald-500/10 p-4 text-xs text-emerald-100 space-y-1">
                    <div className="flex items-center gap-2 font-bold text-emerald-200">
                      <CheckCircle2 className="h-4 w-4" />
                      {pt ? 'Resumo da Migração de Saves' : 'Legacy Save Migration Summary'}
                    </div>
                    <p className="text-emerald-100/90">
                      {pt
                        ? `${mig.savesSha256Verified} save(s) verificado(s) com SHA-256 · ${state.vaultStats.files} arquivo(s) no Cofre · ${mig.legacyDirsCleaned.length} pasta(s) legada(s) limpa(s).`
                        : `${mig.savesSha256Verified} SHA-256 verified save(s) · ${state.vaultStats.files} file(s) in Vault · ${mig.legacyDirsCleaned.length} legacy folder(s) cleaned.`}
                    </p>
                  </div>
                )}

              <label className="flex cursor-pointer items-start gap-3 rounded-2xl border border-white/12 bg-black/25 p-4 text-xs text-slate-200 hover:border-amber-400/40">
                <input
                  type="checkbox"
                  checked={acceptedTerms}
                  onChange={(e) => setAcceptedTerms(e.target.checked)}
                  className="mt-0.5 h-4 w-4 accent-amber-400"
                />
                <span className="leading-relaxed">
                  {pt
                    ? 'Entendi que o HiVE Station não distribui arquivos de jogos, mantém tudo isolado em %LOCALAPPDATA%\\HiVE Station e ajuda a proteger meu PC verificando ports e mods antes de executar.'
                    : 'I understand HiVE Station does not distribute game files, keeps everything isolated inside %LOCALAPPDATA%\\HiVE Station, and helps protect my PC by checking ports and mods before launch.'}
                </span>
              </label>
            </div>
          )}

          {/* STEP 2: SELECT GTA VI FOLDER */}
          {step === 2 && (
            <div className="space-y-4">
              <div>
                <h2 className="text-xl font-black text-white">
                  {pt ? 'Localize sua pasta do GTA VI' : 'Locate your GTA VI folder'}
                </h2>
                <p className="mt-1.5 text-sm text-slate-300">
                  {pt
                    ? 'Selecione a pasta que contém o arquivo game_scarlett_master.exe. Se pular agora, o botão Jogar pedirá automaticamente depois.'
                    : 'Choose the folder containing game_scarlett_master.exe. If you skip now, clicking Play will prompt you automatically.'}
                </p>
              </div>

              <div className="flex flex-wrap gap-2">
                <input
                  type="text"
                  value={gameFolder}
                  onChange={(e) => setGameFolder(e.target.value)}
                  onBlur={() => {
                    if (gameFolder.trim()) validateGameFolder(gameFolder).catch(() => {});
                  }}
                  placeholder="D:\Games\GTA6"
                  className="min-w-0 flex-1 rounded-full border border-white/15 bg-black/40 px-4 py-2.5 font-mono text-xs text-slate-100 focus:border-amber-400/60 focus:outline-none"
                />
                <button
                  type="button"
                  disabled={validatingGame}
                  onClick={pickAndValidateGameFolder}
                  className="accent-btn inline-flex items-center gap-2 rounded-full px-5 py-2.5 text-xs font-extrabold disabled:opacity-50"
                >
                  {validatingGame ? (
                    <Loader2 className="h-4 w-4 animate-spin" />
                  ) : (
                    <FolderOpen className="h-4 w-4" />
                  )}
                  {pt ? 'Escolher pasta' : 'Browse folder'}
                </button>
              </div>

              {integrity && (
                <div
                  className={`rounded-2xl border p-4 text-xs font-mono ${
                    integrity.status === 'missing'
                      ? 'border-red-500/45 bg-red-500/15 text-red-100'
                      : 'border-emerald-400/40 bg-emerald-500/12 text-emerald-100'
                  }`}
                >
                  {integrity.status === 'missing' &&
                    (pt
                      ? '✖ game_scarlett_master.exe não encontrado nesta pasta.'
                      : '✖ game_scarlett_master.exe was not found in this folder.')}
                  {integrity.status === 'digest_computed_no_reference' &&
                    `✔ game_scarlett_master.exe ${pt ? 'validado! SHA-256:' : 'validated! SHA-256:'} ${integrity.actual.slice(0, 20)}…`}
                  {integrity.status === 'match' &&
                    `✔ ${pt ? 'Integridade confirmada! SHA-256:' : 'Integrity matched! SHA-256:'} ${integrity.digest.slice(0, 20)}…`}
                  {integrity.status === 'mismatch' &&
                    `⚠ ${pt ? 'Executável encontrado, mas SHA-256 diverge da referência.' : 'Executable found, but SHA-256 differs from reference.'}`}
                </div>
              )}
            </div>
          )}

          {/* STEP 3: ESSENTIAL COMPONENTS & TOOLCHAIN */}
          {step === 3 && (
            <div className="space-y-4">
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                  <h2 className="text-xl font-black text-white">
                    {pt
                      ? 'Componentes Essenciais & Ferramentas'
                      : 'Essential Components & Toolchain'}
                  </h2>
                  <p className="mt-1 text-xs text-slate-300">
                    {rig?.gpu
                      ? pt
                        ? `GPU detectada: ${rig.gpu} (${rig.gpuVendor})`
                        : `Detected GPU: ${rig.gpu} (${rig.gpuVendor})`
                      : pt
                        ? 'Marque os componentes oficiais que deseja instalar com 1 clique.'
                        : 'Select the official components to install with 1 click.'}
                  </p>
                </div>

                <button
                  type="button"
                  disabled={installing || selectedCount === 0}
                  onClick={runEssentialInstall}
                  className="accent-btn inline-flex items-center gap-2 rounded-full px-5 py-2 text-xs font-extrabold disabled:opacity-45"
                >
                  {installing ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Download className="h-3.5 w-3.5" />
                  )}
                  {installing
                    ? pt
                      ? 'Instalando…'
                      : 'Installing…'
                    : pt
                      ? 'Instalar tudo (1 clique)'
                      : 'Install all (1-click)'}
                </button>
              </div>

              {/* Progress bar */}
              <div className="space-y-1.5">
                <div className="flex justify-between text-[11px] font-semibold text-slate-300">
                  <span>
                    {pt ? 'Progresso da preparação' : 'Setup progress'}
                  </span>
                  <span>
                    {completedCount}/{selectedCount} ({progressPct}%)
                  </span>
                </div>
                <div className="h-2.5 w-full overflow-hidden rounded-full bg-black/50 ring-1 ring-white/10">
                  <div
                    className="h-full rounded-full bg-gradient-to-r from-amber-500 via-yellow-300 to-emerald-400 transition-all duration-300"
                    style={{ width: `${progressPct}%` }}
                  />
                </div>
              </div>

              {/* Checklist */}
              <div className="space-y-2">
                {tasks.map((task) => (
                  <label
                    key={task.id}
                    className={`flex items-center justify-between gap-3 rounded-2xl border p-3.5 text-xs transition-colors ${
                      task.status === 'done'
                        ? 'border-emerald-400/35 bg-emerald-500/10'
                        : task.status === 'error'
                          ? 'border-red-500/40 bg-red-500/10'
                          : task.enabled
                            ? 'border-amber-400/30 bg-black/30'
                            : 'border-white/10 bg-black/20 opacity-75'
                    }`}
                  >
                    <div className="flex min-w-0 items-start gap-3">
                      <input
                        type="checkbox"
                        checked={task.enabled}
                        disabled={installing || task.status === 'done'}
                        onChange={() => toggleTask(task.id)}
                        className="mt-0.5 h-4 w-4 accent-amber-400"
                      />
                      <div className="min-w-0">
                        <div className="font-bold text-white">
                          {pt ? task.labelPt : task.labelEn}
                        </div>
                        <div className="mt-0.5 text-[11px] text-slate-300">
                          {pt ? task.descPt : task.descEn}
                        </div>
                        {task.detail && (
                          <div className="mt-0.5 truncate font-mono text-[10px] text-slate-400">
                            {task.detail}
                          </div>
                        )}
                      </div>
                    </div>

                    <div className="flex shrink-0 items-center gap-2">
                      {task.id === 'nv-profile' && (
                        <select
                          value={nvHeapMb}
                          disabled={installing || task.status === 'done'}
                          onClick={(e) => e.stopPropagation()}
                          onChange={(e) => setNvHeapMb(Number(e.target.value))}
                          className="rounded-full border border-white/20 bg-slate-950 px-2.5 py-1 text-[11px] font-bold text-slate-100"
                        >
                          {[512, 1024, 1536, 2048, 3072, 4096].map((mb) => (
                            <option key={mb} value={mb}>
                              {mb} MB{mb === 1024 ? (pt ? ' (Padrão)' : ' (Default)') : ''}
                            </option>
                          ))}
                        </select>
                      )}
                      {task.status === 'running' && (
                        <Loader2 className="h-4 w-4 animate-spin text-amber-300" />
                      )}
                      {task.status === 'done' && (
                        <span className="rounded-full bg-emerald-500/25 px-2.5 py-0.5 text-[10px] font-bold text-emerald-200">
                          OK
                        </span>
                      )}
                      {task.status === 'skipped' && (
                        <span className="rounded-full bg-white/10 px-2.5 py-0.5 text-[10px] font-bold text-slate-300">
                          {pt ? 'Pulado' : 'Skipped'}
                        </span>
                      )}
                      {task.status === 'error' && (
                        <span className="rounded-full bg-red-500/25 px-2.5 py-0.5 text-[10px] font-bold text-red-200">
                          {pt ? 'Falhou' : 'Failed'}
                        </span>
                      )}
                    </div>
                  </label>
                ))}
              </div>

              {installLog.length > 0 && (
                <pre className="max-h-32 overflow-auto rounded-2xl border border-white/10 bg-black/60 p-3 font-mono text-[10px] leading-relaxed text-slate-300">
                  {installLog.join('\n')}
                </pre>
              )}
            </div>
          )}

          {/* STEP 4: READY TO PLAY */}
          {step === 4 && (
            <div className="flex flex-col items-center justify-center py-6 text-center space-y-4">
              <div className="flex h-16 w-16 items-center justify-center rounded-3xl border border-emerald-300/45 bg-emerald-500/20 shadow-lg shadow-emerald-500/20">
                <Rocket className="h-8 w-8 text-emerald-300" />
              </div>
              <div>
                <h2 className="text-2xl font-black text-white">
                  {pt ? 'Tudo pronto para jogar!' : 'Ready to Play!'}
                </h2>
                <p className="mt-2 max-w-md text-sm text-slate-300">
                  {pt
                    ? 'Seu HiVE Station está configurado e isolado. Você pode reabrir este assistente a qualquer momento em Configurações.'
                    : 'Your HiVE Station is configured and isolated. You can re-open this wizard anytime from Settings.'}
                </p>
              </div>

              <div className="grid w-full max-w-lg gap-2.5 sm:grid-cols-3 text-left text-xs">
                <div className="rounded-2xl border border-white/10 bg-black/30 p-3.5">
                  <FolderOpen className="mb-1 h-4 w-4 text-amber-300" />
                  <div className="font-bold text-white">{pt ? 'Pasta GTA VI' : 'GTA VI Folder'}</div>
                  <div className="mt-0.5 truncate text-[11px] text-slate-400">
                    {gameFolder.trim() || state.settings.gameFolder || (pt ? 'Definir ao jogar' : 'Set on Play')}
                  </div>
                </div>
                <div className="rounded-2xl border border-white/10 bg-black/30 p-3.5">
                  <Wrench className="mb-1 h-4 w-4 text-sky-300" />
                  <div className="font-bold text-white">Toolchain</div>
                  <div className="mt-0.5 text-[11px] text-slate-400">
                    Git: {toolchain?.hasGit ? 'OK' : '—'} · Rust: {toolchain?.hasRust ? 'OK' : '—'}
                  </div>
                </div>
                <div className="rounded-2xl border border-white/10 bg-black/30 p-3.5">
                  <CheckCircle2 className="mb-1 h-4 w-4 text-emerald-300" />
                  <div className="font-bold text-white">{pt ? 'Componentes' : 'Components'}</div>
                  <div className="mt-0.5 text-[11px] text-slate-400">
                    {tasks.filter((t) => t.status === 'done').length} {pt ? 'prontos' : 'ready'}
                  </div>
                </div>
              </div>
            </div>
          )}
        </div>

        {/* Footer navigation */}
        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-white/10 bg-black/30 px-6 py-4">
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={step === 1 || installing}
              onClick={() => setStep((prev) => Math.max(1, prev - 1) as 1 | 2 | 3 | 4)}
              className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-white/8 px-4 py-2 text-xs font-semibold text-slate-200 hover:bg-white/15 disabled:opacity-35"
            >
              <ArrowLeft className="h-3.5 w-3.5" />
              {pt ? 'Voltar' : 'Back'}
            </button>

            {step < 4 && (
              <button
                type="button"
                disabled={installing || finishing}
                onClick={finishWizard}
                className="inline-flex items-center gap-1.5 rounded-full border border-emerald-400/35 bg-emerald-500/12 px-4 py-2 text-xs font-bold text-emerald-200 hover:bg-emerald-500/22 disabled:opacity-45"
              >
                {pt ? 'Pular e ir direto para a Biblioteca' : 'Skip straight to Library'}
              </button>
            )}
          </div>

          {step < 4 ? (
            <button
              type="button"
              disabled={(step === 1 && !acceptedTerms) || installing}
              onClick={() => setStep((prev) => Math.min(4, prev + 1) as 1 | 2 | 3 | 4)}
              className="accent-btn inline-flex items-center gap-1.5 rounded-full px-6 py-2 text-xs font-extrabold disabled:opacity-40"
            >
              {pt ? 'Continuar' : 'Continue'}
              <ArrowRight className="h-3.5 w-3.5" />
            </button>
          ) : (
            <button
              type="button"
              disabled={finishing}
              onClick={finishWizard}
              className="accent-btn inline-flex items-center gap-2 rounded-full px-6 py-2 text-xs font-extrabold disabled:opacity-50"
            >
              {finishing ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Rocket className="h-3.5 w-3.5" />
              )}
              {pt ? 'Entrar no HiVE Station' : 'Enter HiVE Station'}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}

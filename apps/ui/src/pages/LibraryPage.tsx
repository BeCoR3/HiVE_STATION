import {
  Activity,
  CheckCircle2,
  CloudDownload,
  Copy,
  Cpu,
  Database,
  Download,
  ExternalLink,
  FolderOpen,
  FolderSync,
  Gauge,
  Keyboard,
  Loader2,
  Lock,
  Play,
  RefreshCw,
  Search,
  ShieldAlert,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  Square,
  Star,
  Terminal,
  Trash2,
  Wrench,
  X,
  Zap,
} from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { isTauriDesktop, stationApi } from '../api/station';
import { AmdBadge, EloCrest, NvidiaBadge, eloName } from '../components/Icons';
import { PlateEffectLayer, resolvePortEffectVariant } from '../components/PlateEffectLayer';
import { InfoTip } from '../components/InfoTip';
import type { Lang } from '../i18n/strings';
import { t } from '../i18n/strings';
import type {
  AppSettings,
  BootstrapState,
  DiagnosticsReport,
  KeybindRow,
  NvProfileStatus,
  OfficialSdkTransparencyInfo,
  PortLaunchOptions,
  PortRuntimeCard,
  PrecompileProgress,
  PrecompileResult,
  ScanReport,
  Severity,
  SmartPresetPlan,
  SmartPresetProfile,
  ToolchainReport,
} from '../types/station';

type BuildTab = 'overview' | 'graphics' | 'sdks' | 'security';

interface LibraryPageProps {
  state: BootstrapState;
  lang: Lang;
  onRefresh: () => Promise<void>;
  onStateReplaced: (next: BootstrapState) => void;
  onSettingsUpdated: (settings: AppSettings) => void;
  onGameRunningChange?: (running: boolean) => void;
}

const BASIC_INI_KEYS = [
  'resolution',
  'upscaler',
  'upscaler_mode',
  'upscaler_sharpening',
  'frame_generation',
  'frame_generator',
  'reflex',
  'texture_detail',
  'graphics_quality_preset',
  'frame_rate',
  'taa',
  'motion_blur',
];

export function LibraryPage({
  state,
  lang,
  onRefresh,
  onStateReplaced,
  onSettingsUpdated,
  onGameRunningChange,
}: LibraryPageProps) {
  const copy = t(lang);
  const [query, setQuery] = useState('');
  const [selectedSlug, setSelectedSlug] = useState<string>(
    state.ports[0]?.entry.slug ?? 'hivequeen-victory',
  );
  const [activeTab, setActiveTab] = useState<BuildTab>('overview');
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [runningGame, setRunningGame] = useState<{ slug: string; pid: number } | null>(null);

  // Per-build rich tools state
  const [scanReport, setScanReport] = useState<ScanReport | null>(null);
  const [actionLog, setActionLog] = useState<string[]>([]);
  const [opsLog, setOpsLog] = useState<string[]>([]);
  const [gameLog, setGameLog] = useState<string[]>([]);
  const [logFilter, setLogFilter] = useState<'all' | 'game' | 'ops'>('all');
  const [copiedLog, setCopiedLog] = useState(false);
  const [iniValues, setIniValues] = useState<Record<string, string>>({});
  const [iniFilter, setIniFilter] = useState('');
  const [showAdvancedIni, setShowAdvancedIni] = useState(false);
  const [presetPreview, setPresetPreview] = useState<SmartPresetPlan | null>(null);
  const [diagReport, setDiagReport] = useState<DiagnosticsReport | null>(null);
  const [toolchain, setToolchain] = useState<ToolchainReport | null>(null);
  const [sdkModal, setSdkModal] = useState<OfficialSdkTransparencyInfo | null>(null);
  const [nvStatus, setNvStatus] = useState<NvProfileStatus | null>(null);
  const [nvHeapMb, setNvHeapMb] = useState<number>(1024);
  const [precompileResult, setPrecompileResult] = useState<PrecompileResult | null>(null);
  const [precompileProgress, setPrecompileProgress] = useState<PrecompileProgress | null>(null);
  const [launchOpts, setLaunchOpts] = useState<PortLaunchOptions>({
    extraArgs: '',
    envVars: {},
    hdr10: false,
    turboShaderPrecompile: false,
  });
  const [envText, setEnvText] = useState('');
  const [keybinds, setKeybinds] = useState<KeybindRow[]>([]);
  const [showKeybinds, setShowKeybinds] = useState(false);

  const [ratings, setRatings] = useState<Record<string, number>>(() => {
    try {
      return JSON.parse(localStorage.getItem('hive-local-ratings') ?? '{}') as Record<
        string,
        number
      >;
    } catch {
      return {};
    }
  });

  const filteredPorts = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return state.ports;
    return state.ports.filter(
      (card) =>
        card.entry.name.toLowerCase().includes(q) ||
        card.entry.slug.toLowerCase().includes(q),
    );
  }, [query, state.ports]);

  const selected: PortRuntimeCard | undefined =
    state.ports.find((p) => p.entry.slug === selectedSlug) ?? state.ports[0];

  useEffect(() => {
    setScanReport(null);
    setActionLog([]);
    setStatusMessage(null);
    setErrorMessage(null);
    setPresetPreview(null);
    setDiagReport(null);
    setPrecompileResult(null);
    setPrecompileProgress(null);
    if (!selected || selected.entry.quarantined) {
      setIniValues({});
      setGameLog([]);
      setOpsLog([]);
      return;
    }
    if (selected.hasExistingSettingsIni) {
      stationApi
        .readPortSettings(selected.entry.slug)
        .then(setIniValues)
        .catch(() => setIniValues({}));
    } else {
      setIniValues({});
    }
    stationApi
      .readPortLog(selected.entry.slug, 250)
      .then(setGameLog)
      .catch(() => setGameLog([]));
    stationApi
      .readPortOpsLog(selected.entry.slug, 250)
      .then(setOpsLog)
      .catch(() => setOpsLog([]));
    if (isTauriDesktop()) {
      stationApi
        .getPortLaunchOptions(selected.entry.slug)
        .then((opts) => {
          setLaunchOpts(opts);
          setEnvText(
            Object.entries(opts.envVars)
              .map(([k, v]) => `${k}=${v}`)
              .join('\n'),
          );
        })
        .catch(() => {});
      stationApi
        .loadPortKeybinds(selected.entry.slug)
        .then(setKeybinds)
        .catch(() => setKeybinds([]));
    }
  }, [selected?.entry.slug, selected?.hasExistingSettingsIni]);

  // Live PID monitor + auto-tailing game log while a build is running
  useEffect(() => {
    if (!runningGame || !isTauriDesktop()) return;
    let cancelled = false;
    const timer = window.setInterval(async () => {
      try {
        const [alive, latestLog] = await Promise.all([
          stationApi.checkProcessRunning(runningGame.pid),
          stationApi.readPortLog(runningGame.slug, 250),
        ]);
        if (cancelled) return;
        if (selected?.entry.slug === runningGame.slug) {
          setGameLog(latestLog);
        }
        if (!alive) {
          setRunningGame(null);
          const latestOps = await stationApi
            .readPortOpsLog(runningGame.slug, 250)
            .catch(() => [] as string[]);
          if (selected?.entry.slug === runningGame.slug) {
            setOpsLog(latestOps);
          }
          const fatalLine = [...latestLog]
            .reverse()
            .map((l) => l.trim())
            .find(
              (l) =>
                l.includes('Error:') ||
                l.includes('ERROR') ||
                l.includes('fatal') ||
                l.includes('panicked'),
            );
          if (fatalLine) {
            setErrorMessage(`O jogo encerrou: ${fatalLine}`);
          } else {
            setStatusMessage('Sessão do jogo finalizada.');
          }
        }
      } catch {
        /* ignore transient poll error */
      }
    }, 1800);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [runningGame, selected?.entry.slug]);

  useEffect(() => {
    onGameRunningChange?.(runningGame !== null);
    return () => {
      onGameRunningChange?.(false);
    };
  }, [runningGame, onGameRunningChange]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    stationApi
      .listenPrecompileProgress((p) => {
        if (!active) return;
        if (!selected || p.slug === selected.entry.slug) {
          setPrecompileProgress(p);
        }
      })
      .then((fn) => {
        if (active) {
          unlisten = fn;
        } else {
          fn();
        }
      })
      .catch(() => {});
    return () => {
      active = false;
      unlisten?.();
    };
  }, [selected?.entry.slug]);

  useEffect(() => {
    if (activeTab === 'sdks' && isTauriDesktop() && !nvStatus) {
      stationApi
        .queryNvProfile()
        .then(setNvStatus)
        .catch(() => {});
    }
  }, [activeTab, nvStatus]);

  async function ensureGameFolder(): Promise<AppSettings | null> {
    let activeSettings = state.settings;
    if (!activeSettings.gameFolder || !activeSettings.gameFolder.trim()) {
      const picked = await stationApi.pickFolder(
        lang === 'pt-BR'
          ? 'Selecione a pasta do GTA VI (contendo game_scarlett_master.exe)'
          : 'Select GTA VI folder (containing game_scarlett_master.exe)',
      );
      if (!picked) return null;
      const check = await stationApi.verifyGameIntegrity(
        picked,
        activeSettings.trustedGameSha256,
      );
      if (check.status === 'missing') {
        throw new Error(
          lang === 'pt-BR'
            ? 'game_scarlett_master.exe não encontrado na pasta selecionada.'
            : 'game_scarlett_master.exe was not found in the selected folder.',
        );
      }
      activeSettings = await stationApi.saveSettings({
        ...activeSettings,
        gameFolder: picked,
      });
      onSettingsUpdated(activeSettings);
    }
    return activeSettings;
  }

  async function handlePlayClick(slug: string) {
    const activeSettings = await ensureGameFolder();
    if (!activeSettings) return;

    const res = await stationApi.launchPort(slug);
    setRunningGame({ slug, pid: res.pid });
    const latest = await stationApi.readPortLog(slug, 250).catch(() => [] as string[]);
    setGameLog(latest);
    setStatusMessage(`Jogo em execução (PID ${res.pid}) · Log: ${res.logFile}`);
  }

  async function handlePrecompileClick(slug: string) {
    const activeSettings = await ensureGameFolder();
    if (!activeSettings) return;

    setPrecompileResult(null);
    setPrecompileProgress({
      slug,
      current: null,
      total: null,
      percent: null,
      line:
        lang === 'pt-BR'
          ? 'Iniciando compilador offline de pipelines…'
          : 'Starting offline pipeline compiler…',
    });
    try {
      const res = await stationApi.precompilePortPipelines(slug);
      setPrecompileResult(res);
      setActionLog(res.log);
      if (res.ok) {
        setPrecompileProgress((prev) => ({
          slug,
          current: prev?.total ?? prev?.current ?? null,
          total: prev?.total ?? null,
          percent: 100,
          line: res.message,
        }));
        setStatusMessage(res.message);
      } else {
        setErrorMessage(res.message);
      }
    } finally {
      if (busyAction !== 'precompile') {
        setPrecompileProgress((prev) => (prev?.percent === 100 ? prev : null));
      }
    }
  }

  async function saveLaunchOptionsForPort(slug: string) {
    const parsedEnv: Record<string, string> = {};
    for (const rawLine of envText.split(/\r?\n/)) {
      const line = rawLine.trim();
      if (!line || line.startsWith('#')) continue;
      const eq = line.indexOf('=');
      if (eq <= 0) continue;
      const key = line.slice(0, eq).trim();
      const val = line.slice(eq + 1).trim();
      if (key) parsedEnv[key] = val;
    }
    const next: PortLaunchOptions = {
      ...launchOpts,
      envVars: parsedEnv,
    };
    const saved = await stationApi.savePortLaunchOptions(slug, next);
    setLaunchOpts(saved);
    setStatusMessage(
      lang === 'pt-BR'
        ? 'Opções de inicialização salvas para esta build.'
        : 'Launch options saved for this build.',
    );
  }

  async function runAction(label: string, fn: () => Promise<void>) {
    setBusyAction(label);
    setErrorMessage(null);
    setStatusMessage(null);
    try {
      await fn();
      if (selected && !selected.entry.quarantined) {
        const [gLog, oLog] = await Promise.all([
          stationApi.readPortLog(selected.entry.slug, 250).catch(() => [] as string[]),
          stationApi.readPortOpsLog(selected.entry.slug, 250).catch(() => [] as string[]),
        ]);
        setGameLog(gLog);
        setOpsLog(oLog);
      }
      await onRefresh();
    } catch (err) {
      setErrorMessage(String(err));
      if (selected && !selected.entry.quarantined) {
        const [gLog, oLog] = await Promise.all([
          stationApi.readPortLog(selected.entry.slug, 250).catch(() => [] as string[]),
          stationApi.readPortOpsLog(selected.entry.slug, 250).catch(() => [] as string[]),
        ]);
        setGameLog(gLog);
        setOpsLog(oLog);
      }
    } finally {
      setBusyAction(null);
    }
  }

  function setLocalRating(slug: string, stars: number) {
    const next = { ...ratings, [slug]: stars };
    setRatings(next);
    try {
      localStorage.setItem('hive-local-ratings', JSON.stringify(next));
    } catch {
      /* ignore */
    }
  }

  const visibleIniSettings = useMemo(() => {
    const q = iniFilter.trim().toLowerCase();
    return state.settingCatalog.filter((s) => {
      if (!showAdvancedIni && !q && !BASIC_INI_KEYS.includes(s.key)) {
        return false;
      }
      if (!q) return true;
      return (
        s.label.toLowerCase().includes(q) ||
        s.key.toLowerCase().includes(q) ||
        s.section.toLowerCase().includes(q)
      );
    });
  }, [iniFilter, showAdvancedIni, state.settingCatalog]);

  const { officialPorts, portwatchPorts, quarantinedPorts } = useMemo(() => {
    const official: PortRuntimeCard[] = [];
    const pw: PortRuntimeCard[] = [];
    const quar: PortRuntimeCard[] = [];
    for (const card of filteredPorts) {
      if (card.entry.quarantined) quar.push(card);
      else if (card.entry.officialLocked) official.push(card);
      else pw.push(card);
    }
    return { officialPorts: official, portwatchPorts: pw, quarantinedPorts: quar };
  }, [filteredPorts]);

  function cardRankStyle(card: PortRuntimeCard): string {
    switch (card.entry.tier) {
      case 'hive':
        if (card.entry.rank === 2) return 'rank-plate plate-hive-cryo';
        if (card.entry.rank === 3) return 'rank-plate plate-hive-ruby';
        return 'rank-plate plate-hive';
      case 'emerald':
        return 'rank-plate plate-emerald';
      case 'platinum':
        return 'rank-plate plate-platinum';
      case 'gold':
        return 'rank-plate plate-gold';
      case 'silver':
        return 'rank-plate plate-silver';
      case 'bronze':
        return 'rank-plate plate-bronze';
      case 'quarantined':
        return 'rank-plate plate-quarantined';
      case 'unranked':
      default:
        return 'border border-white/10 bg-slate-900/65 hover:border-white/20 hover:bg-slate-800/70 transition-colors';
    }
  }

  function heroRankStyle(card: PortRuntimeCard): string {
    if (card.entry.tier === 'hive') {
      if (card.entry.rank === 2) return 'hive-cryo-hero';
      if (card.entry.rank === 3) return 'hive-ruby-hero';
      return 'hive-honeycomb-hero';
    }
    if (card.entry.tier === 'unranked') return 'hive-panel';
    return cardRankStyle(card);
  }

  function rankPowerPercent(card: PortRuntimeCard): number {
    if (card.entry.quarantined) return 100;
    if (card.entry.metrics.progressRtOff) {
      return Math.max(30, Math.min(100, Math.round(card.entry.metrics.progressRtOff)));
    }
    if (card.entry.tier === 'hive') return 96;
    return Math.max(45, 95 - card.entry.rank * 5);
  }

  function rankPowerBarGradient(card: PortRuntimeCard): string {
    switch (card.entry.tier) {
      case 'hive':
        if (card.entry.rank === 2) return 'from-fuchsia-500 via-violet-400 to-cyan-300';
        if (card.entry.rank === 3) return 'from-rose-500 via-orange-400 to-amber-300';
        return 'from-amber-500 via-yellow-300 to-sky-400';
      case 'emerald':
        return 'from-emerald-500 via-emerald-300 to-teal-300';
      case 'platinum':
        return 'from-cyan-500 via-teal-300 to-sky-300';
      case 'gold':
        return 'from-yellow-500 via-amber-300 to-orange-400';
      case 'silver':
        return 'from-slate-400 via-slate-100 to-slate-300';
      case 'bronze':
        return 'from-orange-600 via-amber-400 to-orange-300';
      case 'quarantined':
        return 'from-red-600 via-rose-500 to-red-400';
      default:
        return 'from-slate-600 to-slate-500';
    }
  }

  function hiveMiniBadgeStyle(rank: number): string {
    if (rank === 2) return 'bg-fuchsia-500/25 text-fuchsia-100';
    if (rank === 3) return 'bg-rose-500/25 text-rose-100';
    return 'bg-amber-400/25 text-amber-100';
  }

  function renderCompactCard(card: PortRuntimeCard) {
    const isSelected = selected?.entry.slug === card.entry.slug;
    const isUnranked = card.entry.tier === 'unranked';
    const powerPct = rankPowerPercent(card);
    const effectVariant = resolvePortEffectVariant(card.entry.tier, card.entry.rank);
    const activeRing =
      card.entry.tier === 'hive' && card.entry.rank === 2
        ? 'ring-2 ring-fuchsia-300/90 shadow-md'
        : card.entry.tier === 'hive' && card.entry.rank === 3
          ? 'ring-2 ring-rose-300/90 shadow-md'
          : 'ring-2 ring-amber-300/90 shadow-md';

    return (
      <button
        key={card.entry.slug}
        type="button"
        onClick={() => setSelectedSlug(card.entry.slug)}
        className={`group w-full rounded-lg px-2 py-1.5 text-left ${cardRankStyle(card)} ${
          isSelected ? activeRing : ''
        }`}
      >
        {!isUnranked && isSelected && <PlateEffectLayer variant={effectVariant} />}

        <div className="relative z-10 flex items-center gap-2">
          <EloCrest
            tier={card.entry.tier}
            rank={card.entry.rank}
            lang={lang}
            size="xs"
            showLabel={false}
          />
          <div className="min-w-0 flex-1">
            <div className="flex items-center justify-between gap-1">
              <div className="marquee-wrap min-w-0 flex-1">
                <span className="marquee-text text-[11px] leading-tight font-bold text-white">
                  {card.entry.name}
                </span>
              </div>
              {card.entry.metrics.progressRtOff != null && !card.entry.quarantined && (
                <span className="shrink-0 font-mono text-[9.5px] font-bold text-slate-300">
                  {card.entry.metrics.progressRtOff.toFixed(1)}%
                </span>
              )}
            </div>

            <div className="mt-0.5 flex items-center justify-between gap-1">
              <div className="flex min-w-0 items-center gap-1">
                {!isUnranked && (
                  <span
                    className={`truncate rounded-full px-1.5 py-0 text-[7.5px] font-extrabold uppercase tracking-wider ${
                      card.entry.tier === 'hive'
                        ? hiveMiniBadgeStyle(card.entry.rank)
                        : card.entry.tier === 'emerald'
                          ? 'bg-emerald-500/25 text-emerald-100'
                          : card.entry.tier === 'platinum'
                            ? 'bg-cyan-500/20 text-cyan-100'
                            : card.entry.tier === 'gold'
                              ? 'bg-yellow-500/20 text-yellow-100'
                              : card.entry.tier === 'quarantined'
                                ? 'bg-red-500/25 text-red-100'
                                : 'bg-white/10 text-slate-200'
                    }`}
                  >
                    {eloName(card.entry.tier, card.entry.rank, lang)}
                  </span>
                )}
                {!card.entry.quarantined && card.executable && (
                  <span className="shrink-0 rounded-full bg-emerald-500/25 px-1 py-0 text-[7.5px] font-bold text-emerald-200">
                    {copy.installedBadge}
                  </span>
                )}
              </div>

              <div className="flex shrink-0 items-center gap-0.5">
                {card.entry.supportsNvidia && <NvidiaBadge compact />}
                {card.entry.supportsAmd && <AmdBadge compact />}
              </div>
            </div>
          </div>
        </div>

        {!isUnranked && (
          <div className="relative z-10 mt-1 h-[3px] w-full overflow-hidden rounded-full bg-black/45">
            <div
              className={`power-bar-fill h-full rounded-full bg-gradient-to-r ${rankPowerBarGradient(card)}`}
              style={{ width: `${powerPct}%` }}
            />
          </div>
        )}
      </button>
    );
  }

  function severityStyle(sev: Severity): string {
    switch (sev) {
      case 'critical':
        return 'border-red-500/50 bg-red-500/15 text-red-200';
      case 'high':
        return 'border-amber-500/50 bg-amber-500/15 text-amber-200';
      case 'medium':
        return 'border-sky-500/50 bg-sky-500/15 text-sky-200';
    }
  }

  function severityLabel(sev: Severity): string {
    switch (sev) {
      case 'critical':
        return copy.auditCritical;
      case 'high':
        return copy.auditHigh;
      case 'medium':
        return copy.auditMedium;
    }
  }

  async function changeConsoleMode(mode: 'series-x' | 'series-s') {
    const next = await stationApi.saveSettings({ ...state.settings, consoleMode: mode });
    onSettingsUpdated(next);
  }

  const buildTabs: Array<{ id: BuildTab; label: string; icon: typeof Sparkles }> = [
    {
      id: 'overview',
      label: lang === 'pt-BR' ? 'Visão Geral' : 'Overview',
      icon: Sparkles,
    },
    {
      id: 'graphics',
      label: lang === 'pt-BR' ? 'Gráficos F10 & Presets' : 'F10 Graphics & Presets',
      icon: SlidersHorizontal,
    },
    {
      id: 'sdks',
      label: lang === 'pt-BR' ? 'SDKs & Performance' : 'SDKs & Performance',
      icon: Gauge,
    },
    {
      id: 'security',
      label: lang === 'pt-BR' ? 'Segurança & Logs' : 'Security & Logs',
      icon: Terminal,
    },
  ];

  return (
    <div className="flex h-full min-h-0">
      {/* Left Compact Ranked Elo Column */}
      <section className="flex w-[268px] shrink-0 flex-col border-r border-white/10 bg-black/20 backdrop-blur-md">
        <div className="border-b border-white/10 p-2.5">
          <div className="relative">
            <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3 w-3 -translate-y-1/2 text-slate-400" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={copy.searchPlaceholder}
              className="w-full rounded-full border border-white/12 bg-black/35 py-1.5 pl-8 pr-3 text-[11px] text-slate-100 placeholder:text-slate-500 focus:border-amber-400/55 focus:outline-none"
            />
          </div>
        </div>

        <div className="flex-1 space-y-2.5 overflow-y-auto p-2">
          {/* SECTION 1: OFFICIAL Top-3 HiVE EDITION BUILDS (Strictly separated) */}
          {officialPorts.length > 0 && (
            <div className="space-y-1">
              <div className="flex items-center justify-between px-1">
                <span className="inline-flex items-center gap-1 text-[9.5px] font-black uppercase tracking-widest text-amber-300">
                  <Zap className="h-2.5 w-2.5" />
                  HiVE EDITION · Top 3
                </span>
                <span className="text-[8.5px] font-semibold text-amber-200/75">0 brechas</span>
              </div>
              <div className="space-y-1">{officialPorts.map(renderCompactCard)}</div>
            </div>
          )}

          {/* VISUAL SEPARATOR + PORTWATCH VI HEADER WITH MANUAL REFRESH */}
          {portwatchPorts.length > 0 && (
            <div className="space-y-1 border-t border-white/12 pt-2.5">
              <div className="flex items-center justify-between px-1">
                <div>
                  <div className="text-[9.5px] font-black uppercase tracking-widest text-slate-300">
                    PortWatch VI · Comunidade
                  </div>
                  <div className="text-[8.5px] text-slate-500">
                    {state.portwatchSource} · {state.portwatchUpdatedAt.slice(0, 10)}
                  </div>
                </div>
                <button
                  type="button"
                  title="Atualizar ranking ao vivo do PortWatch VI (clique manual)"
                  disabled={busyAction !== null}
                  onClick={() =>
                    runAction('portwatch', async () => {
                      const updated = await stationApi.refreshPortwatch();
                      onStateReplaced(updated);
                      setStatusMessage(
                        `PortWatch VI atualizado (${updated.portwatchUpdatedAt.slice(0, 10)}).`,
                      );
                    })
                  }
                  className="inline-flex items-center gap-1 rounded-full border border-white/15 bg-white/8 px-2 py-0.5 text-[9px] font-bold text-slate-200 transition-colors hover:border-emerald-400/50 hover:text-emerald-200 disabled:opacity-40"
                >
                  <RefreshCw
                    className={`h-2.5 w-2.5 ${busyAction === 'portwatch' ? 'animate-spin' : ''}`}
                  />
                  Sync
                </button>
              </div>
              <div className="space-y-1">{portwatchPorts.map(renderCompactCard)}</div>
            </div>
          )}

          {/* SECTION 3: QUARANTINE SEPARATOR */}
          {quarantinedPorts.length > 0 && (
            <div className="space-y-1 border-t border-red-500/25 pt-2.5">
              <div className="px-1 text-[9.5px] font-black uppercase tracking-widest text-red-400">
                Quarentena
              </div>
              <div className="space-y-1">{quarantinedPorts.map(renderCompactCard)}</div>
            </div>
          )}
        </div>
      </section>

      {/* Right Full-Width Gamer Build Workspace */}
      {selected && (
        <section className="flex-1 overflow-y-auto p-6">
          <div className="mx-auto max-w-5xl space-y-5">
            {/* WIDE E-SPORTS HERO BANNER (with distinct Top-3 HiVE effects & rotating aura) */}
            <div className={`rounded-3xl p-6 ${heroRankStyle(selected)}`}>
              <PlateEffectLayer
                variant={resolvePortEffectVariant(selected.entry.tier, selected.entry.rank)}
                hero
              />
              <div className="relative z-10 space-y-4">
                {/* Row 1: Elo Crest + Wide Title + Badges */}
                <div className="flex flex-wrap items-center justify-between gap-4">
                  <div className="flex min-w-0 items-center gap-4">
                    <EloCrest
                      tier={selected.entry.tier}
                      rank={selected.entry.rank}
                      lang={lang}
                      size="lg"
                      showLabel={false}
                    />
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <h1 className="text-2xl font-black tracking-tight text-white">
                          {selected.entry.name}
                        </h1>
                        <EloCrest
                          tier={selected.entry.tier}
                          rank={selected.entry.rank}
                          lang={lang}
                          size="sm"
                          showLabel={true}
                        />
                      </div>
                      <p className="mt-1.5 max-w-3xl text-sm leading-relaxed text-slate-200/90">
                        {lang === 'pt-BR' ? selected.entry.summaryPt : selected.entry.summaryEn}
                      </p>
                    </div>
                  </div>

                  <div className="flex items-center gap-2">
                    {selected.entry.supportsNvidia && <NvidiaBadge />}
                    {selected.entry.supportsAmd && <AmdBadge />}
                  </div>
                </div>

                {/* Row 2: Dedicated Action Bar (never squishes the title!) */}
                <div className="flex flex-wrap items-center justify-between gap-3 border-t border-white/10 pt-4">
                  <div className="flex flex-wrap items-center gap-2">
                    {!selected.entry.quarantined && (
                      <>
                        {runningGame?.slug === selected.entry.slug ? (
                          <button
                            type="button"
                            onClick={() =>
                              runAction('stop', async () => {
                                await stationApi.stopRunningPort(runningGame.pid);
                                setRunningGame(null);
                                setStatusMessage('Processo do jogo encerrado com segurança.');
                              })
                            }
                            className="inline-flex items-center gap-2 rounded-full bg-red-500 px-5 py-2.5 text-xs font-extrabold text-white shadow-lg shadow-red-500/30 transition-all hover:bg-red-400"
                          >
                            <Square className="h-3.5 w-3.5 fill-current" />
                            Encerrar jogo (PID {runningGame.pid})
                          </button>
                        ) : (
                          <button
                            type="button"
                            disabled={busyAction !== null || !selected.executable}
                            onClick={() =>
                              runAction('launch', () => handlePlayClick(selected.entry.slug))
                            }
                            className="accent-btn inline-flex items-center gap-2 rounded-full px-6 py-2.5 text-xs font-extrabold uppercase tracking-wide disabled:cursor-not-allowed disabled:opacity-40"
                          >
                            {busyAction === 'launch' ? (
                              <Loader2 className="h-3.5 w-3.5 animate-spin" />
                            ) : (
                              <Play className="h-3.5 w-3.5 fill-current" />
                            )}
                            {copy.playBtn}
                          </button>
                        )}

                        <button
                          type="button"
                          disabled={busyAction !== null}
                          onClick={() =>
                            runAction('install', async () => {
                              if (selected.entry.officialLocked) {
                                const out = await stationApi.installOfficialPrebuilt(
                                  selected.entry.slug,
                                );
                                setActionLog(out.log);
                                setStatusMessage(
                                  lang === 'pt-BR'
                                    ? `${selected.entry.name} instalada e verificada por SHA-256 (${out.value.sha256.slice(0, 12)}…) — pronta para jogar!`
                                    : `${selected.entry.name} installed and verified via SHA-256 (${out.value.sha256.slice(0, 12)}…) — ready to play!`,
                                );
                              } else {
                                const syncOut = await stationApi.syncPortSource(
                                  selected.entry.slug,
                                );
                                setActionLog(syncOut.log);
                                const rep = await stationApi.auditPortSource(selected.entry.slug);
                                setScanReport(rep);
                                if (rep.findings.length > 0) {
                                  setActiveTab('security');
                                  setErrorMessage(
                                    lang === 'pt-BR'
                                      ? `Auditoria bloqueou a compilação: ${rep.findings.length} alerta(s) encontrado(s) no código-fonte. Revise na aba Segurança & Logs.`
                                      : `Audit blocked compilation: ${rep.findings.length} finding(s) detected in source code. Review Security & Logs.`,
                                  );
                                  return;
                                }
                                const buildOut = await stationApi.buildPort(
                                  selected.entry.slug,
                                  false,
                                );
                                setActionLog([...syncOut.log, ...buildOut.log]);
                                setStatusMessage(
                                  lang === 'pt-BR'
                                    ? `Código verificado (0 brechas) e compilado: ${buildOut.value.executable} (SHA-256 ${buildOut.value.sha256.slice(0, 12)}…)`
                                    : `Source verified (0 breaches) and compiled: ${buildOut.value.executable} (SHA-256 ${buildOut.value.sha256.slice(0, 12)}…)`,
                                );
                              }
                            })
                          }
                          className="inline-flex items-center gap-1.5 rounded-full border border-emerald-400/50 bg-emerald-500/20 px-4 py-2 text-xs font-extrabold text-emerald-100 transition-all hover:bg-emerald-500/30 disabled:opacity-40"
                        >
                          {busyAction === 'install' ? (
                            <Loader2 className="h-3.5 w-3.5 animate-spin" />
                          ) : (
                            <CloudDownload className="h-3.5 w-3.5" />
                          )}
                          {selected.executable
                            ? lang === 'pt-BR'
                              ? 'Atualizar'
                              : 'Update'
                            : lang === 'pt-BR'
                              ? 'Instalar'
                              : 'Install'}
                        </button>

                        <button
                          type="button"
                          title={
                            lang === 'pt-BR'
                              ? 'Sincroniza o código do repositório oficial e audita linha por linha em busca de brechas ou discordâncias'
                              : 'Syncs source from the repository and audits line-by-line for breaches or discrepancies'
                          }
                          disabled={busyAction !== null}
                          onClick={() =>
                            runAction('verify', async () => {
                              const syncOut = await stationApi.syncPortSource(selected.entry.slug);
                              setActionLog(syncOut.log);
                              const rep = await stationApi.auditPortSource(selected.entry.slug);
                              setScanReport(rep);
                              setActiveTab('security');
                              if (rep.findings.length === 0) {
                                setStatusMessage(
                                  lang === 'pt-BR'
                                    ? `Verificação concluída: 0 brechas em ${rep.filesScanned} arquivo(s) do repositório oficial.`
                                    : `Verification complete: 0 breaches across ${rep.filesScanned} source file(s).`,
                                );
                              } else {
                                setErrorMessage(
                                  lang === 'pt-BR'
                                    ? `Verificação encontrou ${rep.findings.length} alerta(s) em ${rep.filesScanned} arquivo(s).`
                                    : `Verification found ${rep.findings.length} alert(s) across ${rep.filesScanned} file(s).`,
                                );
                              }
                            })
                          }
                          className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-white/8 px-3.5 py-2 text-xs font-semibold text-slate-100 transition-all hover:border-sky-400/50 hover:text-sky-200 disabled:opacity-40"
                        >
                          {busyAction === 'verify' ? (
                            <Loader2 className="h-3.5 w-3.5 animate-spin" />
                          ) : (
                            <ShieldCheck className="h-3.5 w-3.5" />
                          )}
                          {lang === 'pt-BR' ? 'Verificar' : 'Verify'}
                        </button>

                        <button
                          type="button"
                          title={
                            lang === 'pt-BR'
                              ? `Abrir repositório oficial no navegador: ${selected.entry.gitUrl}`
                              : `Open official repository in browser: ${selected.entry.gitUrl}`
                          }
                          onClick={() =>
                            stationApi
                              .openExternalRepoUrl(selected.entry.gitUrl)
                              .catch((e) => setErrorMessage(String(e)))
                          }
                          className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-white/8 px-3.5 py-2 text-xs font-semibold text-slate-200 transition-all hover:border-amber-400/50 hover:text-amber-200"
                        >
                          <ExternalLink className="h-3.5 w-3.5" />
                          {lang === 'pt-BR' ? 'Repositório' : 'Repository'}
                        </button>

                        <button
                          type="button"
                          title={copy.syncSavesBtn}
                          disabled={busyAction !== null || !selected.executable}
                          onClick={() =>
                            runAction('saves', async () => {
                              const s = await stationApi.syncSaves(selected.entry.slug);
                              setStatusMessage(
                                `Saves sincronizados (+${s.copiedToVault} cofre, +${s.copiedToPort} build, ${s.backedUpFiles} backups).`,
                              );
                            })
                          }
                          className="inline-flex items-center rounded-full border border-white/15 bg-white/8 p-2 text-slate-200 transition-all hover:border-amber-400/50 hover:text-amber-200 disabled:opacity-40"
                        >
                          <FolderSync className="h-4 w-4" />
                        </button>

                        <button
                          type="button"
                          title="Abrir pasta isolada da build"
                          onClick={() =>
                            stationApi
                              .openManagedFolder('port', selected.entry.slug)
                              .catch((e) => setErrorMessage(String(e)))
                          }
                          className="inline-flex items-center rounded-full border border-white/15 bg-white/8 p-2 text-slate-200 transition-all hover:border-white/35"
                        >
                          <FolderOpen className="h-4 w-4" />
                        </button>
                      </>
                    )}

                    <button
                      type="button"
                      title={copy.sanitizeBtn}
                      disabled={busyAction !== null}
                      onClick={() =>
                        runAction('sanitize', async () => {
                          const res = await stationApi.sanitizePort(selected.entry.slug);
                          setStatusMessage(
                            `Build limpa: ${res.deletedDirectories} pasta(s) removida(s). Cofre de saves preservado.`,
                          );
                        })
                      }
                      className="inline-flex items-center rounded-full border border-red-500/40 bg-red-500/15 p-2 text-red-200 transition-all hover:bg-red-500/25 disabled:opacity-40"
                    >
                      <Trash2 className="h-4 w-4" />
                    </button>
                  </div>

                  {/* Clickable Git URL pill */}
                  <button
                    type="button"
                    onClick={() =>
                      stationApi
                        .openExternalRepoUrl(selected.entry.gitUrl)
                        .catch((e) => setErrorMessage(String(e)))
                    }
                    title={
                      lang === 'pt-BR'
                        ? 'Abrir repositório fonte oficial no navegador'
                        : 'Open official source repository in browser'
                    }
                    className="inline-flex items-center gap-1.5 rounded-full border border-white/12 bg-black/35 px-3 py-1.5 font-mono text-[11px] text-slate-300 transition-colors hover:border-amber-400/45 hover:text-amber-200"
                  >
                    {selected.entry.officialLocked && (
                      <Lock className="h-3 w-3 text-amber-400" />
                    )}
                    <span className="max-w-xs truncate">{selected.entry.gitUrl}</span>
                    <ExternalLink className="h-3 w-3 opacity-70" />
                  </button>
                </div>

                {selected.entry.quarantined && (
                  <div className="flex items-start gap-2.5 rounded-2xl border border-red-500/50 bg-red-500/15 p-3.5 text-xs text-red-100">
                    <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0 text-red-300" />
                    <span>
                      {lang === 'pt-BR'
                        ? selected.entry.quarantineReasonPt
                        : selected.entry.quarantineReasonEn}
                    </span>
                  </div>
                )}
              </div>
            </div>

            {statusMessage && (
              <div className="rounded-2xl border border-emerald-400/40 bg-emerald-500/15 px-4 py-3 text-xs text-emerald-100 backdrop-blur-md">
                {statusMessage}
              </div>
            )}

            {errorMessage && (
              <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-red-500/45 bg-red-500/15 px-4 py-3 text-xs text-red-100 backdrop-blur-md">
                <span className="min-w-0 flex-1">{errorMessage}</span>
                <div className="flex shrink-0 flex-wrap gap-2">
                  {errorMessage.includes('[HIVE-MISSING-GIT]') && (
                    <button
                      type="button"
                      disabled={busyAction !== null}
                      onClick={() =>
                        runAction('install-mingit', async () => {
                          const res = await stationApi.installPortableMingit();
                          setStatusMessage(
                            lang === 'pt-BR'
                              ? `MinGit instalado (${res.versionTag ?? 'OK'}). Agora clique em 'Baixar / Atualizar código' novamente.`
                              : `MinGit installed (${res.versionTag ?? 'OK'}). You can now click Fetch / Update source again.`,
                          );
                        })
                      }
                      className="accent-btn inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-[11px] font-bold disabled:opacity-50"
                    >
                      {busyAction === 'install-mingit' ? (
                        <Loader2 className="h-3 w-3 animate-spin" />
                      ) : (
                        <Download className="h-3 w-3" />
                      )}
                      {lang === 'pt-BR' ? 'Instalar MinGit' : 'Install MinGit'}
                    </button>
                  )}
                  {errorMessage.includes('[HIVE-MISSING-CARGO]') && (
                    <button
                      type="button"
                      disabled={busyAction !== null}
                      onClick={() =>
                        runAction('install-rust', async () => {
                          const res = await stationApi.installPortableRust();
                          setStatusMessage(
                            lang === 'pt-BR'
                              ? `Rust/Cargo portátil instalado em ${res.installedPath}. Clique em 'Preparar build' novamente.`
                              : `Portable Rust/Cargo installed at ${res.installedPath}. You can now click Build locally again.`,
                          );
                        })
                      }
                      className="accent-btn inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-[11px] font-bold disabled:opacity-50"
                    >
                      {busyAction === 'install-rust' ? (
                        <Loader2 className="h-3 w-3 animate-spin" />
                      ) : (
                        <Download className="h-3 w-3" />
                      )}
                      {lang === 'pt-BR' ? 'Instalar Rust' : 'Install Rust'}
                    </button>
                  )}
                </div>
              </div>
            )}

            {/* 4 Clean Sub-Tabs inside the Build Page */}
            {!selected.entry.quarantined && (
              <>
                <div className="hive-panel inline-flex flex-wrap gap-1 rounded-full p-1">
                  {buildTabs.map((tab) => {
                    const Icon = tab.icon;
                    const active = activeTab === tab.id;
                    return (
                      <button
                        key={tab.id}
                        type="button"
                        onClick={() => setActiveTab(tab.id)}
                        className={`inline-flex items-center gap-1.5 rounded-full px-4 py-2 text-xs font-bold transition-all ${
                          active
                            ? 'accent-btn'
                            : 'text-slate-300 hover:bg-white/8 hover:text-white'
                        }`}
                      >
                        <Icon className="h-3.5 w-3.5" />
                        {tab.label}
                      </button>
                    );
                  })}
                </div>

                {/* TAB 1: OVERVIEW + PORTWATCH VI PERFORMANCE METRICS */}
                {activeTab === 'overview' && (
                  <div className="space-y-4">
                    {/* PortWatch VI Performance Telemetry Strip */}
                    <div className="hive-panel rounded-2xl p-5 space-y-3">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex items-center gap-2">
                          <Gauge className="h-4 w-4 text-emerald-400" />
                          <h2 className="text-sm font-bold text-white">
                            {lang === 'pt-BR'
                              ? 'Desempenho & Telemetria PortWatch VI'
                              : 'PortWatch VI Performance Metrics'}
                          </h2>
                        </div>
                        <span className="text-[11px] text-slate-400">
                          {state.portwatchSource} · {state.portwatchUpdatedAt.slice(0, 10)}
                        </span>
                      </div>

                      <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-5">
                        <div className="rounded-xl border border-white/10 bg-black/30 p-3">
                          <div className="text-[10px] font-bold uppercase text-slate-400">
                            Progresso RT Off / On
                          </div>
                          <div className="mt-1 text-base font-black text-emerald-300">
                            {selected.entry.metrics.progressRtOff != null
                              ? `${selected.entry.metrics.progressRtOff.toFixed(1)}%`
                              : '—'}
                            {selected.entry.metrics.progressRtOn != null && (
                              <span className="ml-1.5 text-xs font-semibold text-sky-300">
                                / {selected.entry.metrics.progressRtOn.toFixed(1)}%
                              </span>
                            )}
                          </div>
                        </div>

                        <div className="rounded-xl border border-white/10 bg-black/30 p-3">
                          <div className="text-[10px] font-bold uppercase text-slate-400">
                            FPS Médio (Off / On)
                          </div>
                          <div className="mt-1 text-base font-black text-amber-300">
                            {selected.entry.metrics.fpsRtOff != null
                              ? `${selected.entry.metrics.fpsRtOff.toFixed(1)}`
                              : '—'}
                            {selected.entry.metrics.fpsRtOn != null && (
                              <span className="ml-1 text-xs font-semibold text-slate-300">
                                / {selected.entry.metrics.fpsRtOn.toFixed(1)}
                              </span>
                            )}
                          </div>
                        </div>

                        <div className="rounded-xl border border-white/10 bg-black/30 p-3">
                          <div className="text-[10px] font-bold uppercase text-slate-400">
                            NVIDIA vs AMD (FPS)
                          </div>
                          <div className="mt-1 flex items-center gap-2 text-xs font-bold">
                            <span className="text-[#B4F43A]">
                              NV{' '}
                              {selected.entry.metrics.fpsNvidia != null
                                ? selected.entry.metrics.fpsNvidia.toFixed(1)
                                : '—'}
                            </span>
                            <span className="text-slate-500">·</span>
                            <span className="text-rose-300">
                              AMD{' '}
                              {selected.entry.metrics.fpsAmd != null
                                ? selected.entry.metrics.fpsAmd.toFixed(1)
                                : '—'}
                            </span>
                          </div>
                        </div>

                        <div className="rounded-xl border border-white/10 bg-black/30 p-3">
                          <div className="text-[10px] font-bold uppercase text-slate-400">
                            Estabilidade & Testes
                          </div>
                          <div className="mt-1 text-xs font-bold text-slate-100">
                            {selected.entry.metrics.worksPercent != null
                              ? `${selected.entry.metrics.worksPercent}% OK`
                              : '—'}
                            {selected.entry.metrics.crashesPerHour != null && (
                              <span className="ml-1.5 text-slate-400">
                                · {selected.entry.metrics.crashesPerHour.toFixed(2)} cr/h
                              </span>
                            )}
                          </div>
                          {selected.entry.metrics.testers != null && (
                            <div className="mt-0.5 text-[10px] text-slate-400">
                              {selected.entry.metrics.testers.toLocaleString()} testadores
                            </div>
                          )}
                        </div>

                        <div className="rounded-xl border border-white/10 bg-black/30 p-3">
                          <div className="text-[10px] font-bold uppercase text-slate-400">
                            VRAM · RAM · Escala
                          </div>
                          <div className="mt-1 text-xs font-bold text-slate-100">
                            {selected.entry.metrics.vramGb != null
                              ? `${selected.entry.metrics.vramGb} GB`
                              : '—'}{' '}
                            ·{' '}
                            {selected.entry.metrics.ramGb != null
                              ? `${selected.entry.metrics.ramGb} GB`
                              : '—'}
                          </div>
                          {selected.entry.metrics.renderScalePercent != null && (
                            <div className="mt-0.5 text-[10px] text-slate-400">
                              Render: {selected.entry.metrics.renderScalePercent}%
                            </div>
                          )}
                        </div>
                      </div>
                    </div>

                    <div className="grid gap-4 md:grid-cols-2">
                    <div className="hive-panel rounded-2xl p-5 space-y-3">
                      <h2 className="text-sm font-bold text-white">
                        {lang === 'pt-BR' ? 'Status da Instalação' : 'Installation Status'}
                      </h2>
                      <div className="space-y-2 text-xs">
                        <div className="flex justify-between rounded-xl bg-black/25 px-3 py-2">
                          <span className="text-slate-400">Código-fonte</span>
                          <span className="font-semibold text-slate-100">
                            {selected.sourcePresent ? 'Sincronizado' : 'Ainda não baixado'}
                          </span>
                        </div>
                        <div className="flex justify-between rounded-xl bg-black/25 px-3 py-2">
                          <span className="text-slate-400">Executável</span>
                          <span className="font-semibold text-slate-100">
                            {selected.executable ? 'Compilado e pronto' : 'Não compilado'}
                          </span>
                        </div>
                        <div className="flex justify-between rounded-xl bg-black/25 px-3 py-2">
                          <span className="text-slate-400">Manifesto SHA-256</span>
                          <span className="font-semibold text-emerald-300">
                            {selected.manifestStatus.status === 'matched'
                              ? '✔ Verificado'
                              : selected.manifestStatus.status === 'missing_on_disk'
                                ? '—'
                                : selected.manifestStatus.status}
                          </span>
                        </div>
                        <div className="flex justify-between rounded-xl bg-black/25 px-3 py-2">
                          <span className="text-slate-400">Atalhos no jogo</span>
                          <span className="font-semibold text-amber-300">
                            {selected.entry.slug === 'darner'
                              ? 'F1 Menu · F2 Advisor · F3 Stats'
                              : 'F9 FPS/VRAM · F10 Gráficos'}
                          </span>
                        </div>
                      </div>
                    </div>

                    {/* Rating directly on the build page */}
                    <div className="hive-panel rounded-2xl p-5 flex flex-col justify-between">
                      <div>
                        <h2 className="text-sm font-bold text-white">{copy.rateBuildTitle}</h2>
                        <p className="mt-1 text-xs text-slate-400">{copy.rateHint}</p>
                        <div className="mt-4 flex items-center gap-1.5">
                          {[1, 2, 3, 4, 5].map((star) => {
                            const active = (ratings[selected.entry.slug] ?? 0) >= star;
                            return (
                              <button
                                key={star}
                                type="button"
                                onClick={() => setLocalRating(selected.entry.slug, star)}
                                className="rounded-xl bg-white/5 p-2 transition-transform hover:scale-110"
                                title={`${star}/5`}
                              >
                                <Star
                                  className={`h-5 w-5 ${
                                    active
                                      ? 'fill-amber-400 text-amber-400'
                                      : 'text-slate-500 hover:text-amber-300'
                                  }`}
                                />
                              </button>
                            );
                          })}
                          {ratings[selected.entry.slug] ? (
                            <span className="ml-2 rounded-full bg-amber-500/20 px-2.5 py-1 text-xs font-bold text-amber-200">
                              {ratings[selected.entry.slug]}/5
                            </span>
                          ) : null}
                        </div>
                      </div>

                      <div className="mt-4 rounded-xl bg-black/25 p-3 font-mono text-[11px] text-slate-400">
                        <div className="truncate">Install: {selected.installDir}</div>
                        <div className="truncate">Source: {selected.sourceDir}</div>
                      </div>
                    </div>
                  </div>
                  </div>
                )}

                {/* TAB 2: SMART PRESETS + F10 GRAPHICS EDITOR + CONSOLE MODE */}
                {activeTab === 'graphics' && (
                  <div className="space-y-4">
                    {/* Smart Presets 1-Click */}
                    <div className="hive-panel rounded-2xl p-5 space-y-4">
                      <div className="flex flex-wrap items-center justify-between gap-3">
                        <div className="flex items-center gap-2">
                          <Zap className="h-4 w-4 text-amber-400" />
                          <h2 className="text-sm font-bold text-white">
                            Smart Presets 1-Clique (Hardware × Engine)
                          </h2>
                        </div>

                        {/* Console mode selector */}
                        <div className="flex items-center gap-1.5 rounded-full border border-white/12 bg-black/30 p-0.5 text-[11px]">
                          {(['series-x', 'series-s'] as const).map((mode) => (
                            <button
                              key={mode}
                              type="button"
                              onClick={() => changeConsoleMode(mode)}
                              className={`rounded-full px-3 py-1 font-bold uppercase transition-all ${
                                state.settings.consoleMode === mode
                                  ? 'accent-btn'
                                  : 'text-slate-400 hover:text-white'
                              }`}
                            >
                              {mode === 'series-x' ? 'Series X' : 'Series S'}
                            </button>
                          ))}
                        </div>
                      </div>

                      <div className="grid gap-3 sm:grid-cols-3">
                        {(
                          [
                            ['performance', 'Desempenho (FPS Máximo)', 'Prioriza fluidez e baixa latência'],
                            ['balanced', 'Balanceado (Recomendado)', 'Equilíbrio ideal entre nitidez e FPS'],
                            ['quality', 'Qualidade (Visual Máximo)', 'Foco em resolução e detalhes'],
                          ] as Array<[SmartPresetProfile, string, string]>
                        ).map(([profile, title, desc]) => (
                          <div
                            key={profile}
                            className="rounded-2xl border border-white/10 bg-black/25 p-4 flex flex-col justify-between gap-3"
                          >
                            <div>
                              <div className="text-xs font-bold text-white">{title}</div>
                              <p className="mt-1 text-[11px] text-slate-400">{desc}</p>
                            </div>
                            <div className="flex gap-2">
                              <button
                                type="button"
                                disabled={busyAction !== null}
                                onClick={() =>
                                  runAction(`preview-${profile}`, async () => {
                                    const plan = await stationApi.previewSmartPreset(
                                      selected.entry.slug,
                                      profile,
                                    );
                                    setPresetPreview(plan);
                                  })
                                }
                                className="flex-1 rounded-full border border-white/15 bg-white/8 px-3 py-1.5 text-[11px] font-semibold text-slate-200 hover:bg-white/15"
                              >
                                Simular
                              </button>
                              <button
                                type="button"
                                disabled={busyAction !== null}
                                onClick={() =>
                                  runAction(`apply-${profile}`, async () => {
                                    const res = await stationApi.applySmartPreset(
                                      selected.entry.slug,
                                      profile,
                                    );
                                    setStatusMessage(res.message);
                                  })
                                }
                                className="accent-btn flex-1 rounded-full px-3 py-1.5 text-[11px] font-bold"
                              >
                                Aplicar
                              </button>
                            </div>
                          </div>
                        ))}
                      </div>

                      {presetPreview && (
                        <div className="rounded-2xl border border-amber-400/35 bg-amber-500/10 p-3.5 text-xs text-amber-100">
                          <div className="font-bold">
                            {presetPreview.gpuTierLabel} · {presetPreview.engineFamily}
                          </div>
                          <p className="mt-1">
                            {lang === 'pt-BR'
                              ? presetPreview.summaryPt
                              : presetPreview.summaryEn}
                          </p>
                        </div>
                      )}
                    </div>

                    {/* Full Bidirectional F10 / settings.ini Editor */}
                    <div className="hive-panel rounded-2xl p-5 space-y-4">
                      <div className="flex flex-wrap items-center justify-between gap-3">
                        <div>
                          <h2 className="text-sm font-bold text-white">{copy.f10Title}</h2>
                          <p className="mt-0.5 text-xs text-slate-400">
                            {selected.hasExistingSettingsIni
                              ? copy.f10SyncedNote
                              : copy.f10FirstRunNote}
                          </p>
                        </div>

                        <div className="flex flex-wrap items-center gap-2">
                          <input
                            type="text"
                            value={iniFilter}
                            onChange={(e) => setIniFilter(e.target.value)}
                            placeholder="Filtrar ajuste..."
                            className="w-44 rounded-full border border-white/12 bg-black/35 px-3 py-1.5 text-xs text-slate-100 placeholder:text-slate-500 focus:border-amber-400/50 focus:outline-none"
                          />
                          <button
                            type="button"
                            onClick={() => setShowAdvancedIni((v) => !v)}
                            className="rounded-full border border-white/15 bg-white/8 px-3 py-1.5 text-xs font-semibold text-slate-200 hover:bg-white/15"
                          >
                            {showAdvancedIni
                              ? 'Modo Básico'
                              : `Avançado (${state.settingCatalog.length})`}
                          </button>
                          {selected.hasExistingSettingsIni && (
                            <button
                              type="button"
                              disabled={busyAction !== null}
                              onClick={() =>
                                runAction('save-ini', async () => {
                                  const updates = state.settingCatalog
                                    .filter((s) => iniValues[s.key])
                                    .map((s) => ({
                                      section: s.section,
                                      key: s.key,
                                      value: iniValues[s.key],
                                    }));
                                  await stationApi.savePortSettings(
                                    selected.entry.slug,
                                    updates,
                                  );
                                  setStatusMessage(
                                    'settings.ini atualizado com backup automático.',
                                  );
                                })
                              }
                              className="accent-btn rounded-full px-4 py-1.5 text-xs font-bold"
                            >
                              {copy.saveIniBtn}
                            </button>
                          )}
                        </div>
                      </div>

                      {selected.hasExistingSettingsIni && (
                        <div className="grid max-h-96 gap-3 overflow-y-auto pr-1 sm:grid-cols-2 lg:grid-cols-3">
                          {visibleIniSettings.map((setting) => (
                            <label
                              key={setting.key}
                              className="rounded-xl border border-white/10 bg-black/25 p-2.5"
                            >
                              <span className="block truncate text-[11px] font-semibold text-slate-200">
                                {setting.label}
                              </span>
                              <select
                                value={iniValues[setting.key] ?? ''}
                                onChange={(e) =>
                                  setIniValues((prev) => ({
                                    ...prev,
                                    [setting.key]: e.target.value,
                                  }))
                                }
                                className="mt-1.5 w-full rounded-lg border border-white/10 bg-slate-950/90 px-2.5 py-1.5 text-xs text-slate-100 focus:border-amber-400/50 focus:outline-none"
                              >
                                <option value="">—</option>
                                {setting.values.map((opt) => (
                                  <option key={opt.value} value={opt.value}>
                                    {opt.label}
                                  </option>
                                ))}
                              </select>
                            </label>
                          ))}
                        </div>
                      )}
                    </div>

                    {/* Launch Options (HDR10, Turbo Shader Precompile, Custom Args & Env) */}
                    <div className="hive-panel rounded-2xl p-5 space-y-4">
                      <div className="flex flex-wrap items-center justify-between gap-3">
                        <div className="flex items-center gap-2">
                          <Terminal className="h-4 w-4 text-sky-400" />
                          <h2 className="text-sm font-bold text-white">
                            {lang === 'pt-BR'
                              ? 'Opções de Inicialização'
                              : 'Launch Options'}
                          </h2>
                        </div>
                        <button
                          type="button"
                          disabled={busyAction !== null}
                          onClick={() =>
                            runAction('save-launch-opts', () =>
                              saveLaunchOptionsForPort(selected.entry.slug),
                            )
                          }
                          className="accent-btn rounded-full px-4 py-1.5 text-xs font-bold disabled:opacity-45"
                        >
                          {lang === 'pt-BR' ? 'Salvar opções' : 'Save options'}
                        </button>
                      </div>

                      <div className="grid gap-3 sm:grid-cols-2">
                        <label className="flex cursor-pointer items-center justify-between rounded-xl border border-white/10 bg-black/25 px-3.5 py-2.5 text-xs">
                          <div>
                            <div className="font-bold text-slate-100">HDR10</div>
                            <div className="text-[10px] text-slate-400">
                              {lang === 'pt-BR'
                                ? 'Ativa variáveis HDR10 ao iniciar esta build.'
                                : 'Enables HDR10 env flags when launching this build.'}
                            </div>
                          </div>
                          <input
                            type="checkbox"
                            checked={launchOpts.hdr10}
                            onChange={(e) =>
                              setLaunchOpts((prev) => ({ ...prev, hdr10: e.target.checked }))
                            }
                            className="h-4 w-4 accent-amber-400"
                          />
                        </label>

                        <label className="flex cursor-pointer items-center justify-between rounded-xl border border-white/10 bg-black/25 px-3.5 py-2.5 text-xs">
                          <div>
                            <div className="font-bold text-slate-100">
                              Turbo Shader Precompile
                            </div>
                            <div className="text-[10px] text-slate-400">
                              {lang === 'pt-BR'
                                ? 'Acelera compilação inicial de shaders (state cache).'
                                : 'Speeds up initial shader compilation (state cache).'}
                            </div>
                          </div>
                          <input
                            type="checkbox"
                            checked={launchOpts.turboShaderPrecompile}
                            onChange={(e) =>
                              setLaunchOpts((prev) => ({
                                ...prev,
                                turboShaderPrecompile: e.target.checked,
                              }))
                            }
                            className="h-4 w-4 accent-amber-400"
                          />
                        </label>
                      </div>

                      <div className="grid gap-3 md:grid-cols-2">
                        <label className="space-y-1">
                          <span className="text-[11px] font-bold text-slate-200">
                            {lang === 'pt-BR'
                              ? 'Argumentos extras (CLI)'
                              : 'Extra arguments (CLI)'}
                          </span>
                          <input
                            type="text"
                            value={launchOpts.extraArgs}
                            onChange={(e) =>
                              setLaunchOpts((prev) => ({
                                ...prev,
                                extraArgs: e.target.value,
                              }))
                            }
                            placeholder="--windowed ..."
                            className="w-full rounded-xl border border-white/12 bg-black/35 px-3 py-2 font-mono text-xs text-slate-100 focus:border-amber-400/50 focus:outline-none"
                          />
                        </label>

                        <label className="space-y-1">
                          <span className="text-[11px] font-bold text-slate-200">
                            {lang === 'pt-BR'
                              ? 'Variáveis de ambiente (NAME=valor)'
                              : 'Environment variables (NAME=value)'}
                          </span>
                          <textarea
                            rows={2}
                            value={envText}
                            onChange={(e) => setEnvText(e.target.value)}
                            placeholder="VAR_EXEMPLO=1"
                            className="w-full rounded-xl border border-white/12 bg-black/35 px-3 py-2 font-mono text-xs text-slate-100 focus:border-amber-400/50 focus:outline-none"
                          />
                        </label>
                      </div>
                    </div>

                    {/* Keybinds (controls.ini) */}
                    <div className="hive-panel rounded-2xl p-5 space-y-3">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex items-center gap-2">
                          <Keyboard className="h-4 w-4 text-amber-400" />
                          <h2 className="text-sm font-bold text-white">
                            {lang === 'pt-BR'
                              ? 'Atalhos & Controles (controls.ini)'
                              : 'Keybinds & Controls (controls.ini)'}
                          </h2>
                        </div>
                        <div className="flex gap-2">
                          <button
                            type="button"
                            onClick={() =>
                              stationApi
                                .loadPortKeybinds(selected.entry.slug)
                                .then(setKeybinds)
                                .catch(() => {})
                            }
                            className="rounded-full border border-white/15 bg-white/8 px-3 py-1 text-[11px] text-slate-200 hover:bg-white/15"
                          >
                            {lang === 'pt-BR' ? 'Recarregar' : 'Reload'}
                          </button>
                          <button
                            type="button"
                            onClick={() => setShowKeybinds((v) => !v)}
                            className="rounded-full border border-white/15 bg-white/8 px-3 py-1 text-[11px] font-semibold text-slate-200 hover:bg-white/15"
                          >
                            {showKeybinds
                              ? lang === 'pt-BR'
                                ? 'Ocultar'
                                : 'Hide'
                              : `${lang === 'pt-BR' ? 'Ver controles' : 'Show controls'} (${keybinds.length})`}
                          </button>
                        </div>
                      </div>

                      {showKeybinds && (
                        <div className="grid max-h-64 gap-2 overflow-y-auto pr-1 sm:grid-cols-2 lg:grid-cols-3">
                          {keybinds.length === 0 ? (
                            <p className="text-xs text-slate-400">
                              {lang === 'pt-BR'
                                ? 'Nenhum arquivo controls.ini encontrado ainda.'
                                : 'No controls.ini found yet.'}
                            </p>
                          ) : (
                            keybinds.map((row) => (
                              <div
                                key={row.action}
                                className="flex items-center justify-between gap-2 rounded-xl border border-white/10 bg-black/25 px-3 py-2 text-xs"
                              >
                                <span className="truncate font-semibold text-slate-200">
                                  {row.action}
                                </span>
                                <span className="shrink-0 rounded-md bg-white/10 px-2 py-0.5 font-mono text-[10px] text-amber-200">
                                  {row.keys.join(' / ')}
                                </span>
                              </div>
                            ))
                          )}
                        </div>
                      )}
                    </div>
                  </div>
                )}

                {/* TAB 3: NVIDIA DRIVER PROFILE + OFFICIAL SDKs + PERFORMANCE DIAGNOSTICS + TOOLCHAIN */}
                {activeTab === 'sdks' && (
                  <div className="space-y-4">
                    {/* NVIDIA Driver Profile (NVAPI DRS 0x001ABC0F) — top of tab for visibility */}
                    <div className="hive-panel rounded-2xl p-5 space-y-3">
                      <div className="flex flex-wrap items-center justify-between gap-3">
                        <div className="flex items-center gap-2">
                          <Zap className="h-4 w-4 text-[#B4F43A]" />
                          <div>
                            <h2 className="text-sm font-bold text-white">
                              {lang === 'pt-BR'
                                ? 'Perfil de Driver NVIDIA (Shader Heap 0x001ABC0F)'
                                : 'NVIDIA Driver Profile (Shader Heap 0x001ABC0F)'}
                            </h2>
                            <p className="text-[11px] text-slate-400">
                              {nvStatus?.message ||
                                (lang === 'pt-BR'
                                  ? 'Configura o limite de heap de shaders para bogdy.exe e larp.exe via NVAPI (pede UAC pontual se necessário).'
                                  : 'Configures the shader heap limit for bogdy.exe and larp.exe via NVAPI (one-time UAC prompt if needed).')}
                            </p>
                          </div>
                        </div>

                        <div className="flex flex-wrap items-center gap-2">
                          <select
                            value={nvHeapMb}
                            onChange={(e) => setNvHeapMb(Number(e.target.value))}
                            className="rounded-full border border-white/15 bg-slate-950 px-3 py-1.5 text-xs font-bold text-slate-100"
                          >
                            {[512, 1024, 1536, 2048, 3072, 4096].map((mb) => (
                              <option key={mb} value={mb}>
                                {mb} MB
                              </option>
                            ))}
                          </select>
                          <button
                            type="button"
                            disabled={busyAction !== null}
                            onClick={() =>
                              runAction('nv-query', async () => {
                                const st = await stationApi.queryNvProfile();
                                setNvStatus(st);
                              })
                            }
                            className="rounded-full border border-white/15 bg-white/8 px-3 py-1.5 text-xs font-semibold text-slate-200 hover:bg-white/15"
                          >
                            {lang === 'pt-BR' ? 'Consultar' : 'Check'}
                          </button>
                          <button
                            type="button"
                            disabled={busyAction !== null}
                            onClick={() =>
                              runAction('nv-apply-1024', async () => {
                                setNvHeapMb(1024);
                                const res = await stationApi.applyNvProfile(1024);
                                const st = await stationApi.queryNvProfile();
                                setNvStatus(st);
                                if (res.ok) setStatusMessage(res.message);
                                else setErrorMessage(res.message);
                              })
                            }
                            className="rounded-full border border-amber-400/35 bg-amber-500/15 px-3 py-1.5 text-xs font-bold text-amber-200 hover:bg-amber-500/25 disabled:opacity-45"
                          >
                            1024 MB
                          </button>
                          <button
                            type="button"
                            disabled={busyAction !== null}
                            onClick={() =>
                              runAction('nv-apply-2048', async () => {
                                setNvHeapMb(2048);
                                const res = await stationApi.applyNvProfile(2048);
                                const st = await stationApi.queryNvProfile();
                                setNvStatus(st);
                                if (res.ok) setStatusMessage(res.message);
                                else setErrorMessage(res.message);
                              })
                            }
                            className="rounded-full border border-amber-400/35 bg-amber-500/15 px-3 py-1.5 text-xs font-bold text-amber-200 hover:bg-amber-500/25 disabled:opacity-45"
                          >
                            2048 MB
                          </button>
                          <button
                            type="button"
                            disabled={busyAction !== null}
                            onClick={() =>
                              runAction('nv-apply', async () => {
                                const res = await stationApi.applyNvProfile(nvHeapMb);
                                const st = await stationApi.queryNvProfile();
                                setNvStatus(st);
                                if (res.ok) {
                                  setStatusMessage(res.message);
                                } else {
                                  setErrorMessage(res.message);
                                }
                              })
                            }
                            className="accent-btn rounded-full px-4 py-1.5 text-xs font-bold disabled:opacity-45"
                          >
                            {lang === 'pt-BR' ? `Aplicar ${nvHeapMb} MB` : `Apply ${nvHeapMb} MB`}
                          </button>
                          <button
                            type="button"
                            disabled={busyAction !== null}
                            onClick={() =>
                              runAction('nv-remove', async () => {
                                const res = await stationApi.removeNvProfile();
                                const st = await stationApi.queryNvProfile();
                                setNvStatus(st);
                                if (res.ok) setStatusMessage(res.message);
                                else setErrorMessage(res.message);
                              })
                            }
                            className="rounded-full border border-red-400/35 bg-red-500/12 px-3 py-1.5 text-xs font-semibold text-red-200 hover:bg-red-500/25 disabled:opacity-45"
                          >
                            {lang === 'pt-BR' ? 'Remover perfil' : 'Remove profile'}
                          </button>
                        </div>
                      </div>

                      {nvStatus && nvStatus.targets.length > 0 && (
                        <div className="grid gap-2 sm:grid-cols-2">
                          {nvStatus.targets.map((tgt) => (
                            <div
                              key={tgt.exeName}
                              className="flex items-center justify-between rounded-xl border border-white/10 bg-black/30 px-3.5 py-2.5 text-xs"
                            >
                              <div>
                                <div className="font-mono font-bold text-slate-100">
                                  {tgt.exeName}
                                </div>
                                <div className="text-[10px] text-slate-400">
                                  {tgt.profileName || '—'}
                                </div>
                              </div>
                              <span
                                className={`rounded-full px-2.5 py-0.5 font-mono text-[10px] font-bold ${
                                  tgt.profileFound && tgt.shaderHeapMb
                                    ? 'bg-emerald-500/20 text-emerald-300'
                                    : 'bg-white/10 text-slate-300'
                                }`}
                              >
                                {tgt.shaderHeapMb != null ? `${tgt.shaderHeapMb} MB` : 'Padrão'}
                              </span>
                            </div>
                          ))}
                        </div>
                      )}
                    </div>

                    {/* Persistent Cache & Turbo Pipeline Precompile */}
                    <div className="hive-panel rounded-2xl p-5 space-y-3">
                      <div className="flex flex-wrap items-center justify-between gap-3">
                        <div className="flex items-start gap-2.5">
                          <Database className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
                          <div>
                            <h2 className="text-sm font-bold text-white">
                              {lang === 'pt-BR'
                                ? 'Cache Persistente & Pré-Compilação Turbo de Pipelines'
                                : 'Persistent Cache & Turbo Pipeline Precompile'}
                            </h2>
                            <p className="mt-0.5 text-[11px] leading-relaxed text-slate-400">
                              {lang === 'pt-BR'
                                ? 'Shaders e pipelines compilados ficam salvos em %LOCALAPPDATA%\\HiVE Station\\cache\\ e sobrevivem a atualizações e recompilações das builds (sem travamentos ao atualizar).'
                                : 'Compiled shaders and pipelines persist inside %LOCALAPPDATA%\\HiVE Station\\cache\\ across port updates and rebuilds (no shader stutter resets on update).'}
                            </p>
                          </div>
                        </div>

                        <button
                          type="button"
                          disabled={busyAction !== null || !selected.executable}
                          onClick={() =>
                            runAction('precompile', () =>
                              handlePrecompileClick(selected.entry.slug),
                            )
                          }
                          className="accent-btn inline-flex shrink-0 items-center gap-1.5 rounded-full px-4 py-2 text-xs font-extrabold disabled:cursor-not-allowed disabled:opacity-45"
                        >
                          {busyAction === 'precompile' ? (
                            <Loader2 className="h-3.5 w-3.5 animate-spin" />
                          ) : (
                            <Zap className="h-3.5 w-3.5" />
                          )}
                          {busyAction === 'precompile'
                            ? lang === 'pt-BR'
                              ? 'Pré-compilando…'
                              : 'Precompiling…'
                            : lang === 'pt-BR'
                              ? 'Pré-compilar Pipelines (Turbo)'
                              : 'Precompile Pipelines (Turbo)'}
                        </button>
                      </div>

                      {!selected.executable && (
                        <div className="rounded-xl border border-amber-400/25 bg-amber-500/10 px-3 py-2 text-[11px] text-amber-200">
                          {lang === 'pt-BR'
                            ? 'Instale ou compile esta build primeiro para pré-compilar os pipelines offline.'
                            : 'Install or build this port first to precompile pipelines offline.'}
                        </div>
                      )}

                      {(busyAction === 'precompile' || precompileProgress) && (
                        <div className="rounded-xl border border-amber-400/35 bg-black/35 p-3.5 space-y-2">
                          <div className="flex flex-wrap items-center justify-between gap-2 text-[11px]">
                            <span className="inline-flex items-center gap-1.5 font-bold text-amber-200">
                              {busyAction === 'precompile' ? (
                                <Loader2 className="h-3.5 w-3.5 animate-spin text-amber-400" />
                              ) : (
                                <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400" />
                              )}
                              {busyAction === 'precompile'
                                ? lang === 'pt-BR'
                                  ? 'Compilando pipelines para o cache persistente…'
                                  : 'Compiling pipelines into persistent cache…'
                                : lang === 'pt-BR'
                                  ? 'Pré-compilação finalizada'
                                  : 'Precompilation finished'}
                            </span>
                            <div className="flex items-center gap-2 font-mono text-[11px]">
                              {precompileProgress?.current != null &&
                                precompileProgress?.total != null && (
                                  <span className="text-slate-300">
                                    {precompileProgress.current.toLocaleString()} /{' '}
                                    {precompileProgress.total.toLocaleString()}
                                  </span>
                                )}
                              <span className="rounded-full bg-amber-400/20 px-2 py-0.5 font-bold text-amber-200">
                                {precompileProgress?.percent != null
                                  ? `${precompileProgress.percent.toFixed(1)}%`
                                  : lang === 'pt-BR'
                                    ? 'Em andamento…'
                                    : 'Running…'}
                              </span>
                            </div>
                          </div>
                          <div className="h-2 w-full overflow-hidden rounded-full bg-white/10">
                            {precompileProgress?.percent != null ? (
                              <div
                                className="h-full rounded-full bg-gradient-to-r from-amber-500 via-yellow-300 to-emerald-400 transition-all duration-300"
                                style={{
                                  width: `${Math.max(2, Math.min(100, precompileProgress.percent))}%`,
                                }}
                              />
                            ) : (
                              <div className="h-full w-1/3 animate-pulse rounded-full bg-gradient-to-r from-amber-500/80 via-yellow-300/90 to-amber-500/80" />
                            )}
                          </div>
                          {precompileProgress?.line && (
                            <div className="truncate font-mono text-[10px] text-slate-400">
                              {precompileProgress.line}
                            </div>
                          )}
                        </div>
                      )}

                      {precompileResult && (
                        <div
                          className={`rounded-xl border px-3.5 py-2.5 text-[11px] space-y-1 ${
                            precompileResult.ok
                              ? 'border-emerald-400/35 bg-emerald-500/10 text-emerald-100'
                              : 'border-amber-400/35 bg-amber-500/10 text-amber-100'
                          }`}
                        >
                          <div className="flex flex-wrap items-center justify-between gap-2 font-bold">
                            <span>{precompileResult.message}</span>
                            <span className="rounded-full bg-black/30 px-2 py-0.5 font-mono text-[10px]">
                              {precompileResult.threads} threads
                            </span>
                          </div>
                          <div className="truncate font-mono text-[10px] opacity-80">
                            Cache: {precompileResult.cacheDir}
                          </div>
                        </div>
                      )}
                    </div>

                    <div className="hive-panel rounded-2xl p-5 space-y-4">
                      <div className="flex items-center gap-2">
                        <Cpu className="h-4 w-4 text-sky-400" />
                        <h2 className="text-sm font-bold text-white">{copy.sdksTitle}</h2>
                        <InfoTip
                          text="Validação obrigatória de assinatura Authenticode Microsoft / NVIDIA / AMD (WHQL) + SHA-256."
                        />
                      </div>

                      <div className="grid gap-3 md:grid-cols-2">
                        {state.sdkCatalog.map((sdk) => {
                          const ok =
                            (sdk.id === 'agility-d3d12' && selected.sdks.hasAgilityD3d12) ||
                            (sdk.id === 'nvidia-dlss' &&
                              selected.sdks.hasDlss &&
                              selected.sdks.hasDlssD) ||
                            (sdk.id === 'nvidia-streamline' && selected.sdks.hasStreamline) ||
                            (sdk.id === 'amd-fsr' && selected.sdks.hasAmdFsr);
                          return (
                            <div
                              key={sdk.id}
                              className="rounded-2xl border border-white/10 bg-black/25 p-4 flex flex-col justify-between gap-3"
                            >
                              <div>
                                <div className="flex items-center justify-between gap-2">
                                  <span className="text-xs font-bold text-white">
                                    {lang === 'pt-BR' ? sdk.titlePt : sdk.titleEn}
                                  </span>
                                  <span
                                    className={`rounded-full px-2 py-0.5 text-[10px] font-bold ${
                                      ok
                                        ? 'bg-emerald-500/20 text-emerald-300'
                                        : 'bg-amber-500/15 text-amber-300'
                                    }`}
                                  >
                                    {ok ? 'OK' : 'Ausente'}
                                  </span>
                                </div>
                                <p className="mt-1 font-mono text-[10px] text-slate-400">
                                  {sdk.subfolder}/ · {sdk.exactDlls.join(', ')}
                                </p>
                              </div>
                              <div className="flex justify-end gap-2">
                                <button
                                  type="button"
                                  disabled={busyAction !== null}
                                  onClick={() =>
                                    runAction(`sdk-online-${sdk.id}`, async () => {
                                      const res = await stationApi.installOfficialSdk(
                                        selected.entry.slug,
                                        sdk.id,
                                      );
                                      setActionLog(res.log);
                                      const okCount = res.files.filter((v) => v.trusted).length;
                                      setStatusMessage(
                                        lang === 'pt-BR'
                                          ? `SDK oficial instalado (${okCount} DLL(s) verificadas em ${sdk.subfolder}/).`
                                          : `Official SDK installed (${okCount} verified DLL(s) in ${sdk.subfolder}/).`,
                                      );
                                    })
                                  }
                                  className="accent-btn inline-flex items-center gap-1 rounded-full px-3.5 py-1.5 text-[11px] font-bold disabled:opacity-45"
                                >
                                  {busyAction === `sdk-online-${sdk.id}` ? (
                                    <Loader2 className="h-3 w-3 animate-spin" />
                                  ) : (
                                    <Download className="h-3 w-3" />
                                  )}
                                  {ok
                                    ? lang === 'pt-BR'
                                      ? 'Atualizar'
                                      : 'Update'
                                    : lang === 'pt-BR'
                                      ? 'Instalar online'
                                      : 'Install online'}
                                </button>
                                <button
                                  type="button"
                                  onClick={() => setSdkModal(sdk)}
                                  className="rounded-full border border-white/15 bg-white/8 px-3 py-1.5 text-[11px] font-semibold text-slate-100 hover:border-amber-400/50 hover:bg-white/14"
                                >
                                  {lang === 'pt-BR' ? 'Detalhes / Pasta' : 'Details / Local'}
                                </button>
                              </div>
                            </div>
                          );
                        })}
                      </div>
                    </div>

                    {/* Live Performance Diagnostics & Toolchain */}
                    <div className="hive-panel rounded-2xl p-5 space-y-4">
                      <div className="flex flex-wrap items-center justify-between gap-3">
                        <div className="flex items-center gap-2">
                          <Activity className="h-4 w-4 text-emerald-400" />
                          <h2 className="text-sm font-bold text-white">
                            Diagnóstico de Performance & Toolchain
                          </h2>
                        </div>
                        <div className="flex gap-2">
                          <button
                            type="button"
                            disabled={busyAction !== null}
                            onClick={() =>
                              runAction('diag', async () => {
                                const [d, tc] = await Promise.all([
                                  stationApi.runDiagnostics(selected.entry.slug),
                                  stationApi.checkToolchain(),
                                ]);
                                setDiagReport(d);
                                setToolchain(tc);
                              })
                            }
                            className="accent-btn inline-flex items-center gap-1.5 rounded-full px-4 py-1.5 text-xs font-bold"
                          >
                            <Wrench className="h-3.5 w-3.5" />
                            Executar diagnóstico
                          </button>
                        </div>
                      </div>

                      {diagReport && (
                        <div className="space-y-2">
                          {diagReport.checks.map((c) => (
                            <div
                              key={c.id}
                              className="rounded-xl border border-white/10 bg-black/30 p-3 text-xs"
                            >
                              <div className="flex items-center justify-between gap-2">
                                <span className="font-bold text-slate-100">
                                  {lang === 'pt-BR' ? c.titlePt : c.titleEn}
                                </span>
                                <span
                                  className={`rounded-full px-2 py-0.5 text-[10px] font-bold uppercase ${
                                    c.severity === 'critical'
                                      ? 'bg-red-500/20 text-red-200'
                                      : c.severity === 'warn'
                                        ? 'bg-amber-500/20 text-amber-200'
                                        : c.severity === 'ok'
                                          ? 'bg-emerald-500/20 text-emerald-200'
                                          : 'bg-sky-500/20 text-sky-200'
                                  }`}
                                >
                                  {c.severity}
                                </span>
                              </div>
                              <p className="mt-1 text-slate-300">
                                {lang === 'pt-BR' ? c.summaryPt : c.summaryEn}
                              </p>
                              <div className="mt-1 font-mono text-[10px] text-slate-500">
                                {c.detail}
                              </div>
                            </div>
                          ))}
                        </div>
                      )}

                      {toolchain && (
                        <div className="grid gap-2 sm:grid-cols-3">
                          {toolchain.tools.map((tool) => (
                            <div
                              key={tool.name}
                              className="rounded-xl border border-white/10 bg-black/25 p-3 text-xs"
                            >
                              <div className="flex items-center justify-between">
                                <span className="font-mono font-bold text-slate-100">
                                  {tool.name}
                                </span>
                                <span
                                  className={
                                    tool.available ? 'text-emerald-400' : 'text-red-400'
                                  }
                                >
                                  {tool.available ? 'OK' : 'Ausente'}
                                </span>
                              </div>
                              <div className="mt-1 truncate text-[10px] text-slate-400">
                                {tool.available ? tool.version : tool.installHint}
                              </div>
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  </div>
                )}

                {/* TAB 4: SECURITY AUDIT + LIVE CONSOLE LOGS */}
                {activeTab === 'security' && (
                  <div className="space-y-4">
                    {scanReport && (
                      <div className="hive-panel rounded-2xl p-5">
                        {scanReport.findings.length === 0 ? (
                          <div className="flex items-start gap-3">
                            <CheckCircle2 className="mt-0.5 h-5 w-5 shrink-0 text-emerald-400" />
                            <div>
                              <h2 className="text-sm font-bold text-emerald-300">
                                {copy.auditCleanTitle}
                              </h2>
                              <p className="mt-1 text-xs text-slate-300">
                                {copy.auditCleanDesc}
                              </p>
                              <p className="mt-1 text-[11px] text-slate-500">
                                {scanReport.filesScanned} arquivo(s) verificados em{' '}
                                {scanReport.root}
                              </p>
                            </div>
                          </div>
                        ) : (
                          <div className="space-y-3">
                            <h2 className="text-sm font-bold text-red-300">
                              {copy.auditAlertsTitle} ({scanReport.findings.length})
                            </h2>
                            <div className="max-h-72 space-y-2 overflow-y-auto pr-1">
                              {scanReport.findings.map((f, index) => (
                                <div
                                  key={`${f.relativePath}-${f.line}-${f.rule}-${index}`}
                                  className="rounded-xl border border-white/10 bg-black/35 p-3"
                                >
                                  <div className="flex flex-wrap items-center gap-2">
                                    <span
                                      className={`rounded-full border px-2 py-0.5 text-[10px] font-bold ${severityStyle(f.severity)}`}
                                    >
                                      {severityLabel(f.severity)}
                                    </span>
                                    <span className="text-xs font-semibold text-slate-100">
                                      {lang === 'pt-BR' ? f.explanationPt : f.explanationEn}
                                    </span>
                                  </div>
                                  <div className="mt-1 font-mono text-[11px] text-slate-500">
                                    {f.rule} · {f.relativePath}:{f.line}
                                  </div>
                                </div>
                              ))}
                            </div>
                          </div>
                        )}
                      </div>
                    )}

                    {/* Live Console Logs (Game + Build/SDK Operations) */}
                    <div className="hive-panel rounded-2xl p-5 space-y-3">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex items-center gap-2">
                          <Terminal className="h-4 w-4 text-amber-400" />
                          <h2 className="text-sm font-bold text-white">
                            Console de Logs ({selected.entry.slug})
                          </h2>
                          {runningGame?.slug === selected.entry.slug && (
                            <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/20 px-2 py-0.5 text-[10px] font-bold text-emerald-300">
                              <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-emerald-400" />
                              Ao vivo (PID {runningGame.pid})
                            </span>
                          )}
                        </div>

                        <div className="flex flex-wrap items-center gap-1.5">
                          {(
                            [
                              ['all', 'Tudo'],
                              ['game', 'Jogo'],
                              ['ops', 'Build & SDKs'],
                            ] as const
                          ).map(([id, label]) => (
                            <button
                              key={id}
                              type="button"
                              onClick={() => setLogFilter(id)}
                              className={`rounded-full px-2.5 py-1 text-[10.5px] font-bold transition-all ${
                                logFilter === id
                                  ? 'accent-btn'
                                  : 'border border-white/12 bg-white/6 text-slate-300 hover:bg-white/12'
                              }`}
                            >
                              {label}
                            </button>
                          ))}

                          <button
                            type="button"
                            onClick={() => {
                              const lines =
                                logFilter === 'game'
                                  ? gameLog
                                  : logFilter === 'ops'
                                    ? [...opsLog, ...actionLog]
                                    : [...opsLog, ...actionLog, ...gameLog];
                              void navigator.clipboard
                                ?.writeText(lines.join('\n'))
                                .then(() => {
                                  setCopiedLog(true);
                                  window.setTimeout(() => setCopiedLog(false), 1800);
                                });
                            }}
                            className="inline-flex items-center gap-1 rounded-full border border-white/15 bg-white/8 px-2.5 py-1 text-[10.5px] text-slate-200 hover:bg-white/15"
                          >
                            <Copy className="h-3 w-3" />
                            {copiedLog ? 'Copiado!' : 'Copiar'}
                          </button>

                          <button
                            type="button"
                            onClick={() =>
                              stationApi
                                .openManagedFolder('logs')
                                .catch((e) => setErrorMessage(String(e)))
                            }
                            className="inline-flex items-center gap-1 rounded-full border border-white/15 bg-white/8 px-2.5 py-1 text-[10.5px] text-slate-200 hover:bg-white/15"
                          >
                            <FolderOpen className="h-3 w-3" />
                            Pasta
                          </button>

                          <button
                            type="button"
                            onClick={() => {
                              stationApi
                                .readPortLog(selected.entry.slug, 250)
                                .then(setGameLog)
                                .catch(() => {});
                              stationApi
                                .readPortOpsLog(selected.entry.slug, 250)
                                .then(setOpsLog)
                                .catch(() => {});
                            }}
                            className="inline-flex items-center gap-1 rounded-full border border-white/15 bg-white/8 px-2.5 py-1 text-[10.5px] text-slate-200 hover:bg-white/15"
                          >
                            <RefreshCw className="h-3 w-3" />
                            Atualizar
                          </button>
                        </div>
                      </div>

                      <pre className="max-h-80 overflow-auto rounded-xl border border-white/10 bg-black/65 p-3 font-mono text-[11px] leading-relaxed text-slate-200">
                        {(() => {
                          const lines =
                            logFilter === 'game'
                              ? gameLog
                              : logFilter === 'ops'
                                ? [...opsLog, ...actionLog]
                                : [
                                    ...(opsLog.length > 0 ? ['--- [Operações & Build] ---', ...opsLog] : []),
                                    ...(actionLog.length > 0 ? ['--- [Sessão Atual] ---', ...actionLog] : []),
                                    ...(gameLog.length > 0 ? ['--- [Execução do Jogo] ---', ...gameLog] : []),
                                  ];
                          return lines.length > 0
                            ? lines.join('\n')
                            : 'Nenhum log registrado ainda para esta build.';
                        })()}
                      </pre>
                    </div>
                  </div>
                )}
              </>
            )}
          </div>
        </section>
      )}

      {/* Official SDK Transparency Modal */}
      {sdkModal && selected && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm">
          <div className="hive-panel w-full max-w-lg rounded-3xl p-6 space-y-4">
            <div className="flex items-start justify-between gap-2">
              <div>
                <div className="text-[11px] font-bold uppercase tracking-wider text-amber-300">
                  Confirmação de Transparência · SDK Oficial
                </div>
                <h3 className="mt-1 text-base font-bold text-white">
                  {lang === 'pt-BR' ? sdkModal.titlePt : sdkModal.titleEn}
                </h3>
              </div>
              <button
                type="button"
                onClick={() => setSdkModal(null)}
                className="rounded-lg p-1 text-slate-400 hover:bg-white/10 hover:text-white"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="space-y-2 rounded-2xl border border-white/10 bg-black/40 p-3.5 font-mono text-[11px] text-slate-200">
              <div>Fornecedor: {sdkModal.vendor}</div>
              <div className="break-all">URL Oficial: {sdkModal.officialUrl}</div>
              <div>DLLs Exatas: {sdkModal.exactDlls.join(', ')}</div>
              <div>
                Destino: {selected.installDir}\{sdkModal.subfolder}
              </div>
              <div className="text-emerald-300">
                Verificação: {lang === 'pt-BR' ? sdkModal.integrityCheckPt : sdkModal.integrityCheckEn}
              </div>
            </div>

            <div className="flex flex-wrap justify-end gap-2">
              <button
                type="button"
                onClick={async () => {
                  const picked = await stationApi.pickFolder('Selecionar pasta com o SDK oficial');
                  if (!picked) return;
                  setSdkModal(null);
                  await runAction('sdk-import', async () => {
                    const res = await stationApi.syncOfficialSdk(
                      selected.entry.slug,
                      sdkModal.id,
                      picked,
                    );
                    const okCount = res.filter((v) => v.trusted).length;
                    setStatusMessage(
                      `SDK validado com Authenticode: ${okCount} DLL(s) oficiais instaladas em ${sdkModal.subfolder}/`,
                    );
                  });
                }}
                className="rounded-full border border-white/15 bg-white/8 px-4 py-2 text-xs font-semibold text-slate-100 hover:bg-white/15"
              >
                Importar de pasta
              </button>
              <button
                type="button"
                onClick={async () => {
                  const id = sdkModal.id;
                  const sub = sdkModal.subfolder;
                  setSdkModal(null);
                  await runAction('sdk-online-modal', async () => {
                    const res = await stationApi.installOfficialSdk(selected.entry.slug, id);
                    setActionLog(res.log);
                    const okCount = res.files.filter((v) => v.trusted).length;
                    setStatusMessage(
                      `SDK oficial baixado e verificado (${okCount} DLL(s) válidas em ${sub}/).`,
                    );
                  });
                }}
                className="accent-btn inline-flex items-center gap-1.5 rounded-full px-4 py-2 text-xs font-bold"
              >
                <Download className="h-3.5 w-3.5" />
                Instalar online (oficial)
              </button>
              <button
                type="button"
                onClick={async () => {
                  const id = sdkModal.id;
                  const sub = sdkModal.subfolder;
                  setSdkModal(null);
                  await runAction('sdk-sync', async () => {
                    const res = await stationApi.syncOfficialSdk(selected.entry.slug, id, null);
                    const okCount = res.filter((v) => v.trusted).length;
                    setStatusMessage(
                      `SDK sincronizado de cópia local assinada (${okCount} DLLs válidas em ${sub}/).`,
                    );
                  });
                }}
                className="rounded-full border border-white/15 bg-white/8 px-4 py-2 text-xs font-semibold text-slate-100 hover:bg-white/15"
              >
                Sincronizar cópia local
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

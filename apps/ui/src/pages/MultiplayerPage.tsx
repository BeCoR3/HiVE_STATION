import {
  AlertTriangle,
  CheckCircle2,
  CloudDownload,
  Copy,
  FolderOpen,
  Globe,
  Loader2,
  Lock,
  Play,
  Radio,
  RefreshCw,
  Search,
  ShieldAlert,
  ShieldCheck,
  Square,
  Star,
  Terminal,
  Users,
  Wifi,
} from 'lucide-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { isTauriDesktop, stationApi } from '../api/station';
import type { Lang } from '../i18n/strings';
import type {
  AppSettings,
  BootstrapState,
  MpPingResult,
  MpServerEntry,
  MpSettings,
  MultiplayerState,
} from '../types/station';

interface MultiplayerPageProps {
  state: BootstrapState;
  lang: Lang;
  onRefresh: () => Promise<void>;
  onSettingsUpdated: (settings: AppSettings) => void;
  onGameRunningChange?: (running: boolean) => void;
}

type ServerFilter = 'all' | 'favorites' | 'open';

export function MultiplayerPage({
  state,
  lang,
  onRefresh,
  onSettingsUpdated,
  onGameRunningChange,
}: MultiplayerPageProps) {
  const isPt = lang === 'pt-BR';
  const [mp, setMp] = useState<MultiplayerState | null>(null);
  const [draft, setDraft] = useState<MpSettings | null>(null);
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<ServerFilter>('all');
  const [directTarget, setDirectTarget] = useState('');
  const [pingResult, setPingResult] = useState<MpPingResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [installingHostSlug, setInstallingHostSlug] = useState<string | null>(null);
  const [syncingList, setSyncingList] = useState(false);
  const [launchingId, setLaunchingId] = useState<string | null>(null);
  const [runningMp, setRunningMp] = useState<{ slug: string; pid: number } | null>(null);
  const [mpLogs, setMpLogs] = useState<string[]>([]);
  const [copiedMpLog, setCopiedMpLog] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const loadState = useCallback(async () => {
    const next = await stationApi.getMultiplayerState();
    setMp(next);
    setDraft(next.settings);
  }, []);

  useEffect(() => {
    loadState().catch((e) => setError(String(e)));
  }, [loadState]);

  const activeHostSlug = draft?.preferredHostSlug ?? 'hivequeen-victory';

  const refreshMpLogs = useCallback(async (slug: string) => {
    if (!isTauriDesktop()) return;
    try {
      const [ops, game] = await Promise.all([
        stationApi.readPortOpsLog(slug, 120).catch(() => [] as string[]),
        stationApi.readPortLog(slug, 200).catch(() => [] as string[]),
      ]);
      const combined = [
        ...(ops.length > 0 ? ['--- [Build & Operações] ---', ...ops] : []),
        ...(game.length > 0 ? ['--- [Sessão do Jogo / AmericasM] ---', ...game] : []),
      ];
      setMpLogs(combined);
    } catch {
      /* ignore */
    }
  }, []);

  useEffect(() => {
    void refreshMpLogs(activeHostSlug);
  }, [activeHostSlug, refreshMpLogs]);

  useEffect(() => {
    onGameRunningChange?.(runningMp !== null);
    return () => {
      onGameRunningChange?.(false);
    };
  }, [runningMp, onGameRunningChange]);

  // Live PID monitor + auto-tailing log while Multiplayer is running
  useEffect(() => {
    if (!runningMp || !isTauriDesktop()) return;
    let cancelled = false;
    const timer = window.setInterval(async () => {
      try {
        const alive = await stationApi.checkProcessRunning(runningMp.pid);
        await refreshMpLogs(runningMp.slug);
        if (cancelled) return;
        if (!alive) {
          setRunningMp(null);
          const game = await stationApi.readPortLog(runningMp.slug, 120).catch(() => [] as string[]);
          const fatal = [...game]
            .reverse()
            .map((l) => l.trim())
            .find(
              (l) =>
                l.includes('Error:') ||
                l.includes('ERROR') ||
                l.includes('fatal') ||
                l.includes('panicked'),
            );
          if (fatal) {
            setError(`A sessão Multiplayer encerrou: ${fatal}`);
          } else {
            setNotice('Sessão Multiplayer finalizada.');
          }
        }
      } catch {
        /* ignore */
      }
    }, 1800);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [runningMp, refreshMpLogs]);

  async function ensureGameFolderConfigured(): Promise<boolean> {
    if (state.settings.gameFolder && state.settings.gameFolder.trim()) {
      return true;
    }
    const picked = await stationApi.pickFolder(
      isPt
        ? 'Selecione a pasta do GTA VI (contendo game_scarlett_master.exe)'
        : 'Select GTA VI folder (containing game_scarlett_master.exe)',
    );
    if (!picked) return false;
    const check = await stationApi.verifyGameIntegrity(picked, state.settings.trustedGameSha256);
    if (check.status === 'missing') {
      throw new Error(
        isPt
          ? 'game_scarlett_master.exe não encontrado na pasta selecionada.'
          : 'game_scarlett_master.exe was not found in the selected folder.',
      );
    }
    const saved = await stationApi.saveSettings({
      ...state.settings,
      gameFolder: picked,
    });
    onSettingsUpdated(saved);
    return true;
  }

  async function saveDraft(next: MpSettings) {
    setDraft(next);
    try {
      const saved = await stationApi.saveMultiplayerSettings(next);
      setDraft(saved);
      setMp((prev) => (prev ? { ...prev, settings: saved } : prev));
    } catch (e) {
      setError(String(e));
    }
  }

  async function refreshServers() {
    setSyncingList(true);
    setError(null);
    setNotice(null);
    try {
      const snapshot = await stationApi.refreshMultiplayerServers(draft?.masterlistUrl);
      setMp((prev) => (prev ? { ...prev, cachedServers: snapshot } : prev));
      setNotice(
        isPt
          ? `${snapshot.servers.length} servidor(es) carregado(s) via HTTPS TLS.`
          : `${snapshot.servers.length} server(s) fetched over HTTPS TLS.`,
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setSyncingList(false);
    }
  }

  async function prepareClient(pickCustomFolder = false) {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      let sourceDir: string | null = null;
      if (pickCustomFolder) {
        sourceDir = await stationApi.pickFolder(
          isPt
            ? 'Selecione a pasta HiVEEdition_AmericasM'
            : 'Select HiVEEdition_AmericasM source folder',
        );
        if (!sourceDir) {
          setBusy(false);
          return;
        }
      }
      const status = await stationApi.prepareMultiplayerClient(sourceDir);
      setMp((prev) => (prev ? { ...prev, clientStatus: status } : prev));
      setNotice(
        isPt
          ? `Cliente blindado americasm.dll instalado e pinado com SHA-256 (${status.sha256?.slice(0, 12)}…).`
          : `Hardened americasm.dll installed and SHA-256 pinned (${status.sha256?.slice(0, 12)}…).`,
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function installOrUpdateHost(slug: string) {
    setInstallingHostSlug(slug);
    setError(null);
    setNotice(null);
    try {
      const out = await stationApi.installOfficialPrebuilt(slug);
      await loadState();
      await onRefresh();
      await refreshMpLogs(slug);
      setNotice(
        isPt
          ? `Build host instalada e verificada por SHA-256 (${out.value.sha256.slice(0, 12)}…) — pronta para Multiplayer!`
          : `Host build installed and SHA-256 verified (${out.value.sha256.slice(0, 12)}…) — ready for Multiplayer!`,
      );
    } catch (e) {
      setError(String(e));
      await refreshMpLogs(slug);
    } finally {
      setInstallingHostSlug(null);
    }
  }

  async function pingDirect() {
    if (!directTarget.trim()) return;
    setBusy(true);
    setError(null);
    try {
      const res = await stationApi.pingMultiplayerServer(directTarget);
      setPingResult(res);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  function hostDisplayName(slug: string): string {
    if (slug === 'hivequeen-vodka') return 'HiVE EDITION — Vodka';
    if (slug === 'hivequeen-larp') return 'HiVE EDITION — CNF';
    return 'HiVE EDITION — Bogdy';
  }

  async function connectAndLaunch(target: string, label: string) {
    if (!draft) return;
    setLaunchingId(target);
    setError(null);
    setNotice(null);
    try {
      const hasGame = await ensureGameFolderConfigured();
      if (!hasGame) {
        setLaunchingId(null);
        return;
      }
      await stationApi.saveMultiplayerSettings(draft);
      const res = await stationApi.launchMultiplayerServer(draft.preferredHostSlug, target);
      setRunningMp({ slug: draft.preferredHostSlug, pid: res.pid });
      await refreshMpLogs(draft.preferredHostSlug);
      setNotice(
        isPt
          ? `Conectando a "${label}" (PID ${res.pid}) via ${hostDisplayName(draft.preferredHostSlug)} com data-mp isolada!`
          : `Launching "${label}" (PID ${res.pid}) via ${hostDisplayName(draft.preferredHostSlug)} with isolated data-mp!`,
      );
    } catch (e) {
      setError(String(e));
      await refreshMpLogs(draft.preferredHostSlug);
    } finally {
      setLaunchingId(null);
    }
  }

  async function stopRunningMultiplayer() {
    if (!runningMp) return;
    setBusy(true);
    try {
      await stationApi.stopRunningPort(runningMp.pid);
      setRunningMp(null);
      setNotice('Processo do jogo encerrado com segurança.');
      await refreshMpLogs(activeHostSlug);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  function toggleFavorite(serverId: string) {
    if (!draft) return;
    const exists = draft.favorites.includes(serverId);
    const favorites = exists
      ? draft.favorites.filter((id) => id !== serverId)
      : [...draft.favorites, serverId];
    void saveDraft({ ...draft, favorites });
  }

  const servers: MpServerEntry[] = useMemo(() => {
    const raw = mp?.cachedServers?.servers ?? [];
    const q = query.trim().toLowerCase();
    const favs = new Set(draft?.favorites ?? []);
    return raw.filter((s) => {
      if (filter === 'favorites' && !favs.has(s.serverId)) return false;
      if (filter === 'open' && s.whitelisted) return false;
      if (!q) return true;
      return (
        s.name.toLowerCase().includes(q) ||
        s.tags.some((tag) => tag.toLowerCase().includes(q)) ||
        (s.description ?? '').toLowerCase().includes(q)
      );
    });
  }, [mp?.cachedServers, query, filter, draft?.favorites]);

  if (!mp || !draft) {
    return (
      <div className="p-6 text-sm text-slate-300">
        {isPt ? 'Carregando Multiplayer…' : 'Loading Multiplayer…'}
      </div>
    );
  }

  const cs = mp.clientStatus;
  const hostReady =
    draft.preferredHostSlug === 'hivequeen-victory'
      ? cs.bogdyReady && cs.bogdyMpCompatible
      : draft.preferredHostSlug === 'hivequeen-vodka'
        ? cs.vodkaReady && cs.vodkaMpCompatible
        : cs.cnfReady && cs.cnfMpCompatible;

  const hostsList: Array<{
    slug: string;
    label: string;
    ready: boolean;
    needsUpdate: boolean;
  }> = [
    {
      slug: 'hivequeen-victory',
      label: 'HiVE — Bogdy',
      ready: cs.bogdyReady && cs.bogdyMpCompatible,
      needsUpdate: cs.bogdyReady && !cs.bogdyMpCompatible,
    },
    {
      slug: 'hivequeen-vodka',
      label: 'HiVE — Vodka',
      ready: cs.vodkaReady && cs.vodkaMpCompatible,
      needsUpdate: cs.vodkaReady && !cs.vodkaMpCompatible,
    },
    {
      slug: 'hivequeen-larp',
      label: 'HiVE — CNF',
      ready: cs.cnfReady && cs.cnfMpCompatible,
      needsUpdate: cs.cnfReady && !cs.cnfMpCompatible,
    },
  ];

  return (
    <div className="mx-auto max-w-6xl space-y-5 p-6">
      {/* Header */}
      <div className="hive-honeycomb-hero rounded-3xl p-6">
        <div className="relative z-10 flex flex-wrap items-center justify-between gap-4">
          <div className="space-y-1">
            <div className="inline-flex items-center gap-2 rounded-full border border-emerald-400/35 bg-emerald-500/15 px-3 py-1 text-[11px] font-bold text-emerald-200">
              <ShieldCheck className="h-3.5 w-3.5" />
              {isPt
                ? 'AmericasM Blindado · Bogdy, Vodka & CNF Nativos'
                : 'Hardened AmericasM · Native Bogdy, Vodka & CNF'}
            </div>
            <h1 className="text-2xl font-black tracking-tight text-white">
              {isPt ? 'Multiplayer · Cidades & Servidores' : 'Multiplayer · Cities & Servers'}
            </h1>
            <p className="max-w-2xl text-xs text-slate-300">
              {isPt
                ? 'Substitui completamente o launcher externo do AmericasM: zero auto-update silencioso, zero PowerShell oculto, saves do Singleplayer 100% isolados em data-mp\\ e cliente americasm.dll validado por SHA-256 antes de abrir.'
                : 'Fully replaces the external AmericasM launcher: zero silent auto-update, zero hidden PowerShell, singleplayer saves isolated from data-mp\\, and SHA-256 verified americasm.dll on launch.'}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {runningMp && (
              <button
                type="button"
                disabled={busy}
                onClick={stopRunningMultiplayer}
                className="inline-flex items-center gap-2 rounded-full bg-red-500 px-4 py-2 text-xs font-extrabold text-white shadow-lg shadow-red-500/30 hover:bg-red-400 disabled:opacity-50"
              >
                <Square className="h-3.5 w-3.5 fill-current" />
                Encerrar MP (PID {runningMp.pid})
              </button>
            )}
            <button
              type="button"
              disabled={syncingList}
              onClick={refreshServers}
              className="accent-btn inline-flex items-center gap-2 rounded-full px-4 py-2 text-xs font-extrabold disabled:opacity-50"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${syncingList ? 'animate-spin' : ''}`} />
              {isPt ? 'Atualizar Servidores' : 'Refresh Servers'}
            </button>
          </div>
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

      {/* Top Grid: Hardened Client Status + Host/Profile/Privacy Controls */}
      <div className="grid gap-4 lg:grid-cols-2">
        {/* Card 1: Hardened Client DLL & Host Selection */}
        <div className="hive-panel rounded-3xl p-5 space-y-4">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              {cs.verified ? (
                <CheckCircle2 className="h-4 w-4 text-emerald-400" />
              ) : (
                <ShieldAlert className="h-4 w-4 text-amber-400" />
              )}
              <h2 className="text-sm font-bold text-white">
                {isPt ? 'Cliente Blindado (americasm.dll)' : 'Hardened Client (americasm.dll)'}
              </h2>
            </div>
            <span
              className={`rounded-full px-2.5 py-0.5 text-[10px] font-bold ${
                cs.verified
                  ? 'border border-emerald-400/40 bg-emerald-500/15 text-emerald-200'
                  : 'border border-amber-400/40 bg-amber-500/15 text-amber-200'
              }`}
            >
              {cs.verified
                ? isPt
                  ? 'SHA-256 Verificado'
                  : 'SHA-256 Verified'
                : isPt
                  ? 'Precisa Preparar'
                  : 'Setup Needed'}
            </span>
          </div>

          <div className="rounded-2xl border border-white/10 bg-black/35 p-3 font-mono text-[11px] text-slate-300 space-y-1">
            <div className="truncate">DLL: {cs.dllPath}</div>
            <div className="truncate">
              SHA-256: {cs.sha256 ? cs.sha256 : isPt ? 'Não instalado' : 'Not installed'}
            </div>
            <div className="truncate">
              {isPt ? 'Assinaturas AOB' : 'AOB Signatures'}:{' '}
              <span className={cs.signaturesInstalled ? 'text-emerald-300' : 'text-amber-300'}>
                {cs.signaturesInstalled
                  ? 'americasm-signatures.toml OK'
                  : isPt
                    ? 'Ausente — clique em Preparar / Atualizar abaixo'
                    : 'Missing — click Prepare / Update below'}
              </span>
            </div>
            <div className="pt-1 text-[10px] font-sans text-slate-400">
              {isPt
                ? 'Menus in-game: ESC (Mapa, Keybinds e Voz MP) · F8 (Console) · T (Chat) · Z (Placar) · N (Voz PTT)'
                : 'In-game menus: ESC (MP Map, Keybinds & Voice) · F8 (Console) · T (Chat) · Z (Scoreboard) · N (Voice PTT)'}
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={busy || installingHostSlug !== null}
              onClick={() => prepareClient(false)}
              className="accent-btn inline-flex items-center gap-1.5 rounded-full px-4 py-2 text-xs font-extrabold disabled:opacity-50"
            >
              {busy ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <CloudDownload className="h-3.5 w-3.5" />
              )}
              {cs.verified
                ? isPt
                  ? 'Atualizar / Revalidar DLL (1 clique)'
                  : 'Update / Reverify DLL (1-click)'
                : isPt
                  ? 'Preparar Cliente Blindado (1 clique)'
                  : 'Prepare Hardened Client (1-click)'}
            </button>
            <button
              type="button"
              disabled={busy || installingHostSlug !== null}
              onClick={() => prepareClient(true)}
              className="inline-flex items-center gap-1 rounded-full border border-white/10 bg-transparent px-3 py-1.5 text-[11px] font-medium text-slate-400 hover:border-white/25 hover:bg-white/5 hover:text-slate-200 disabled:opacity-50"
            >
              <FolderOpen className="h-3 w-3" />
              {isPt ? 'Avançado: pasta fonte' : 'Advanced: source folder'}
            </button>
          </div>

          {/* Host Selector: Bogdy vs Vodka vs CNF */}
          <div className="border-t border-white/10 pt-3 space-y-2.5">
            <div className="text-xs font-bold text-slate-200">
              {isPt ? 'Build Blindada para Rodar o Multiplayer' : 'Hardened Build Host'}
            </div>
            <div className="grid grid-cols-3 gap-2">
              {hostsList.map(({ slug, label, ready, needsUpdate }) => {
                const active = draft.preferredHostSlug === slug;
                return (
                  <button
                    key={slug}
                    type="button"
                    onClick={() => void saveDraft({ ...draft, preferredHostSlug: slug })}
                    className={`rounded-2xl border p-2.5 text-left transition-all ${
                      active
                        ? 'accent-ring-active text-white'
                        : 'border-white/10 bg-black/25 text-slate-300 hover:border-white/25'
                    }`}
                  >
                    <div className="truncate text-[11.5px] font-extrabold">{label}</div>
                    <div
                      className={`mt-0.5 text-[9.5px] ${
                        ready
                          ? 'font-semibold text-emerald-300'
                          : needsUpdate
                            ? 'font-semibold text-amber-300'
                            : 'text-slate-400'
                      }`}
                    >
                      {ready
                        ? isPt
                          ? '✔ Pronta'
                          : '✔ Ready'
                        : needsUpdate
                          ? isPt
                            ? '⚠ Atualizar'
                            : '⚠ Update'
                          : isPt
                            ? '⚠ Não instalada'
                            : '⚠ Not installed'}
                    </div>
                  </button>
                );
              })}
            </div>

            {!hostReady && (
              <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-amber-400/45 bg-amber-500/12 p-3 text-xs text-amber-100">
                <div className="flex min-w-0 flex-1 items-start gap-2">
                  <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-300" />
                  <span className="text-[11px] leading-relaxed">
                    {isPt
                      ? `Instale ou atualize ${hostDisplayName(draft.preferredHostSlug)} em 1 clique (com shaders DXIL e suporte nativo a Multiplayer).`
                      : `Install or update ${hostDisplayName(draft.preferredHostSlug)} in 1 click (includes DXIL shaders and native MP support).`}
                  </span>
                </div>
                <button
                  type="button"
                  disabled={busy || installingHostSlug !== null}
                  onClick={() => installOrUpdateHost(draft.preferredHostSlug)}
                  className="inline-flex shrink-0 items-center gap-1.5 rounded-full border border-amber-300/60 bg-amber-400/25 px-3.5 py-1.5 text-xs font-extrabold text-amber-50 transition-colors hover:bg-amber-400/35 disabled:opacity-50"
                >
                  {installingHostSlug === draft.preferredHostSlug ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <CloudDownload className="h-3.5 w-3.5" />
                  )}
                  {installingHostSlug === draft.preferredHostSlug
                    ? isPt
                      ? 'Instalando…'
                      : 'Installing…'
                    : isPt
                      ? `Instalar ${hostDisplayName(draft.preferredHostSlug)} (1 clique)`
                      : `Install ${hostDisplayName(draft.preferredHostSlug)} (1-click)`}
                </button>
              </div>
            )}
          </div>
        </div>

        {/* Card 2: Nickname, Direct Connect & Privacy Toggles */}
        <div className="hive-panel rounded-3xl p-5 space-y-4">
          <h2 className="text-sm font-bold text-white">
            {isPt ? 'Identidade, Privacidade & Conexão Direta' : 'Identity, Privacy & Direct Connect'}
          </h2>

          <div className="space-y-1.5">
            <label className="text-xs font-semibold text-slate-300">
              {isPt ? 'Seu Nickname nas Cidades' : 'In-game Nickname'}
            </label>
            <div className="flex gap-2">
              <input
                type="text"
                maxLength={32}
                value={draft.nickname}
                onChange={(e) => setDraft({ ...draft, nickname: e.target.value })}
                onBlur={() => void saveDraft(draft)}
                className="min-w-0 flex-1 rounded-full border border-white/12 bg-black/35 px-4 py-2 text-xs text-white focus:border-amber-400/50 focus:outline-none"
              />
            </div>
          </div>

          {/* Direct Connect */}
          <div className="space-y-1.5">
            <label className="text-xs font-semibold text-slate-300">
              {isPt ? 'Conexão Direta (IP:porta ou link de convite)' : 'Direct Connect (IP:port or join URL)'}
            </label>
            <div className="flex flex-wrap gap-2">
              <input
                type="text"
                value={directTarget}
                onChange={(e) => setDirectTarget(e.target.value)}
                placeholder="127.0.0.1:30120 ou https://americasm.tech/join/..."
                className="min-w-0 flex-1 rounded-full border border-white/12 bg-black/35 px-4 py-2 font-mono text-xs text-white focus:border-amber-400/50 focus:outline-none"
              />
              <button
                type="button"
                disabled={busy || !directTarget.trim()}
                onClick={pingDirect}
                className="inline-flex items-center gap-1.5 rounded-full border border-sky-400/40 bg-sky-500/15 px-3.5 py-2 text-xs font-bold text-sky-200 hover:bg-sky-500/25 disabled:opacity-40"
              >
                <Wifi className="h-3.5 w-3.5" />
                Ping
              </button>
              <button
                type="button"
                disabled={!cs.verified || !hostReady || !directTarget.trim() || launchingId !== null}
                onClick={() => connectAndLaunch(directTarget, directTarget)}
                className="accent-btn inline-flex items-center gap-1.5 rounded-full px-4 py-2 text-xs font-extrabold disabled:opacity-40"
              >
                {launchingId === directTarget ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Play className="h-3.5 w-3.5" />
                )}
                {isPt ? 'Conectar' : 'Connect'}
              </button>
            </div>
            {pingResult && (
              <div className="rounded-xl border border-white/10 bg-black/35 px-3 py-2 text-[11px] text-slate-300">
                <strong className={pingResult.reachable ? 'text-emerald-300' : 'text-red-300'}>
                  {pingResult.rttMs !== null ? `${pingResult.rttMs} ms` : pingResult.reachable ? 'OK' : 'Falha'}
                </strong>{' '}
                · {pingResult.note}
              </div>
            )}
          </div>

          {/* Privacy Opt-In Toggles */}
          <div className="border-t border-white/10 pt-3 space-y-2">
            <div className="text-[11px] font-bold text-slate-300">
              {isPt
                ? 'Privacidade (Desligado por padrão · Opt-in para cidades com Whitelist)'
                : 'Privacy (Off by default · Opt-in for whitelisted servers)'}
            </div>
            <label className="flex cursor-pointer items-center justify-between gap-3 rounded-xl border border-white/8 bg-black/25 px-3 py-2 text-xs text-slate-200">
              <span>{isPt ? 'Compartilhar ID do Discord / Rich Presence' : 'Share Discord User ID / Rich Presence'}</span>
              <input
                type="checkbox"
                checked={draft.allowDiscordIdentity}
                onChange={(e) =>
                  void saveDraft({ ...draft, allowDiscordIdentity: e.target.checked })
                }
                className="h-4 w-4 accent-amber-400"
              />
            </label>
            <label className="flex cursor-pointer items-center justify-between gap-3 rounded-xl border border-white/8 bg-black/25 px-3 py-2 text-xs text-slate-200">
              <span>{isPt ? 'Permitir integração Steam (Whitelist Steam)' : 'Allow Steam Presence / Ticket'}</span>
              <input
                type="checkbox"
                checked={draft.allowSteamIdentity}
                onChange={(e) =>
                  void saveDraft({ ...draft, allowSteamIdentity: e.target.checked })
                }
                className="h-4 w-4 accent-amber-400"
              />
            </label>
          </div>
        </div>
      </div>

      {/* Server Browser List */}
      <div className="hive-panel rounded-3xl p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <Radio className="h-4 w-4 text-emerald-400" />
            <h2 className="text-sm font-bold text-white">
              {isPt ? 'Lista de Servidores Públicos (AmericasM)' : 'Public Server Directory (AmericasM)'}
            </h2>
            <span className="rounded-full bg-white/10 px-2.5 py-0.5 text-[11px] font-bold text-slate-200">
              {servers.length}
            </span>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <div className="relative">
              <Search className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-slate-400" />
              <input
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder={isPt ? 'Buscar cidade, RP, freeroam…' : 'Search city, RP, freeroam…'}
                className="w-56 rounded-full border border-white/12 bg-black/35 py-1.5 pl-8 pr-3 text-xs text-white focus:border-amber-400/50 focus:outline-none"
              />
            </div>
            {(
              [
                ['all', isPt ? 'Todos' : 'All'],
                ['open', isPt ? 'Abertos' : 'Open'],
                ['favorites', isPt ? 'Favoritos' : 'Favorites'],
              ] as Array<[ServerFilter, string]>
            ).map(([id, label]) => (
              <button
                key={id}
                type="button"
                onClick={() => setFilter(id)}
                className={`rounded-full px-3 py-1.5 text-xs font-bold transition-all ${
                  filter === id
                    ? 'accent-btn'
                    : 'border border-white/10 bg-black/25 text-slate-300 hover:bg-white/10'
                }`}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        {servers.length === 0 ? (
          <div className="rounded-2xl border border-white/10 bg-black/25 p-8 text-center space-y-2">
            <Globe className="mx-auto h-7 w-7 text-slate-500" />
            <p className="text-xs text-slate-300">
              {mp.cachedServers === null
                ? isPt
                  ? 'Modo Offline-First ativo: clique em "Atualizar Servidores" para carregar as cidades online.'
                  : 'Offline-First mode: click "Refresh Servers" to fetch live servers.'
                : isPt
                  ? 'Nenhum servidor encontrado para esse filtro.'
                  : 'No servers match your filter.'}
            </p>
          </div>
        ) : (
          <div className="space-y-2.5">
            {servers.map((srv) => {
              const isFav = draft.favorites.includes(srv.serverId);
              const isJoining = launchingId === srv.connectTarget;
              return (
                <div
                  key={srv.serverId}
                  className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-white/10 bg-black/30 p-4 transition-all hover:border-amber-400/35"
                >
                  <div className="min-w-0 flex-1 space-y-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <button
                        type="button"
                        onClick={() => toggleFavorite(srv.serverId)}
                        title={isPt ? 'Favoritar servidor' : 'Favorite server'}
                        className="text-slate-400 hover:text-amber-300"
                      >
                        <Star
                          className={`h-4 w-4 ${isFav ? 'fill-amber-400 text-amber-400' : ''}`}
                        />
                      </button>
                      <span className="truncate text-sm font-extrabold text-white">
                        {srv.name}
                      </span>
                      {srv.whitelisted && (
                        <span className="inline-flex items-center gap-1 rounded-full border border-amber-400/35 bg-amber-500/15 px-2 py-0.5 text-[10px] font-bold text-amber-200">
                          <Lock className="h-2.5 w-2.5" />
                          Whitelist
                        </span>
                      )}
                      {srv.resourceCount !== null && (
                        <span className="rounded-full bg-white/8 px-2 py-0.5 text-[10px] font-semibold text-slate-300">
                          {srv.resourceCount} scripts
                        </span>
                      )}
                    </div>
                    {srv.description && (
                      <p className="line-clamp-1 text-xs text-slate-400">{srv.description}</p>
                    )}
                    <div className="flex flex-wrap items-center gap-1.5">
                      {srv.tags.map((tag) => (
                        <span
                          key={tag}
                          className="rounded-full border border-white/10 bg-white/5 px-2 py-0.5 text-[10px] text-slate-300"
                        >
                          #{tag}
                        </span>
                      ))}
                    </div>
                  </div>

                  <div className="flex items-center gap-3">
                    <div className="text-right">
                      <div className="inline-flex items-center gap-1 text-xs font-extrabold text-emerald-300">
                        <Users className="h-3.5 w-3.5" />
                        {srv.players} / {srv.maxPlayers}
                      </div>
                      {srv.peak24h !== null && (
                        <div className="text-[10px] text-slate-400">
                          Pico 24h: {srv.peak24h}
                        </div>
                      )}
                    </div>

                    <button
                      type="button"
                      disabled={!cs.verified || !hostReady || launchingId !== null}
                      onClick={() => connectAndLaunch(srv.connectTarget, srv.name)}
                      title={
                        !cs.verified
                          ? isPt
                            ? 'Prepare o cliente blindado americasm.dll primeiro'
                            : 'Prepare hardened americasm.dll first'
                          : !hostReady
                            ? isPt
                              ? 'Instale a build host selecionada em 1 clique acima primeiro'
                              : 'Install the selected host build above first'
                            : isPt
                              ? 'Iniciar jogo e conectar nesta cidade'
                              : 'Launch game and join this server'
                      }
                      className="accent-btn inline-flex items-center gap-1.5 rounded-full px-4 py-2 text-xs font-extrabold disabled:opacity-40"
                    >
                      {isJoining ? (
                        <Loader2 className="h-3.5 w-3.5 animate-spin" />
                      ) : (
                        <Play className="h-3.5 w-3.5" />
                      )}
                      {isJoining
                        ? isPt
                          ? 'Iniciando…'
                          : 'Launching…'
                        : isPt
                          ? 'Conectar'
                          : 'Join'}
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Live Multiplayer Console Logs */}
      <div className="hive-panel rounded-3xl p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Terminal className="h-4 w-4 text-amber-400" />
            <h2 className="text-sm font-bold text-white">
              Console de Logs do Multiplayer ({activeHostSlug})
            </h2>
            {runningMp && (
              <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/20 px-2 py-0.5 text-[10px] font-bold text-emerald-300">
                <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-emerald-400" />
                Ao vivo (PID {runningMp.pid})
              </span>
            )}
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              onClick={() => {
                void navigator.clipboard?.writeText(mpLogs.join('\n')).then(() => {
                  setCopiedMpLog(true);
                  window.setTimeout(() => setCopiedMpLog(false), 1800);
                });
              }}
              className="inline-flex items-center gap-1 rounded-full border border-white/15 bg-white/8 px-2.5 py-1 text-[10.5px] text-slate-200 hover:bg-white/15"
            >
              <Copy className="h-3 w-3" />
              {copiedMpLog ? 'Copiado!' : 'Copiar'}
            </button>
            <button
              type="button"
              onClick={() =>
                stationApi.openManagedFolder('logs').catch((e) => setError(String(e)))
              }
              className="inline-flex items-center gap-1 rounded-full border border-white/15 bg-white/8 px-2.5 py-1 text-[10.5px] text-slate-200 hover:bg-white/15"
            >
              <FolderOpen className="h-3 w-3" />
              Pasta
            </button>
            <button
              type="button"
              onClick={() => void refreshMpLogs(activeHostSlug)}
              className="inline-flex items-center gap-1 rounded-full border border-white/15 bg-white/8 px-2.5 py-1 text-[10.5px] text-slate-200 hover:bg-white/15"
            >
              <RefreshCw className="h-3 w-3" />
              Atualizar
            </button>
          </div>
        </div>
        <pre className="max-h-64 overflow-auto rounded-2xl border border-white/10 bg-black/65 p-3 font-mono text-[11px] leading-relaxed text-slate-200">
          {mpLogs.length > 0
            ? mpLogs.join('\n')
            : 'Nenhum log de Multiplayer registrado ainda para este host.'}
        </pre>
      </div>
    </div>
  );
}

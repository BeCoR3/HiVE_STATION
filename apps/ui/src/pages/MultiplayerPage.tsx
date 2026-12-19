import {
  CheckCircle2,
  FolderOpen,
  Globe,
  Hammer,
  Lock,
  Play,
  Radio,
  RefreshCw,
  Search,
  ShieldAlert,
  ShieldCheck,
  Star,
  Users,
  Wifi,
} from 'lucide-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { stationApi } from '../api/station';
import type { Lang } from '../i18n/strings';
import type {
  MpPingResult,
  MpServerEntry,
  MpSettings,
  MultiplayerState,
} from '../types/station';

interface MultiplayerPageProps {
  lang: Lang;
}

type ServerFilter = 'all' | 'favorites' | 'open';

export function MultiplayerPage({ lang }: MultiplayerPageProps) {
  const isPt = lang === 'pt-BR';
  const [mp, setMp] = useState<MultiplayerState | null>(null);
  const [draft, setDraft] = useState<MpSettings | null>(null);
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<ServerFilter>('all');
  const [directTarget, setDirectTarget] = useState('');
  const [pingResult, setPingResult] = useState<MpPingResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [syncingList, setSyncingList] = useState(false);
  const [launchingId, setLaunchingId] = useState<string | null>(null);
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

  async function connectAndLaunch(target: string, label: string) {
    if (!draft) return;
    setLaunchingId(target);
    setError(null);
    setNotice(null);
    try {
      await stationApi.saveMultiplayerSettings(draft);
      const res = await stationApi.launchMultiplayerServer(draft.preferredHostSlug, target);
      setNotice(
        isPt
          ? `Conectando a "${label}" (PID ${res.pid}) via ${draft.preferredHostSlug === 'hivequeen-victory' ? 'HiVE EDITION — Bogdy' : 'HiVE EDITION — CNF'} com data-mp isolada!`
          : `Launching "${label}" (PID ${res.pid}) via ${draft.preferredHostSlug} with isolated data-mp!`,
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setLaunchingId(null);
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
    draft.preferredHostSlug === 'hivequeen-victory' ? cs.bogdyReady : cs.cnfReady;

  return (
    <div className="mx-auto max-w-6xl space-y-5 p-6">
      {/* Header */}
      <div className="hive-honeycomb-hero rounded-3xl p-6">
        <div className="relative z-10 flex flex-wrap items-center justify-between gap-4">
          <div className="space-y-1">
            <div className="inline-flex items-center gap-2 rounded-full border border-emerald-400/35 bg-emerald-500/15 px-3 py-1 text-[11px] font-bold text-emerald-200">
              <ShieldCheck className="h-3.5 w-3.5" />
              {isPt
                ? 'AmericasM Blindado · 100% Nativo no HiVE Station'
                : 'Hardened AmericasM · 100% Native in HiVE Station'}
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
          </div>

          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              disabled={busy}
              onClick={() => prepareClient(false)}
              className="accent-btn inline-flex items-center gap-1.5 rounded-full px-4 py-2 text-xs font-extrabold disabled:opacity-50"
            >
              <Hammer className="h-3.5 w-3.5" />
              {cs.verified
                ? isPt
                  ? 'Revalidar / Atualizar DLL'
                  : 'Reverify / Update DLL'
                : isPt
                  ? 'Preparar Cliente Blindado'
                  : 'Prepare Hardened Client'}
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={() => prepareClient(true)}
              className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-white/8 px-3.5 py-2 text-xs font-semibold text-slate-200 hover:bg-white/15 disabled:opacity-50"
            >
              <FolderOpen className="h-3.5 w-3.5" />
              {isPt ? 'Escolher pasta fonte' : 'Pick source folder'}
            </button>
          </div>

          {/* Host Selector: HiVE EDITION Bogdy vs CNF */}
          <div className="border-t border-white/10 pt-3 space-y-2">
            <div className="text-xs font-bold text-slate-200">
              {isPt ? 'Build Blindada para Rodar o Multiplayer' : 'Hardened Build Host'}
            </div>
            <div className="grid grid-cols-2 gap-2">
              {(
                [
                  ['hivequeen-victory', 'HiVE EDITION — Bogdy', cs.bogdyReady],
                  ['hivequeen-larp', 'HiVE EDITION — CNF', cs.cnfReady],
                ] as Array<[string, string, boolean]>
              ).map(([slug, label, ready]) => {
                const active = draft.preferredHostSlug === slug;
                return (
                  <button
                    key={slug}
                    type="button"
                    onClick={() => void saveDraft({ ...draft, preferredHostSlug: slug })}
                    className={`rounded-2xl border p-3 text-left transition-all ${
                      active
                        ? 'accent-ring-active text-white'
                        : 'border-white/10 bg-black/25 text-slate-300 hover:border-white/25'
                    }`}
                  >
                    <div className="text-xs font-extrabold">{label}</div>
                    <div className="mt-0.5 text-[10px] text-slate-400">
                      {ready
                        ? isPt
                          ? '✔ Instalada e pronta'
                          : '✔ Installed & ready'
                        : isPt
                          ? '⚠ Compile na Biblioteca'
                          : '⚠ Build in Library'}
                    </div>
                  </button>
                );
              })}
            </div>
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
                <Play className="h-3.5 w-3.5" />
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
                              ? 'Compile a build selecionada na Biblioteca primeiro'
                              : 'Build the selected host in Library first'
                            : isPt
                              ? 'Iniciar jogo e conectar nesta cidade'
                              : 'Launch game and join this server'
                      }
                      className="accent-btn inline-flex items-center gap-1.5 rounded-full px-4 py-2 text-xs font-extrabold disabled:opacity-40"
                    >
                      <Play className="h-3.5 w-3.5" />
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
    </div>
  );
}

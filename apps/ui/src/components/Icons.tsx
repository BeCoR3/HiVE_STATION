import { ShieldAlert } from 'lucide-react';
import type { CSSProperties } from 'react';
import type { Lang } from '../i18n/strings';
import type { PortTier } from '../types/station';

/** Official-style NVIDIA emblem badge */
export function NvidiaBadge({ compact = false }: { compact?: boolean }) {
  return (
    <span
      title="NVIDIA"
      className={`inline-flex items-center gap-0.5 rounded-full border border-[#76B900]/50 bg-[#76B900]/15 font-bold tracking-wide text-[#B4F43A] ${
        compact ? 'px-1 py-0 text-[8px]' : 'px-1.5 py-0.5 text-[9px]'
      }`}
    >
      <svg viewBox="0 0 24 24" className={`${compact ? 'h-2 w-2' : 'h-2.5 w-2.5'} fill-current`} aria-hidden="true">
        <path d="M9.7 8.4c2.8-.2 5.4 1.3 6.9 3.6-1.3 1.7-3.4 2.8-5.7 2.8-2.3 0-4.3-1.2-5.4-3 .9-1.8 2.4-3.2 4.2-3.4zm0-2.6C6.4 6 3.7 8.3 2.5 11.7c1.6 3.5 5 5.9 9 5.9 3.6 0 6.8-1.9 8.6-4.9-2.1-4.1-6-6.9-10.4-6.9z" />
      </svg>
      NV
    </span>
  );
}

/** Official-style AMD emblem badge */
export function AmdBadge({ compact = false }: { compact?: boolean }) {
  return (
    <span
      title="AMD"
      className={`inline-flex items-center gap-0.5 rounded-full border border-rose-500/50 bg-rose-500/15 font-bold tracking-wide text-rose-200 ${
        compact ? 'px-1 py-0 text-[8px]' : 'px-1.5 py-0.5 text-[9px]'
      }`}
    >
      <svg viewBox="0 0 24 24" className={`${compact ? 'h-2 w-2' : 'h-2.5 w-2.5'} fill-current`} aria-hidden="true">
        <path d="M4 4h16v16l-4.6-4.6V8.6H8.6L4 4zm0 16v-7.2l4.8-4.8v7.2h7.2L11.2 20H4z" />
      </svg>
      AMD
    </span>
  );
}

export function eloName(tier: PortTier, rank: number, lang: Lang): string {
  if (tier === 'hive') {
    if (rank === 1) return lang === 'pt-BR' ? '1º · Colmeia Imperial' : '1st · Imperial Hive';
    if (rank === 2) return lang === 'pt-BR' ? '2º · Colmeia Criogênica' : '2nd · Cryo Prism Hive';
    if (rank === 3) return lang === 'pt-BR' ? '3º · Colmeia Rubi' : '3rd · Ruby Reactor Hive';
    return lang === 'pt-BR' ? `${rank}º · Colmeia` : `#${rank} · Hive`;
  }
  const pt: Record<PortTier, string> = {
    hive: 'Colmeia Imperial',
    emerald: 'Esmeralda',
    platinum: 'Platina',
    gold: 'Ouro',
    silver: 'Prata',
    bronze: 'Bronze',
    unranked: `${rank}º Lugar`,
    quarantined: 'Quarentena',
  };
  const en: Record<PortTier, string> = {
    hive: 'Imperial Hive',
    emerald: 'Emerald',
    platinum: 'Platinum',
    gold: 'Gold',
    silver: 'Silver',
    bronze: 'Bronze',
    unranked: `#${rank}`,
    quarantined: 'Quarantined',
  };
  return lang === 'pt-BR' ? pt[tier] : en[tier];
}

/** Ambient luminous particles inside high-tier E-Sports rank plates (disabled on Unranked 6º+) */
export function RankParticles({ tier, rank = 1 }: { tier: PortTier; rank?: number }) {
  if (tier === 'unranked') return null;

  const color =
    tier === 'hive'
      ? rank === 2
        ? '#C084FC'
        : rank === 3
          ? '#FB7185'
          : '#FDE047'
      : tier === 'emerald'
        ? '#34D399'
        : tier === 'platinum'
          ? '#67E8F9'
          : tier === 'gold'
            ? '#FACC15'
            : tier === 'silver'
              ? '#E2E8F0'
              : tier === 'bronze'
                ? '#FB923C'
                : '#EF4444';

  const dots =
    tier === 'hive' || tier === 'emerald'
      ? [
          { left: '14%', bottom: '8%', size: 3.5, dur: '2.7s', delay: '0s' },
          { left: '36%', bottom: '10%', size: 3, dur: '3.2s', delay: '0.6s' },
          { left: '62%', bottom: '6%', size: 4, dur: '2.5s', delay: '1.1s' },
          { left: '85%', bottom: '10%', size: 3, dur: '3.0s', delay: '0.4s' },
        ]
      : [
          { left: '22%', bottom: '8%', size: 3, dur: '3.3s', delay: '0.2s' },
          { left: '72%', bottom: '10%', size: 3, dur: '3.6s', delay: '0.9s' },
        ];

  return (
    <div className="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
      {dots.map((d, i) => (
        <span
          key={i}
          className="spark-dot"
          style={
            {
              left: d.left,
              bottom: d.bottom,
              width: `${d.size}px`,
              height: `${d.size}px`,
              backgroundColor: color,
              boxShadow: `0 0 ${d.size * 3}px ${color}`,
              '--dur': d.dur,
              '--delay': d.delay,
            } as CSSProperties
          }
        />
      ))}
    </div>
  );
}

const RANK_ART: Partial<Record<PortTier, string>> = {
  hive: '/assets/ranks/hive.png',
  emerald: '/assets/ranks/emerald.png',
  platinum: '/assets/ranks/platinum.png',
  gold: '/assets/ranks/gold.png',
  silver: '/assets/ranks/silver.png',
  bronze: '/assets/ranks/bronze.png',
};

/**
 * High-detail 3D Metallic E-Sports Rank Crest for Top-3 HiVE EDITION & Top 5 PortWatch Elos
 * (Emerald #1, Platinum #2, Gold #3, Silver #4, Bronze #5).
 * Ranks 6+ (`unranked`) render a clean numbered placement badge with no Elo emblem.
 */
export function EloCrest({
  tier,
  rank,
  lang = 'pt-BR',
  size = 'sm',
  showLabel = true,
}: {
  tier: PortTier;
  rank: number;
  lang?: Lang;
  size?: 'xs' | 'sm' | 'lg';
  showLabel?: boolean;
}) {
  const label = eloName(tier, rank, lang);
  const art = RANK_ART[tier];

  const hivePillClass =
    rank === 2
      ? 'border-fuchsia-300/75 bg-gradient-to-r from-fuchsia-500/30 via-violet-500/25 to-cyan-400/30 text-fuchsia-100'
      : rank === 3
        ? 'border-rose-300/75 bg-gradient-to-r from-rose-500/30 via-orange-500/25 to-amber-400/30 text-rose-100'
        : 'border-amber-300/75 bg-gradient-to-r from-amber-500/35 via-yellow-400/25 to-sky-400/25 text-amber-100';

  const pillClass: Record<PortTier, string> = {
    hive: hivePillClass,
    emerald: 'border-emerald-300/70 bg-emerald-500/25 text-emerald-100',
    platinum: 'border-cyan-300/65 bg-cyan-500/20 text-cyan-100',
    gold: 'border-yellow-300/65 bg-yellow-500/20 text-yellow-100',
    silver: 'border-slate-200/50 bg-slate-300/15 text-slate-100',
    bronze: 'border-orange-400/60 bg-orange-500/20 text-orange-100',
    unranked: 'border-slate-600/50 bg-slate-800/70 text-slate-300',
    quarantined: 'border-red-400/75 bg-red-500/25 text-red-100',
  };

  const hiveArtFilter =
    rank === 2
      ? 'hue-rotate(190deg) saturate(1.35) drop-shadow(0 0 10px rgba(192, 132, 252, 0.92))'
      : rank === 3
        ? 'hue-rotate(-34deg) saturate(1.38) drop-shadow(0 0 10px rgba(244, 63, 94, 0.9))'
        : 'drop-shadow(0 0 10px rgba(251, 191, 36, 0.88))';

  const glowFilter: Record<PortTier, string> = {
    hive: hiveArtFilter,
    emerald: 'drop-shadow(0 0 9px rgba(16, 185, 129, 0.82))',
    platinum: 'drop-shadow(0 0 8px rgba(34, 211, 238, 0.78))',
    gold: 'drop-shadow(0 0 8px rgba(250, 204, 21, 0.72))',
    silver: 'drop-shadow(0 0 6px rgba(226, 232, 240, 0.55))',
    bronze: 'drop-shadow(0 0 6px rgba(249, 115, 22, 0.55))',
    unranked: 'none',
    quarantined: 'drop-shadow(0 0 9px rgba(239, 68, 68, 0.85))',
  };

  const dim = size === 'lg' ? 'h-15 w-15' : size === 'xs' ? 'h-7 w-7' : 'h-9 w-9';

  const hiveRankBadgeClass =
    rank === 2
      ? 'border-fuchsia-300/80 bg-violet-950/95 text-fuchsia-100'
      : rank === 3
        ? 'border-rose-300/80 bg-rose-950/95 text-rose-100'
        : 'border-amber-300/85 bg-amber-950/95 text-amber-100';

  return (
    <div className="inline-flex shrink-0 items-center gap-1.5">
      {art ? (
        <div
          className={`relative flex ${dim} shrink-0 items-center justify-center`}
          style={{ filter: glowFilter[tier] }}
          title={tier === 'hive' ? label : `${rank}º · ${label}`}
        >
          <img
            src={art}
            alt={label}
            draggable={false}
            className="h-full w-full select-none object-contain"
          />
          <span
            className={`absolute -bottom-0.5 -right-0.5 rounded-full border px-1 text-[7.5px] leading-tight font-black ${
              tier === 'hive'
                ? hiveRankBadgeClass
                : 'border-white/25 bg-slate-950/95 text-white'
            }`}
          >
            {rank}º
          </span>
        </div>
      ) : tier === 'quarantined' ? (
        <div
          className={`flex ${dim} shrink-0 items-center justify-center rounded-lg border border-red-500/60 bg-red-950/80 text-red-400`}
        >
          <ShieldAlert className={size === 'lg' ? 'h-7 w-7' : 'h-3.5 w-3.5'} />
        </div>
      ) : (
        <div
          className={`flex ${dim} shrink-0 items-center justify-center rounded-lg border border-white/12 bg-slate-900/80 font-mono text-[10px] font-bold text-slate-300`}
        >
          {rank}º
        </div>
      )}

      {showLabel && (
        <span
          className={`inline-flex items-center rounded-full border px-2.5 py-0.5 text-[10px] font-extrabold tracking-wider uppercase ${pillClass[tier]}`}
        >
          {label}
        </span>
      )}
    </div>
  );
}

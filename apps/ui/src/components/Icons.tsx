import { ShieldAlert } from 'lucide-react';
import type { CSSProperties } from 'react';
import type { Lang } from '../i18n/strings';
import type { PortTier } from '../types/station';

/** Official-style NVIDIA emblem badge */
export function NvidiaBadge() {
  return (
    <span
      title="NVIDIA"
      className="inline-flex items-center gap-1 rounded-full border border-[#76B900]/50 bg-[#76B900]/15 px-1.5 py-0.5 text-[9px] font-bold tracking-wide text-[#B4F43A]"
    >
      <svg viewBox="0 0 24 24" className="h-2.5 w-2.5 fill-current" aria-hidden="true">
        <path d="M9.7 8.4c2.8-.2 5.4 1.3 6.9 3.6-1.3 1.7-3.4 2.8-5.7 2.8-2.3 0-4.3-1.2-5.4-3 .9-1.8 2.4-3.2 4.2-3.4zm0-2.6C6.4 6 3.7 8.3 2.5 11.7c1.6 3.5 5 5.9 9 5.9 3.6 0 6.8-1.9 8.6-4.9-2.1-4.1-6-6.9-10.4-6.9z" />
      </svg>
      NV
    </span>
  );
}

/** Official-style AMD emblem badge */
export function AmdBadge() {
  return (
    <span
      title="AMD"
      className="inline-flex items-center gap-1 rounded-full border border-rose-500/50 bg-rose-500/15 px-1.5 py-0.5 text-[9px] font-bold tracking-wide text-rose-200"
    >
      <svg viewBox="0 0 24 24" className="h-2.5 w-2.5 fill-current" aria-hidden="true">
        <path d="M4 4h16v16l-4.6-4.6V8.6H8.6L4 4zm0 16v-7.2l4.8-4.8v7.2h7.2L11.2 20H4z" />
      </svg>
      AMD
    </span>
  );
}

export function eloName(tier: PortTier, rank: number, lang: Lang): string {
  const pt: Record<PortTier, string> = {
    hive: 'Colmeia Dourada',
    emerald: 'Esmeralda',
    platinum: 'Platina',
    gold: 'Ouro',
    silver: 'Prata',
    bronze: 'Bronze',
    unranked: `${rank}º Lugar`,
    quarantined: 'Quarentena',
  };
  const en: Record<PortTier, string> = {
    hive: 'Golden Hive',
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
export function RankParticles({ tier }: { tier: PortTier }) {
  if (tier === 'unranked') return null;

  const color =
    tier === 'hive'
      ? '#FDE047'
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
 * High-detail 3D Metallic E-Sports Rank Crest for HiVE EDITION & Top 5 PortWatch Elos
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
  size?: 'sm' | 'lg';
  showLabel?: boolean;
}) {
  const label = eloName(tier, rank, lang);
  const art = RANK_ART[tier];

  const pillClass: Record<PortTier, string> = {
    hive: 'border-amber-300/70 bg-gradient-to-r from-amber-500/30 via-yellow-400/20 to-sky-400/25 text-amber-100',
    emerald: 'border-emerald-300/70 bg-emerald-500/25 text-emerald-100',
    platinum: 'border-cyan-300/65 bg-cyan-500/20 text-cyan-100',
    gold: 'border-yellow-300/65 bg-yellow-500/20 text-yellow-100',
    silver: 'border-slate-200/50 bg-slate-300/15 text-slate-100',
    bronze: 'border-orange-400/60 bg-orange-500/20 text-orange-100',
    unranked: 'border-slate-600/50 bg-slate-800/70 text-slate-300',
    quarantined: 'border-red-400/75 bg-red-500/25 text-red-100',
  };

  const glowFilter: Record<PortTier, string> = {
    hive: 'drop-shadow(0 0 10px rgba(251, 191, 36, 0.85))',
    emerald: 'drop-shadow(0 0 10px rgba(16, 185, 129, 0.85))',
    platinum: 'drop-shadow(0 0 9px rgba(34, 211, 238, 0.78))',
    gold: 'drop-shadow(0 0 9px rgba(250, 204, 21, 0.72))',
    silver: 'drop-shadow(0 0 7px rgba(226, 232, 240, 0.55))',
    bronze: 'drop-shadow(0 0 7px rgba(249, 115, 22, 0.55))',
    unranked: 'none',
    quarantined: 'drop-shadow(0 0 10px rgba(239, 68, 68, 0.85))',
  };

  const dim = size === 'lg' ? 'h-16 w-16' : 'h-9 w-9';

  return (
    <div className="inline-flex shrink-0 items-center gap-2">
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
          {tier !== 'hive' && (
            <span className="absolute -bottom-1 -right-1 rounded-full border border-white/25 bg-slate-950/95 px-1 text-[8px] font-black text-white">
              {rank}º
            </span>
          )}
        </div>
      ) : tier === 'quarantined' ? (
        <div
          className={`flex ${dim} shrink-0 items-center justify-center rounded-xl border border-red-500/60 bg-red-950/80 text-red-400`}
        >
          <ShieldAlert className={size === 'lg' ? 'h-8 w-8' : 'h-4 w-4'} />
        </div>
      ) : (
        <div
          className={`flex ${dim} shrink-0 items-center justify-center rounded-xl border border-white/12 bg-slate-900/80 font-mono text-xs font-bold text-slate-300`}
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

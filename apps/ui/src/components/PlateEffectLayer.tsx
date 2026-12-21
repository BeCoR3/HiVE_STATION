import type { PortTier } from '../types/station';

export type EffectVariant =
  | PortTier
  | 'hive-cryo'
  | 'hive-ruby'
  | 'cosmetic-hive-gold'
  | 'cosmetic-liquid-aurora'
  | 'cosmetic-cyber-storm'
  | 'cosmetic-amethyst'
  | 'cosmetic-crimson';

export function resolvePortEffectVariant(tier: PortTier, rank: number): EffectVariant {
  if (tier === 'hive') {
    if (rank === 2) return 'hive-cryo';
    if (rank === 3) return 'hive-ruby';
    return 'hive';
  }
  return tier;
}

/**
 * Unique GPU-accelerated visual effect layer per competitive Elo, official Top-3 HiVE EDITION,
 * and cosmetic nameplate.
 * - Hive #1 (Imperial Bogdy): Golden solar honeycomb circuit traces + floating gold hexagons
 * - Hive #2 (Cryo Prism Vodka): Cryo-violet & electric-cyan prism laser matrix + frost diamond crystals
 * - Hive #3 (Ruby Reactor CNF): Crimson-amber hex reactor pulse + angular plasma shockwave + sparks
 * - Emerald..Bronze: 5 distinct PortWatch competitive Elo physics
 */
export function PlateEffectLayer({
  variant,
  hero = false,
}: {
  variant: EffectVariant;
  hero?: boolean;
}) {
  if (variant === 'unranked') return null;

  // 1A) HiVE #1 — COLMEIA IMPERIAL (Bogdy: Solar Gold Honeycomb Circuits + Floating Hexes)
  if (variant === 'hive' || variant === 'cosmetic-hive-gold') {
    return (
      <div className="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
        <svg
          viewBox="0 0 400 120"
          preserveAspectRatio="none"
          className="absolute inset-0 h-full w-full opacity-75"
        >
          <defs>
            <linearGradient id="hive-circuit-g" x1="0" y1="0" x2="1" y2="0">
              <stop offset="0%" stopColor="#F59E0B" stopOpacity="0" />
              <stop offset="50%" stopColor="#FEF08A" stopOpacity="0.95" />
              <stop offset="100%" stopColor="#38BDF8" stopOpacity="0.9" />
            </linearGradient>
          </defs>
          <path
            d="M-20 26 H85 L105 46 H220 L242 24 H340 L362 46 H430"
            fill="none"
            stroke="url(#hive-circuit-g)"
            strokeWidth={hero ? '2.2' : '1.5'}
            className="effect-circuit-line"
          />
          <path
            d="M-20 92 H130 L152 70 H275 L298 92 H420"
            fill="none"
            stroke="#FDE047"
            strokeOpacity="0.6"
            strokeWidth={hero ? '1.7' : '1.2'}
            className="effect-circuit-line-slow"
          />
          <circle cx="105" cy="46" r="2.5" fill="#FEF08A" className="effect-node-pulse" />
          <circle cx="242" cy="24" r="2.5" fill="#38BDF8" className="effect-node-pulse-delay" />
          <circle cx="275" cy="70" r="2.3" fill="#FDE047" className="effect-node-pulse" />
        </svg>

        <svg
          viewBox="0 0 24 24"
          className="effect-hex-float absolute left-[18%] bottom-1 h-3.5 w-3.5 text-amber-300/75"
        >
          <polygon
            points="12,2 21,7 21,17 12,22 3,17 3,7"
            fill="currentColor"
            fillOpacity="0.22"
            stroke="currentColor"
            strokeWidth="1.5"
          />
        </svg>
        <svg
          viewBox="0 0 24 24"
          className="effect-hex-float-2 absolute right-[22%] bottom-0 h-4 w-4 text-yellow-200/65"
        >
          <polygon
            points="12,2 21,7 21,17 12,22 3,17 3,7"
            fill="currentColor"
            fillOpacity="0.18"
            stroke="currentColor"
            strokeWidth="1.4"
          />
        </svg>
        {hero && (
          <svg
            viewBox="0 0 24 24"
            className="effect-hex-float absolute left-[62%] bottom-2 h-5 w-5 text-amber-200/60"
          >
            <polygon
              points="12,2 21,7 21,17 12,22 3,17 3,7"
              fill="currentColor"
              fillOpacity="0.15"
              stroke="currentColor"
              strokeWidth="1.4"
            />
          </svg>
        )}
      </div>
    );
  }

  // 1B) HiVE #2 — COLMEIA CRIOGÊNICA (Vodka: Arctic Neon Violet & Cryo-Cyan Prism Laser Matrix)
  if (variant === 'hive-cryo') {
    return (
      <div className="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
        <div className="effect-cryo-aurora absolute -inset-x-8 -top-6 h-20 rounded-full opacity-55 blur-xl" />
        <svg
          viewBox="0 0 400 120"
          preserveAspectRatio="none"
          className="absolute inset-0 h-full w-full opacity-85"
        >
          <defs>
            <linearGradient id="hive-cryo-laser" x1="0" y1="0" x2="1" y2="0">
              <stop offset="0%" stopColor="#A855F7" stopOpacity="0" />
              <stop offset="45%" stopColor="#E879F9" stopOpacity="0.95" />
              <stop offset="100%" stopColor="#22D3EE" stopOpacity="0.95" />
            </linearGradient>
          </defs>
          {/* Prism refraction laser paths */}
          <polyline
            points="-10,32 70,18 118,52 195,22 260,54 335,20 410,38"
            fill="none"
            stroke="url(#hive-cryo-laser)"
            strokeWidth={hero ? '2.2' : '1.5'}
            strokeLinejoin="round"
            className="effect-circuit-line"
          />
          <polyline
            points="-10,94 92,76 154,96 232,68 310,92 410,72"
            fill="none"
            stroke="#67E8F9"
            strokeOpacity="0.65"
            strokeWidth={hero ? '1.6' : '1.2'}
            strokeLinejoin="round"
            className="effect-circuit-line-slow"
          />
          {/* Floating Cryo Prism Diamonds */}
          <polygon
            points="156,16 166,28 156,40 146,28"
            fill="#E879F9"
            fillOpacity="0.24"
            stroke="#F5D0FE"
            strokeOpacity="0.75"
            strokeWidth="1.1"
            className="effect-shard-drift"
          />
          <polygon
            points="324,56 334,70 324,84 314,70"
            fill="#22D3EE"
            fillOpacity="0.26"
            stroke="#CFFAFE"
            strokeOpacity="0.8"
            strokeWidth="1.1"
            className="effect-shard-drift-2"
          />
          {/* Cryo 6-point frost glints */}
          <circle cx="118" cy="52" r="2.6" fill="#F0ABFC" className="effect-star-twinkle" />
          <circle cx="260" cy="54" r="2.6" fill="#67E8F9" className="effect-star-twinkle-2" />
          {hero && <circle cx="335" cy="20" r="3" fill="#FFFFFF" className="effect-star-twinkle" />}
        </svg>
      </div>
    );
  }

  // 1C) HiVE #3 — COLMEIA RUBI (CNF: Molten Crimson-Ruby & Amber Tactical Reactor Core)
  if (variant === 'hive-ruby') {
    return (
      <div className="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
        <div
          className="effect-forge-heat absolute inset-x-0 bottom-0 h-14 opacity-60"
          style={{
            background:
              'radial-gradient(ellipse at 50% 100%, rgba(244,63,94,0.62), rgba(245,158,11,0.24) 55%, transparent 82%)',
          }}
        />
        <svg
          viewBox="0 0 400 120"
          preserveAspectRatio="none"
          className="absolute inset-0 h-full w-full opacity-80"
        >
          <defs>
            <linearGradient id="hive-ruby-wave" x1="0" y1="0" x2="1" y2="0">
              <stop offset="0%" stopColor="#F43F5E" stopOpacity="0" />
              <stop offset="50%" stopColor="#FDA4AF" stopOpacity="0.95" />
              <stop offset="100%" stopColor="#FBBF24" stopOpacity="0.9" />
            </linearGradient>
          </defs>
          <path
            d="M-20 84 L55 84 L74 52 L146 52 L166 26 L252 26 L274 62 L352 62 L370 36 L420 36"
            fill="none"
            stroke="url(#hive-ruby-wave)"
            strokeWidth={hero ? '2.1' : '1.5'}
            className="effect-circuit-line"
          />
          <circle cx="166" cy="26" r="2.6" fill="#FDA4AF" className="effect-node-pulse" />
          <circle cx="274" cy="62" r="2.5" fill="#FDE047" className="effect-node-pulse-delay" />
        </svg>
        <span
          className="effect-ember-curve left-[20%] bottom-0"
          style={{ backgroundColor: '#FB7185', boxShadow: '0 0 10px #FB7185' }}
        />
        <span
          className="effect-ember-curve effect-ember-curve-2 left-[54%] bottom-0"
          style={{ backgroundColor: '#FBBF24', boxShadow: '0 0 10px #FBBF24' }}
        />
        <span
          className="effect-ember-curve effect-ember-curve-3 left-[82%] bottom-0"
          style={{ backgroundColor: '#FDA4AF', boxShadow: '0 0 10px #FDA4AF' }}
        />
      </div>
    );
  }

  // 2) ESMERALDA (#1 PortWatch — Aurora Waves + Faceted Shards + 4-Point Gem Sparkles)
  if (variant === 'emerald') {
    return (
      <div className="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
        <div className="effect-aurora-emerald absolute -inset-x-10 -top-6 h-24 rounded-full opacity-55 blur-xl" />
        <svg
          viewBox="0 0 400 120"
          preserveAspectRatio="none"
          className="absolute inset-0 h-full w-full"
        >
          <polygon
            points="310,16 322,30 310,44 298,30"
            fill="#6EE7B7"
            fillOpacity="0.22"
            stroke="#A7F3D0"
            strokeOpacity="0.6"
            strokeWidth="1"
            className="effect-shard-drift"
          />
          <polygon
            points="356,58 366,70 356,82 346,70"
            fill="#10B981"
            fillOpacity="0.28"
            stroke="#6EE7B7"
            strokeOpacity="0.55"
            strokeWidth="1"
            className="effect-shard-drift-2"
          />
          <path
            d="M84 18 L86 24 L92 26 L86 28 L84 34 L82 28 L76 26 L82 24 Z"
            fill="#ECFDF5"
            className="effect-star-twinkle"
          />
          <path
            d="M250 74 L252 80 L258 82 L252 84 L250 90 L248 84 L242 82 L248 80 Z"
            fill="#A7F3D0"
            className="effect-star-twinkle-2"
          />
          <path
            d="M342 22 L343.5 26 L348 27.5 L343.5 29 L342 33 L340.5 29 L336 27.5 L340.5 26 Z"
            fill="#FFFFFF"
            className="effect-star-twinkle"
          />
        </svg>
      </div>
    );
  }

  // 3) PLATINA (#2 PortWatch & Cyber Storm — High-Voltage Lightning Arcs + Speed Grid)
  if (variant === 'platinum' || variant === 'cosmetic-cyber-storm') {
    return (
      <div className="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
        <div className="effect-speed-grid absolute inset-0 opacity-28" />
        <svg
          viewBox="0 0 400 120"
          preserveAspectRatio="none"
          className="absolute inset-0 h-full w-full"
        >
          <polyline
            points="0,34 48,26 64,42 115,22 134,38 190,18 214,34 270,20 315,36 365,16 400,28"
            fill="none"
            stroke="#A5F3FC"
            strokeWidth={hero ? '2.2' : '1.6'}
            strokeLinejoin="round"
            className="effect-lightning-bolt"
          />
          <polyline
            points="30,92 88,78 106,96 168,74 198,90 258,72 292,88 355,70 400,82"
            fill="none"
            stroke="#38BDF8"
            strokeWidth={hero ? '1.6' : '1.2'}
            strokeLinejoin="round"
            className="effect-lightning-bolt-2"
          />
        </svg>
      </div>
    );
  }

  // 4) OURO (#3 PortWatch — Champion Rotating Sunburst Rays + Diagonal Gold Sparks)
  if (variant === 'gold') {
    return (
      <div className="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
        <div className="effect-sunburst absolute -left-16 -top-24 h-64 w-64 opacity-38" />
        <span className="effect-gold-streak left-[22%] top-[72%]" />
        <span className="effect-gold-streak effect-gold-streak-2 left-[58%] top-[80%]" />
        <span className="effect-gold-streak effect-gold-streak-3 left-[80%] top-[68%]" />
      </div>
    );
  }

  // 5) PRATA (#4 PortWatch — Sweeping Titanium Chrome Blades + Cold Glints)
  if (variant === 'silver') {
    return (
      <div className="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
        <div className="effect-chrome-blade-1" />
        <div className="effect-chrome-blade-2" />
      </div>
    );
  }

  // 6) BRONZE (#5 PortWatch & Crimson Forge — Rising Forge Heat Glow + Curved Embers)
  if (variant === 'bronze' || variant === 'cosmetic-crimson') {
    const emberColor = variant === 'cosmetic-crimson' ? '#F87171' : '#FB923C';
    return (
      <div className="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
        <div
          className={`effect-forge-heat absolute inset-x-0 bottom-0 h-14 ${
            variant === 'cosmetic-crimson' ? 'opacity-65' : 'opacity-50'
          }`}
          style={{
            background:
              variant === 'cosmetic-crimson'
                ? 'radial-gradient(ellipse at 50% 100%, rgba(239,68,68,0.65), rgba(249,115,22,0.22) 55%, transparent 80%)'
                : 'radial-gradient(ellipse at 50% 100%, rgba(234,88,12,0.58), rgba(180,83,9,0.2) 55%, transparent 80%)',
          }}
        />
        <span
          className="effect-ember-curve left-[16%] bottom-0"
          style={{ backgroundColor: emberColor, boxShadow: `0 0 10px ${emberColor}` }}
        />
        <span
          className="effect-ember-curve effect-ember-curve-2 left-[48%] bottom-0"
          style={{ backgroundColor: '#FDE047', boxShadow: '0 0 10px #FDE047' }}
        />
        <span
          className="effect-ember-curve effect-ember-curve-3 left-[78%] bottom-0"
          style={{ backgroundColor: emberColor, boxShadow: `0 0 10px ${emberColor}` }}
        />
      </div>
    );
  }

  // 7) LIQUID AURORA
  if (variant === 'cosmetic-liquid-aurora') {
    return (
      <div className="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
        <div className="effect-liquid-ribbon-1" />
        <div className="effect-liquid-ribbon-2" />
      </div>
    );
  }

  // 8) NEBULOSA AMETISTA
  if (variant === 'cosmetic-amethyst') {
    return (
      <div className="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
        <div className="effect-nebula-cloud" />
        <svg viewBox="0 0 300 90" className="absolute inset-0 h-full w-full">
          <circle cx="48" cy="24" r="1.6" fill="#F5D0FE" className="effect-star-twinkle" />
          <circle cx="132" cy="64" r="1.4" fill="#E9D5FF" className="effect-star-twinkle-2" />
          <circle cx="212" cy="22" r="2" fill="#FFFFFF" className="effect-star-twinkle" />
          <circle cx="258" cy="58" r="1.5" fill="#F0ABFC" className="effect-star-twinkle-2" />
        </svg>
      </div>
    );
  }

  // 9) QUARENTENA
  return (
    <div className="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
      <div className="effect-hazard-scanline" />
    </div>
  );
}

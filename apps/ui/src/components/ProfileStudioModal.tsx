import { Crown, Sparkles, X } from 'lucide-react';
import { PlateEffectLayer, type EffectVariant } from './PlateEffectLayer';

export interface ProfileCosmetics {
  handle: string;
  title: string;
  plateId: 'hive-gold' | 'liquid-aurora' | 'cyber-storm' | 'amethyst' | 'crimson';
  frameId: 'ring' | 'cyan' | 'flame' | 'prism';
}

export const DEFAULT_PROFILE_COSMETICS: ProfileCosmetics = {
  handle: 'Player',
  title: 'Fundador da Colmeia',
  plateId: 'hive-gold',
  frameId: 'ring',
};

export function loadProfileCosmetics(): ProfileCosmetics {
  try {
    const raw = localStorage.getItem('hive-profile-cosmetics');
    if (raw) {
      return { ...DEFAULT_PROFILE_COSMETICS, ...(JSON.parse(raw) as Partial<ProfileCosmetics>) };
    }
    const legacyHandle = localStorage.getItem('hive-profile-handle');
    if (legacyHandle) {
      return { ...DEFAULT_PROFILE_COSMETICS, handle: legacyHandle };
    }
  } catch {
    /* ignore */
  }
  return DEFAULT_PROFILE_COSMETICS;
}

export function saveProfileCosmetics(profile: ProfileCosmetics): void {
  try {
    localStorage.setItem('hive-profile-cosmetics', JSON.stringify(profile));
  } catch {
    /* ignore */
  }
}

export function cosmeticEffectFor(id: ProfileCosmetics['plateId']): EffectVariant {
  switch (id) {
    case 'hive-gold':
      return 'cosmetic-hive-gold';
    case 'liquid-aurora':
      return 'cosmetic-liquid-aurora';
    case 'cyber-storm':
      return 'cosmetic-cyber-storm';
    case 'amethyst':
      return 'cosmetic-amethyst';
    case 'crimson':
      return 'cosmetic-crimson';
  }
}

export function plateClassFor(id: ProfileCosmetics['plateId']): string {
  switch (id) {
    case 'hive-gold':
      return 'cosmetic-plate-hive-gold';
    case 'liquid-aurora':
      return 'cosmetic-plate-liquid-aurora';
    case 'cyber-storm':
      return 'cosmetic-plate-cyber-storm';
    case 'amethyst':
      return 'cosmetic-plate-amethyst';
    case 'crimson':
      return 'cosmetic-plate-crimson';
  }
}

export function frameClassFor(id: ProfileCosmetics['frameId']): string {
  switch (id) {
    case 'ring':
      return 'avatar-frame-ring';
    case 'cyan':
      return 'avatar-frame-cyan';
    case 'flame':
      return 'avatar-frame-flame';
    case 'prism':
      return 'avatar-frame-prism';
  }
}

const TITLES = [
  'Fundador da Colmeia',
  'Caçador de FPS',
  'Engenheiro Cyber',
  'Piloto de Vice',
  'Guardião Blindado',
];

const PLATES: Array<{ id: ProfileCosmetics['plateId']; name: string }> = [
  { id: 'hive-gold', name: 'Colmeia Dourada' },
  { id: 'liquid-aurora', name: 'Aurora Liquid' },
  { id: 'cyber-storm', name: 'Tempestade Ciano' },
  { id: 'amethyst', name: 'Nebulosa Ametista' },
  { id: 'crimson', name: 'Fogo Carmesim' },
];

const FRAMES: Array<{ id: ProfileCosmetics['frameId']; name: string }> = [
  { id: 'ring', name: 'Ouro Giratório' },
  { id: 'cyan', name: 'Neon Ciano' },
  { id: 'flame', name: 'Chama Solar' },
  { id: 'prism', name: 'Prisma Vidro' },
];

interface ProfileStudioModalProps {
  profile: ProfileCosmetics;
  onChange: (next: ProfileCosmetics) => void;
  onClose: () => void;
}

export function ProfileStudioModal({
  profile,
  onChange,
  onClose,
}: ProfileStudioModalProps) {
  const initials = (profile.handle.trim().slice(0, 2) || 'HS').toUpperCase();

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/72 p-4 backdrop-blur-md">
      <div className="hive-panel w-full max-w-md rounded-3xl p-6 space-y-5 shadow-2xl">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Sparkles className="h-4 w-4 text-amber-300" />
            <h2 className="text-sm font-black text-white">
              Estúdio de Perfil · Cosméticos (Beta)
            </h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1 text-slate-400 hover:bg-white/10 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Live Animated Nameplate Preview */}
        <div
          className={`rank-plate rounded-2xl p-4 flex items-center gap-3.5 ${plateClassFor(profile.plateId)}`}
        >
          <PlateEffectLayer variant={cosmeticEffectFor(profile.plateId)} hero />
          <div className={`relative z-10 ${frameClassFor(profile.frameId)}`}>
            <div className="flex h-12 w-12 items-center justify-center rounded-full bg-slate-950 text-sm font-black text-white">
              {initials}
            </div>
          </div>
          <div className="relative z-10 min-w-0 flex-1">
            <div className="flex items-center gap-1.5">
              <span className="truncate text-sm font-black text-white">
                {profile.handle || 'Player'}
              </span>
              <span className="rounded-full bg-amber-400/25 px-2 py-0.5 text-[9px] font-extrabold uppercase text-amber-200">
                HiVE
              </span>
            </div>
            <div className="mt-0.5 inline-flex items-center gap-1 text-[11px] font-semibold text-amber-200/90">
              <Crown className="h-3 w-3 text-amber-300" />
              {profile.title}
            </div>
          </div>
        </div>

        {/* Handle */}
        <div className="space-y-1.5">
          <label className="text-[11px] font-bold uppercase tracking-wider text-slate-400">
            Nick / Arroba
          </label>
          <input
            type="text"
            value={profile.handle}
            onChange={(e) => onChange({ ...profile, handle: e.target.value.slice(0, 26) })}
            placeholder="@handle"
            className="w-full rounded-full border border-white/15 bg-black/40 px-4 py-2 text-sm text-white focus:border-amber-400/60 focus:outline-none"
          />
        </div>

        {/* Title selector */}
        <div className="space-y-1.5">
          <label className="text-[11px] font-bold uppercase tracking-wider text-slate-400">
            Título Exclusivo
          </label>
          <div className="flex flex-wrap gap-1.5">
            {TITLES.map((title) => (
              <button
                key={title}
                type="button"
                onClick={() => onChange({ ...profile, title })}
                className={`rounded-full border px-3 py-1 text-[11px] font-semibold transition-all ${
                  profile.title === title
                    ? 'accent-ring-active text-white'
                    : 'border-white/12 bg-black/30 text-slate-300 hover:border-white/25'
                }`}
              >
                {title}
              </button>
            ))}
          </div>
        </div>

        {/* Nameplate effect */}
        <div className="space-y-1.5">
          <label className="text-[11px] font-bold uppercase tracking-wider text-slate-400">
            Efeito da Placa (Nameplate)
          </label>
          <div className="grid grid-cols-2 gap-2">
            {PLATES.map((p) => (
              <button
                key={p.id}
                type="button"
                onClick={() => onChange({ ...profile, plateId: p.id })}
                className={`rounded-xl border px-3 py-2 text-left text-xs font-bold transition-all ${plateClassFor(p.id)} ${
                  profile.plateId === p.id ? 'ring-2 ring-amber-300' : 'opacity-80 hover:opacity-100'
                }`}
              >
                {p.name}
              </button>
            ))}
          </div>
        </div>

        {/* Avatar Frame */}
        <div className="space-y-1.5">
          <label className="text-[11px] font-bold uppercase tracking-wider text-slate-400">
            Moldura Animada do Avatar
          </label>
          <div className="flex flex-wrap gap-1.5">
            {FRAMES.map((f) => (
              <button
                key={f.id}
                type="button"
                onClick={() => onChange({ ...profile, frameId: f.id })}
                className={`rounded-full border px-3 py-1 text-[11px] font-semibold transition-all ${
                  profile.frameId === f.id
                    ? 'accent-ring-active text-white'
                    : 'border-white/12 bg-black/30 text-slate-300 hover:border-white/25'
                }`}
              >
                {f.name}
              </button>
            ))}
          </div>
        </div>

        <div className="flex items-center justify-between border-t border-white/10 pt-3">
          <span className="text-[10px] text-slate-400">
            Base pronta para cosméticos e títulos HiVE Station.
          </span>
          <button
            type="button"
            onClick={onClose}
            className="accent-btn rounded-full px-5 py-2 text-xs font-extrabold"
          >
            Salvar
          </button>
        </div>
      </div>
    </div>
  );
}

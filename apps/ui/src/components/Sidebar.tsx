import { Crown, Globe, Layers, Puzzle, Settings, Users } from 'lucide-react';
import type { Lang } from '../i18n/strings';
import { t } from '../i18n/strings';
import type { NavSection } from '../types/station';
import { PlateEffectLayer } from './PlateEffectLayer';
import {
  cosmeticEffectFor,
  frameClassFor,
  plateClassFor,
  type ProfileCosmetics,
} from './ProfileStudioModal';

interface SidebarProps {
  active: NavSection;
  onSelect: (section: NavSection) => void;
  lang: Lang;
  profile: ProfileCosmetics;
  onOpenProfile: () => void;
}

export function Sidebar({
  active,
  onSelect,
  lang,
  profile,
  onOpenProfile,
}: SidebarProps) {
  const copy = t(lang);

  const items: Array<{
    id: NavSection;
    label: string;
    icon: typeof Layers;
    badge?: string;
    shortcut: string;
  }> = [
    { id: 'library', label: copy.navLibrary, icon: Layers, shortcut: 'Ctrl+1' },
    {
      id: 'multiplayer',
      label: copy.navMultiplayer,
      icon: Globe,
      badge: 'AmericasM',
      shortcut: 'Ctrl+2',
    },
    { id: 'community', label: copy.navCommunity, icon: Users, shortcut: 'Ctrl+3' },
    {
      id: 'mods',
      label: copy.navMods,
      icon: Puzzle,
      badge: copy.testingBadge,
      shortcut: 'Ctrl+4',
    },
    { id: 'settings', label: copy.navSettings, icon: Settings, shortcut: 'Ctrl+5' },
  ];

  const initials = (profile.handle.trim().slice(0, 2) || 'HS').toUpperCase();

  return (
    <aside className="hive-sidebar relative z-10 flex h-full w-56 shrink-0 flex-col">
      <nav className="flex-1 space-y-1.5 px-3 py-4">
        {items.map((item) => {
          const Icon = item.icon;
          const isActive = active === item.id;
          return (
            <button
              key={item.id}
              type="button"
              title={`${item.label} (${item.shortcut})`}
              onClick={() => onSelect(item.id)}
              className={`group flex w-full items-center justify-between rounded-2xl border px-3.5 py-2.5 text-left text-sm font-semibold transition-all ${
                isActive
                  ? 'accent-ring-active text-white'
                  : 'border-transparent text-slate-300 hover:border-white/10 hover:bg-white/6 hover:text-white'
              }`}
            >
              <span className="flex items-center gap-2.5">
                <Icon
                  className="h-4 w-4 transition-transform group-hover:scale-110"
                  style={isActive ? { color: 'var(--accent-soft)' } : undefined}
                />
                {item.label}
              </span>
              {item.badge && (
                <span className="rounded-full border border-sky-400/35 bg-sky-500/15 px-2 py-0.5 text-[10px] font-semibold text-sky-200">
                  {item.badge}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      {/* Discord-Nitro-style Animated Cosmetic Profile Plate */}
      <div className="border-t border-white/10 p-3">
        <button
          type="button"
          onClick={onOpenProfile}
          title="Personalizar placa, moldura e título"
          className={`rank-plate flex w-full items-center gap-2.5 rounded-2xl px-3 py-2.5 text-left ${plateClassFor(profile.plateId)}`}
        >
          <PlateEffectLayer variant={cosmeticEffectFor(profile.plateId)} />
          <div className={`relative z-10 ${frameClassFor(profile.frameId)}`}>
            <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-slate-950 text-xs font-black text-white">
              {initials}
            </span>
          </div>
          <div className="relative z-10 min-w-0 flex-1">
            <div className="flex items-center gap-1.5">
              <span className="truncate text-xs font-black text-white">
                {profile.handle || 'Player'}
              </span>
              <span className="rounded-full bg-amber-400/25 px-1.5 py-0.5 text-[8px] font-extrabold uppercase text-amber-100">
                {copy.betaBadge}
              </span>
            </div>
            <div className="mt-0.5 flex items-center gap-1 truncate text-[10px] font-semibold text-amber-200/90">
              <Crown className="h-2.5 w-2.5 shrink-0 text-amber-300" />
              <span className="truncate">{profile.title}</span>
            </div>
          </div>
        </button>
      </div>
    </aside>
  );
}

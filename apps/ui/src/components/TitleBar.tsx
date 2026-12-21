import { Droplets, Hexagon, Minus, Square, X } from 'lucide-react';
import { windowControls } from '../api/station';
import type { ThemeAccent, ThemeStyle } from '../types/station';

interface TitleBarProps {
  themeStyle: ThemeStyle;
  themeAccent: ThemeAccent;
  onChangeTheme: (style: ThemeStyle) => void;
  onChangeAccent: (accent: ThemeAccent) => void;
}

const ACCENTS: Array<{ id: ThemeAccent; color: string; label: string }> = [
  { id: 'gold', color: '#F59E0B', label: 'Ouro Colmeia' },
  { id: 'cyan', color: '#38BDF8', label: 'Ciano Cyber' },
  { id: 'amethyst', color: '#A855F7', label: 'Ametista' },
  { id: 'emerald', color: '#10B981', label: 'Esmeralda' },
  { id: 'silver', color: '#E2E8F0', label: 'Prata Vidro' },
];

export function TitleBar({
  themeStyle,
  themeAccent,
  onChangeTheme,
  onChangeAccent,
}: TitleBarProps) {
  return (
    <header
      data-tauri-drag-region
      className="hive-titlebar relative z-20 flex h-11 shrink-0 select-none items-center justify-between px-3"
    >
      {/* Left: Brand mark */}
      <div data-tauri-drag-region className="flex items-center gap-2.5">
        <img
          src="/assets/hive-logo.png"
          alt="HiVE Station"
          className="h-6 w-6 rounded-lg border border-amber-400/40 object-cover"
        />
        <span className="text-xs font-extrabold tracking-wider text-slate-100">
          HiVE <span style={{ color: 'var(--accent-soft)' }}>STATION</span>
        </span>
      </div>

      {/* Center: Quick Theme (Cyber-Hive / Liquid Glass) + Accent Tone switcher */}
      <div className="flex items-center gap-3">
        <div className="flex items-center rounded-full border border-white/12 bg-black/25 p-0.5">
          <button
            type="button"
            onClick={() => onChangeTheme('cyber-hive')}
            title="Tema Cyber-Hive (Colmeia Futurista)"
            className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px] font-semibold transition-all ${
              themeStyle === 'cyber-hive'
                ? 'bg-amber-500/25 text-amber-200 shadow-xs'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <Hexagon className="h-3 w-3" />
            Cyber-Hive
          </button>
          <button
            type="button"
            onClick={() => onChangeTheme('liquid-glass')}
            title="Tema Liquid Glass (estilo iPhone)"
            className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px] font-semibold transition-all ${
              themeStyle === 'liquid-glass'
                ? 'bg-white/20 text-white shadow-xs'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <Droplets className="h-3 w-3" />
            Liquid Glass
          </button>
        </div>

        <div className="hidden items-center gap-1.5 rounded-full border border-white/10 bg-black/25 px-2 py-1 sm:flex">
          {ACCENTS.map((item) => {
            const active = themeAccent === item.id;
            return (
              <button
                key={item.id}
                type="button"
                title={item.label}
                onClick={() => onChangeAccent(item.id)}
                className={`h-3.5 w-3.5 rounded-full transition-transform ${
                  active ? 'scale-125 ring-2 ring-white/80' : 'opacity-65 hover:scale-110 hover:opacity-100'
                }`}
                style={{ backgroundColor: item.color }}
              />
            );
          })}
        </div>
      </div>

      {/* Right: Custom frameless window controls */}
      <div className="flex items-center gap-1">
        <button
          type="button"
          onClick={() => windowControls.minimize()}
          className="flex h-7 w-8 items-center justify-center rounded-lg text-slate-300 transition-colors hover:bg-white/10 hover:text-white"
          aria-label="Minimize"
        >
          <Minus className="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          onClick={() => windowControls.toggleMaximize()}
          className="flex h-7 w-8 items-center justify-center rounded-lg text-slate-300 transition-colors hover:bg-white/10 hover:text-white"
          aria-label="Maximize"
        >
          <Square className="h-3 w-3" />
        </button>
        <button
          type="button"
          onClick={() => windowControls.close()}
          className="flex h-7 w-8 items-center justify-center rounded-lg text-slate-300 transition-colors hover:bg-red-500/80 hover:text-white"
          aria-label="Close"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
    </header>
  );
}

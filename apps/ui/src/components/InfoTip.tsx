import { Info } from 'lucide-react';

/** Compact technical tooltip icon (keeps main UI clean and human-friendly). */
export function InfoTip({ text }: { text: string }) {
  return (
    <span className="group relative inline-flex items-center">
      <Info
        className="h-3.5 w-3.5 cursor-help text-slate-400 transition-colors group-hover:text-amber-400"
        aria-label={text}
      />
      <span className="pointer-events-none absolute bottom-full left-1/2 z-50 mb-2 w-64 -translate-x-1/2 rounded-lg border border-slate-700/80 bg-[#0F172A] px-2.5 py-2 text-[11px] leading-relaxed text-slate-200 opacity-0 shadow-xl transition-opacity duration-150 group-hover:opacity-100">
        {text}
      </span>
    </span>
  );
}

import { Film, MessageSquare, Sparkles, Users } from 'lucide-react';
import type { Lang } from '../i18n/strings';
import { t } from '../i18n/strings';

interface CommunityPageProps {
  lang: Lang;
  onOpenLibrary: () => void;
}

export function CommunityPage({ lang, onOpenLibrary }: CommunityPageProps) {
  const copy = t(lang);

  const pillars = [
    {
      icon: MessageSquare,
      title: lang === 'pt-BR' ? 'Posts & Discussões' : 'Posts & Discussions',
      desc:
        lang === 'pt-BR'
          ? 'Atualizações de builds, testes de desempenho e tópicos da comunidade em um só lugar.'
          : 'Build updates, performance reports, and community threads in one place.',
    },
    {
      icon: Film,
      title: lang === 'pt-BR' ? 'Clipes & Vídeos' : 'Clips & Videos',
      desc:
        lang === 'pt-BR'
          ? 'Comparativos gráficos, testes de FPS e tutoriais curados pela comunidade.'
          : 'Graphics comparisons, FPS tests, and community-curated guides.',
    },
    {
      icon: Users,
      title: lang === 'pt-BR' ? 'Grupos & Salas' : 'Groups & Spaces',
      desc:
        lang === 'pt-BR'
          ? 'Canais organizados por jogo, hardware e builds para eliminar a troca constante de apps.'
          : 'Spaces organized by game, hardware, and builds so you never juggle separate apps.',
    },
  ];

  return (
    <div className="mx-auto max-w-5xl space-y-6 p-6">
      <div className="hive-honeycomb-hero rounded-3xl p-6">
        <div className="relative z-10">
          <div className="inline-flex items-center gap-1.5 rounded-full border border-amber-400/40 bg-amber-500/15 px-3 py-1 text-xs font-bold text-amber-200">
            <Sparkles className="h-3.5 w-3.5" />
            HiVE Station · Desktop + Web
          </div>
          <h1 className="mt-3 text-2xl font-black text-white">{copy.communityTitle}</h1>
          <p className="mt-1.5 max-w-2xl text-sm text-slate-200">{copy.communitySubtitle}</p>
          <p className="mt-3 text-xs text-slate-300/80">{copy.communityComingSoon}</p>
          <button
            type="button"
            onClick={onOpenLibrary}
            className="accent-btn mt-4 rounded-full px-5 py-2 text-xs font-extrabold"
          >
            {lang === 'pt-BR'
              ? 'Avaliar builds na Biblioteca'
              : 'Rate builds in Library'}
          </button>
        </div>
      </div>

      <div className="grid gap-4 md:grid-cols-3">
        {pillars.map((item) => {
          const Icon = item.icon;
          return (
            <div
              key={item.title}
              className="hive-panel rounded-3xl p-5"
            >
              <div className="flex h-10 w-10 items-center justify-center rounded-2xl border border-white/15 bg-black/30 text-amber-300">
                <Icon className="h-5 w-5" />
              </div>
              <h2 className="mt-4 text-sm font-bold text-white">{item.title}</h2>
              <p className="mt-1.5 text-xs leading-relaxed text-slate-300">{item.desc}</p>
            </div>
          );
        })}
      </div>
    </div>
  );
}

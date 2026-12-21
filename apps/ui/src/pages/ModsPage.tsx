import { CheckCircle2, RefreshCw, ShieldAlert } from 'lucide-react';
import { useState } from 'react';
import { stationApi } from '../api/station';
import { InfoTip } from '../components/InfoTip';
import type { Lang } from '../i18n/strings';
import { t } from '../i18n/strings';
import type { ModScanReport } from '../types/station';

export function ModsPage({ lang }: { lang: Lang }) {
  const copy = t(lang);
  const [report, setReport] = useState<ModScanReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function runScan() {
    setBusy(true);
    setError(null);
    try {
      const result = await stationApi.scanMods();
      setReport(result);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="mx-auto max-w-5xl space-y-6 p-6">
      <div className="hive-panel flex flex-wrap items-center justify-between gap-4 rounded-3xl p-6">
        <div>
          <div className="flex items-center gap-2">
            <h1 className="text-xl font-black text-white">{copy.modsTitle}</h1>
            <span className="rounded-full border border-sky-400/40 bg-sky-500/15 px-2.5 py-0.5 text-[11px] font-bold text-sky-200">
              {copy.testingBadge}
            </span>
            <InfoTip
              text={
                lang === 'pt-BR'
                  ? 'Lê apenas hash SHA-256 e assinatura Authenticode Win32 dos arquivos .dll e .asi encontrados — nunca carrega nem executa nenhum binário.'
                  : 'Reads only SHA-256 hashes and Win32 Authenticode signatures of .dll/.asi files — never loads or runs any binary.'
              }
            />
          </div>
          <p className="mt-1 text-sm text-slate-300">{copy.modsSubtitle}</p>
        </div>

        <button
          type="button"
          onClick={runScan}
          disabled={busy}
          className="accent-btn inline-flex items-center gap-2 rounded-full px-5 py-2 text-xs font-extrabold disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${busy ? 'animate-spin' : ''}`} />
          {copy.modsScanBtn}
        </button>
      </div>

      {error && (
        <div className="rounded-2xl border border-red-500/45 bg-red-500/15 p-3 text-xs text-red-100">
          {error}
        </div>
      )}

      {report && report.binaries.length === 0 && (
        <div className="hive-panel flex items-center gap-3 rounded-3xl border-emerald-400/40 p-5 text-sm text-emerald-200">
          <CheckCircle2 className="h-5 w-5 shrink-0 text-emerald-400" />
          {copy.modsClean}
        </div>
      )}

      {report && report.binaries.length > 0 && (
        <div className="space-y-3">
          {report.binaries.map((bin) => (
            <div
              key={bin.path}
              className="hive-panel rounded-2xl border-amber-400/35 p-4"
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <ShieldAlert className="h-4 w-4 text-amber-400" />
                  <span className="text-sm font-bold text-white">{bin.scope}</span>
                  <span className="rounded-full border border-amber-400/40 bg-amber-500/15 px-2.5 py-0.5 text-[10px] font-bold uppercase text-amber-200">
                    {bin.risk.replace(/_/g, ' ')}
                  </span>
                </div>
                <span className="text-xs text-slate-300">
                  {bin.authenticode.valid
                    ? `Assinada: ${bin.authenticode.signer || 'Válida'}`
                    : lang === 'pt-BR'
                      ? 'Sem assinatura confiável'
                      : 'No trusted signature'}
                </span>
              </div>
              <p className="mt-2 text-xs text-slate-200">
                {lang === 'pt-BR' ? bin.reviewNotePt : bin.reviewNoteEn}
              </p>
              <div className="mt-2 truncate font-mono text-[11px] text-slate-400">
                {bin.path} · SHA-256: {bin.sha256.slice(0, 16)}…
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

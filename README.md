# HiVE Station

Plataforma desktop/web modular construída com **Tauri v2** — **Core & Segurança 100% em Rust (`hive-core`)** + **UI compartilhada em React / TypeScript / Tailwind**.

> **Zero dependência na raiz `C:\` · Offline-first · Zero telemetria silenciosa · Funciona em conta padrão do Windows (sem Admin).**

## Principais Recursos

- **Runtime 100% isolado por usuário (`%LOCALAPPDATA%\HiVE Station\`):** binário, configurações, builds, fontes, mods, cofre de saves, quarentena e logs vivem exclusivamente na pasta local do usuário atual.
- **Auto-Instalação & Migração Segura (SHA-256):**
  - Ao abrir em qualquer máquina ou conta Windows padrão, instala-se automaticamente em `%LOCALAPPDATA%\HiVE Station\bin\HiVE Station.exe` (com validação SHA-256 e atalho por usuário no Menu Iniciar).
  - Descobre saves antigos, cria **backup imutável** (`saves\backups\legacy-migration-<timestamp>\`), copia para o **Cofre Unificado** (`saves\vault\`) e para a pasta exata `ports\<slug>\data\<TITLE_ID>\saves\`, validando **cada arquivo com SHA-256**.
  - Só limpa as pastas antigas do launcher em `%LOCALAPPDATA%` se 100% dos saves passarem na validação SHA-256 com zero erros (nunca toca pastas de jogo ou repositórios fora do `%LOCALAPPDATA%`).
- **Motor Determinístico de Segurança (`crates/hive-core`):**
  - Scanner estático de brechas (`scan_repo_for_breaches`) antes de qualquer compilação.
  - Verificação Win32 Authenticode (`WinVerifyTrust` + extração de assinante via `crypt32`).
  - Pinagem SHA-256 de binários e `shader-replace/` (`config/security-manifest.json`).
  - Neutralização de scripts inseguros, quarentena de proxies legados e sanitização segura contra junctions NTFS.
  - Quarentena permanente de builds bloqueadas sob revisão de segurança (`VODKA`).
  - Builds oficiais blindadas (`HiVE EDITION — Bogdy V2.4.0` e `HiVE EDITION — CNF`) separadas e isoladas das builds da comunidade **PortWatch VI** (sincronização estritamente manual via WinHTTP).
- **Ferramentas & UX Gamer:**
  - Dois temas selecionáveis: **Cyber-Hive** (colmeia cyberpunk) e **Liquid Glass** (vidro translúcido), com 5 paletas de acento e i18n `PT-BR ↔ EN`.
  - Sistema competitivo de patentes/elos 3D, Smart Presets 1-clique, editor bidirecional `F10` (`settings.ini`), diagnóstico de performance/overlays (`RTSS`/`Afterburner`), inspeção transparente de SDKs oficiais (`D3D12 Agility`, `DLSS/DLSS-G/DLSS-D`, `Streamline`, `AMD FSR`) e Estúdio de Perfil.

## Como Compilar Localmente

Pré-requisitos de desenvolvimento: **Rust** (stable MSVC) e **Node.js LTS**.

```powershell
# 1. Compilar a interface Web/UI
cd apps/ui
npm install
npm run build

# 2. Rodar análise estática e testes do workspace Rust
cd ../..
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 3. Gerar o executável Release único (UI embutida via custom-protocol)
cargo build --release -p hive-station-desktop
```

O executável final será gerado em `target\release\hive-station-desktop.exe`.

## Licença

Distribuído sob a licença **GPL-3.0-only** — veja o arquivo [LICENSE](LICENSE).

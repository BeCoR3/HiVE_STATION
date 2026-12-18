# 🐝 HiVE Station

> **Jogue tranquilo, sem dor de cabeça e com o seu PC protegido.**  
> O **HiVE Station** é um gerenciador leve, moderno e 100% gratuito em **Rust** feito para organizar, configurar e rodar ports de GTA VI no Windows com **isolamento real e camadas extras de proteção** — para você curtir o jogo sem medo de um mod falso ou arquivo de terceiro acabar mexendo onde não deve no seu computador.

---

## 🛡️ Por que usar o HiVE Station?

A comunidade faz um trabalho incrível criando e evoluindo ports de GTA VI todos os dias. Como o foco natural desses projetos é desempenho e praticidade, muitos deles deixam portas de conveniência abertas — como carregamento automático de DLLs/mods da pasta, scripts de atalho ou permissões amplas do Windows.

Essas facilidades **não são um problema por si só**, mas **podem ser aproveitadas no futuro por terceiros mal-intencionados** (como mods falsos, repacks adulterados ou arquivos baixados de grupos desconhecidos) para executar código indesejado ou rodar processos ocultos no seu PC.

O **HiVE Station** adiciona uma camada de proteção silenciosa e transparente ao redor da sua jogatina:

- **Jogue com a cabeça tranquila:** antes de compilar ou abrir um port, o HiVE Station verifica automaticamente se existem scripts arriscados ou portas abertas que possam ser exploradas por mods de terceiros.
- **Tudo organizado e isolado no seu usuário:** nada de espalhar arquivos pela raiz `C:\` ou pedir senha de Administrador à toa. O app, os ports, os mods e seus saves ficam organizados dentro da pasta local do seu usuário (`%LOCALAPPDATA%\HiVE Station\`), funcionando perfeitamente até em **contas padrão do Windows**.
- **Componentes oficiais verificados:** DLSS, Frame Generation, Streamline, AMD FSR e DirectX 12 só entram se tiverem **assinatura digital oficial válida** da Microsoft, NVIDIA ou AMD.
- **Zero atualizações surpresa e zero telemetria:** nada roda em segundo plano e nada é baixado ou enviado sem você clicar e autorizar.
- **Seus saves sempre protegidos:** cofre unificado de saves com backup automático antes de qualquer troca de versão ou port.

---

## ✨ O que já vem pronto no app

- **Builds HiVE EDITION em destaque:** acesso rápido às nossas edições blindadas e atualizadas (**HiVE EDITION V2.5.0+ Unificada** para NVIDIA/AMD/Intel e **HiVE EDITION — CNF Origins**), sempre isoladas das demais builds da comunidade (**PortWatch VI**).
- **Visual Gamer Moderno:** escolha entre os temas **Cyber-Hive** e **Liquid Glass**, com 5 paletas de cor, sistema de patentes/elos 3D e idioma **PT-BR ↔ EN**.
- **Configuração sem complicação:** presets inteligentes em 1 clique para o seu hardware, editor integrado do menu `F10` (`settings.ini`) e diagnóstico de gargalos/overlays (como conflitos com RTSS/Afterburner).
- **Instalação limpa em 1 clique:** ao abrir o executável, ele se organiza automaticamente na pasta do usuário e importa seus saves antigos com verificação de integridade (sem apagar nada até confirmar que 100% dos seus arquivos estão intactos).

---

## ⬇️ Download Rápido

Baixe a versão pronta para Windows na aba [**Releases**](https://github.com/BeCoR3/HiVE_STATION/releases/latest) (com arquivo `SHA256SUMS.txt` para conferência). Não precisa instalar Node.js, .NET nem nada extra — é só baixar e abrir.

---

## 🛠️ Como Compilar do Código-Fonte (Para Desenvolvedores)

Pré-requisitos apenas na máquina de desenvolvimento: **Rust** (stable MSVC) e **Node.js LTS**.

```powershell
# 1. Compilar a interface
cd apps/ui
npm install
npm run build

# 2. Verificar código e rodar testes do núcleo em Rust
cd ../..
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 3. Gerar o executável único em Release
cargo build --release -p hive-station-desktop
```

O executável final é gerado em `target\release\hive-station-desktop.exe`.

---

## 📜 Licença e Comunidade

Distribuído sob a licença **GPL-3.0-only** — veja o arquivo [LICENSE](LICENSE).  
Respeitamos e creditamos todos os desenvolvedores da comunidade que tornam os ports possíveis. O objetivo do **HiVE Station** é somar segurança, praticidade e tranquilidade para quem joga.

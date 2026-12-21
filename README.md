# 🐝 HiVE Station

> **Jogue tranquilo, sem dor de cabeça e com o seu PC protegido.**  
> O **HiVE Station** é um gerenciador leve, moderno e 100% open-source em **Rust + Tauri v2** feito para organizar, auditar, configurar e rodar ports de GTA VI no Windows com **isolamento real e camadas extras de proteção** — para você curtir o jogo sem medo de um mod falso, repack adulterado ou arquivo de terceiro acabar mexendo onde não deve no seu computador.

---

## 🛡️ Por que usar o HiVE Station?

A comunidade faz um trabalho incrível criando e evoluindo ports de GTA VI todos os dias. Como o foco natural desses projetos é desempenho, compatibilidade rápida e praticidade para o jogador, é muito comum que builds e scripts auxiliares adotem **atalhos de conveniência** — como carregamento automático de DLLs/mods da pasta, scripts `.bat`/`.ps1` para configurar o sistema ou permissões amplas do Windows.

Esses atalhos **são escolhas comuns de engenharia focada em praticidade, não indicando má intenção por parte dos desenvolvedores dos ports**. Porém, na prática, eles **criam superfícies de ataque que podem ser exploradas por terceiros mal-intencionados** — por exemplo, um mod falso, um arquivo baixado de grupos desconhecidos ou um repack adulterado pode se aproveitar dessas portas abertas para executar código silencioso, sequestrar DLLs do sistema ou alterar configurações de segurança do Windows.

O objetivo do **HiVE Station** e das edições **HiVE EDITION** é demonstrar, de forma transparente e auditável, que **o jogo funciona normalmente — com o mesmo desempenho e recursos gráficos — sem nenhuma dessas brechas abertas**, usando apenas **DLLs originais, verificáveis e instaladas explicitamente pelo usuário**, sem scripts `.bat`/`.ps1` mexendo no Windows Defender ou pedindo privilégios de Administrador sem necessidade.

---

## 🔍 Superfícies de Risco Críticas e Altas Corrigidas

Abaixo estão os principais padrões técnicos de risco **Crítico** e **Alto** identificados em auditorias estáticas de código e neutralizados nas edições **HiVE EDITION** (**Bogdy V2.5.0**, **Vodka V0.8.1** e **CNF**) e no **HiVE Station**:

| Severidade | Padrão Técnico Encontrado | Como Terceiros (ex.: Mods / Repacks) Poderiam Explorar | Correção Aplicada (Jogo 100% Funcional) |
| :--- | :--- | :--- | :--- |
| 🔴 **Crítica** | **Scripts `.bat` / `.ps1` adicionando exclusões no Windows Defender (`Add-MpPreference`) e executando PowerShell oculto com elevação (`-Verb RunAs -WindowStyle Hidden`)** | Qualquer arquivo malicioso copiado para a pasta excluída (ou um mod baixado de fora) passaria a rodar **invisível ao antivírus**, podendo também reutilizar o fluxo elevado para modificar o sistema ou o registro (`HKLM`). | **Removidos 100% dos scripts `.bat`/`.ps1`/`.nsi` e chamadas de elevação oculta.** O HiVE Station e os ports rodam em **conta padrão do Windows** dentro de `%LOCALAPPDATA%\HiVE Station\`, sem tocar no Windows Defender. |
| 🔴 **Crítica** | **Carregamento automático irrestrito de `.dll` / `.asi` de pastas locais (`mods\*.dll`, `ViceHook.dll`, loaders de DLLs fechadas)** | Basta um mod falso ou pacote adulterado soltar uma DLL qualquer na pasta do jogo para ela ser carregada automaticamente no processo do port — sem aviso, sem assinatura e com acesso total aos dados do usuário. | **Auto-load irrestrito desativado.** DLLs de terceiros não são carregadas silenciosamente. No modo Multiplayer (AmericasM), o carregamento é estritamente *opt-in* e exige **caminho absoluto + verificação criptográfica SHA-256 em tempo constante**. |
| 🔴 **Crítica** | **Download silencioso de binários fechados e auto-update em segundo plano** | Se um domínio, link externo ou pacote de atualização for comprometido, um binário diferente pode ser baixado e executado automaticamente sem o usuário saber ou poder revisar o código. | **Offline-first e zero auto-update silencioso.** Nenhuma atualização, código ou componente é baixado sem ação explícita do usuário e conferência de hash **SHA-256** (`SHA256SUMS.txt`). |
| 🟠 **Alta** | **DLL Hijacking / Sideloading por ordem de busca insegura (`LoadLibraryW` sem restrição de diretório para DLLs do Windows como `wintrust.dll`, `crypt32.dll`, `nvapi64.dll`, `avrt.dll`, `kernel.rs`)** | Um mod ou pacote pode colocar uma DLL falsa com nome de biblioteca do Windows na pasta do jogo. Como o Windows procura primeiro na pasta atual, o port acabaria carregando a DLL falsa em vez da original do sistema. | **Trava estrita para `System32` (`LOAD_LIBRARY_SEARCH_SYSTEM32`)** em todas as bibliotecas do sistema e verificação offline de assinatura digital (**Authenticode**) para SDKs oficiais (NVIDIA DLSS/Streamline, AMD FSR e Microsoft D3D12 Agility), instalados explicitamente pelo usuário. |
| 🟠 **Alta** | **Escrita no Registro global (`HKLM`), serviços/drivers e modificação implícita de perfis de driver dentro do executável do jogo** | Permite que o processo do jogo (ou um mod carregado nele) altere configurações globais da máquina de forma silenciosa e persistente. | **Política somente-leitura dentro do motor do jogo.** Ajustes opcionais (como o perfil NVIDIA `0x001ABC0F` / Shader Heap) só são aplicados quando o próprio usuário clica explicitamente na aba *SDKs & Performance* do launcher. |
| 🟠 **Alta** | **Serviços/endpoints locais abertos ou comandos shell externos sem validação estrita** | Uma página web aberta no navegador ou um processo local sem privilégios poderia interagir com rotas locais expostas ou explorar entradas não sanitizadas. | **Zero servidores HTTP locais abertos** no launcher e nos ports; validação estrita contra *path traversal*, links simbólicos (*reparse points*) e injeção de comandos em todas as entradas. |

> 💡 **Em resumo:** todas essas correções preservam **100% da performance, gráficos, DLSS/FSR, controles e recursos do jogo**, apenas fechando as portas que terceiros poderiam usar para comprometer o PC do jogador.

---

## ✨ O que já vem pronto no HiVE Station

- **Top 3 Builds HiVE EDITION (0 brechas estáticas):** acesso em 1 clique às nossas edições blindadas (**HiVE EDITION — Bogdy V2.5.0**, **HiVE EDITION — Vodka V0.8.1** e **HiVE EDITION — CNF**), sempre separadas das demais builds comunitárias (**PortWatch VI**), com link direto para o código-fonte de cada repositório.
- **Auditoria Estática Integrada:** botão **Verificar** que analisa o código-fonte antes de compilar ou rodar, listando qualquer padrão de risco detectado.
- **Multiplayer AmericasM Blindado:** aba integrada com lista de servidores, isolamento total de saves (`data-mp\`, nunca toca no seu save de Singleplayer), cliente `americasm.dll` + `americasm-signatures.toml` verificados por SHA-256 e privacidade *opt-in* (Discord/Steam desligados por padrão).
- **SDKs Oficiais Verificáveis:** instalação explícita e validada de **DirectX 12 Agility**, **NVIDIA DLSS / Streamline** e **AMD FSR**, reaproveitados automaticamente por todas as builds.
- **Cache Persistente & Pré-Compilação Turbo:** pipelines/shaders preservados entre atualizações com barra de progresso ao vivo e modo de economia automática de CPU/GPU quando o jogo está aberto ou a janela está em segundo plano.
- **Visual Gamer Moderno:** temas **Cyber-Hive** e **Liquid Glass**, 5 paletas de cor, sistema de patentes/elos, presets inteligentes em 1 clique, editor do menu `F10` (`settings.ini`) e idioma **PT-BR ↔ EN**.
- **Cofre Unificado de Saves:** backup automático e sincronização com verificação SHA-256 dentro de `%LOCALAPPDATA%\HiVE Station\`.

---

## ⬇️ Download Rápido

Baixe o instalador para Windows na aba [**Releases**](https://github.com/BeCoR3/HiVE_STATION/releases/latest) (com `SHA256SUMS.txt` para conferência de integridade).  
Não precisa instalar Node.js nem .NET — funciona perfeitamente em conta padrão do Windows.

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
Respeitamos e creditamos todos os desenvolvedores da comunidade que tornam os ports possíveis. O objetivo do **HiVE Station** é somar segurança, transparência e tranquilidade para quem joga.

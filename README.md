# dev-bar

Barra flutuante na borda da tela do Windows 11 que troca de projeto em cerca de 2 segundos e mostra se o repositório atual está em dia com a branch padrão.

## Pré-requisitos para usar

- Windows 11 (o instalador baixa o WebView2 se faltar)
- `git` no PATH
- Um editor da família do VS Code (VS Code, Insiders, Cursor, Windsurf) ou outro programa escolhido em Configurações → Aplicativos
- Windows Terminal (`wt`); o shell (perfil padrão, Git Bash, PowerShell, PowerShell 7 ou cmd) é escolhido em Configurações → Aplicativos

## Instalação

Rode o instalador `dev-bar_<versão>_x64-setup.exe` (gerado em `src-tauri/target/release/bundle/nsis/`). Ele instala para o usuário atual, sem pedir administrador.

Na primeira execução, sem repositórios cadastrados, a janela de cadastro abre sozinha. O dev-bar passa a iniciar com o Windows (dá para desligar em Configurações) e fica na bandeja do sistema.

Os dados ficam em `%APPDATA%\dev-bar\dev-bar.db`. Desinstalar não apaga esse arquivo: reinstalando, o cadastro volta. Para começar do zero, apague a pasta.

## Uso

| Ação | Como |
| --- | --- |
| Ver a saúde dos repos | Pare o mouse na borda da tela onde a barra está (topo, direita, base ou esquerda, em qualquer ponto). O atraso para aparecer é configurável |
| Mudar a barra de lugar | Arraste a barra: ao soltar, ela vai para a borda mais próxima. Ou escolha a borda e o ponto em Configurações → Barra |
| Trocar de projeto | `Ctrl+Alt+J`, digite parte do nome ou use `1–4` para os recentes |
| Abrir o trocador pelo mouse | Clique na barra; clicar num número abre já filtrado (ex.: só os atrasados, com "Pull nos N") |
| Ações rápidas no trocador | Botões em cada linha: pull (`Ctrl+U`), editor (`Enter`), terminal (`Ctrl+T`), Explorador de Arquivos (`Ctrl+E`), página do repo (`Ctrl+O`) e fixar (`Ctrl+P`) |
| Sincronizar todos | Botão na barra ou no rodapé do trocador |
| Sincronizar um repositório | Botão **Sincronizar** na página do repositório |
| Corrigir o link da página do repo | Campo **Link da página** no repositório; por padrão segue o remoto `origin` |
| Ligar ou desligar a barra | `Ctrl+Alt+H` ou menu da bandeja |
| Mostrar a barra sem o mouse | `Ctrl+Alt+K` (configurável): aparece por alguns segundos, como ao parar o mouse na borda; apertar de novo esconde |
| Cadastro e configurações | Menu da bandeja |

## Desenvolvimento

Pré-requisitos: Node.js 22+ e Rust (toolchain `stable-x86_64-pc-windows-msvc`).

```sh
npm install
npm run tauri dev
```

Erros da interface aparecem no terminal do `tauri dev` com o prefixo `[dev-bar:<janela>]`.

## Verificações

```sh
npm run check                                   # TypeScript, ESLint e Prettier
npm test                                        # testes da interface (vitest)
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

Testes manuais com programas reais (rodam só quando pedidos):

```powershell
$env:DEV_BAR_TEST_REPO = "C:\caminho\do\repo"
cargo test -- --ignored foca_editor_real      # foca ou abre o VS Code
cargo test -- --ignored lista_apps_real --nocapture  # editores e shells detectados
cargo test -- --ignored abre_terminal_real    # abre o Windows Terminal
cargo test -- --ignored tela_cheia_agora --nocapture
```

## Instalador

```sh
npm run tauri build
```

## Estrutura

- `src/` — interface React. Só desenha; pede ao núcleo e escuta eventos.
  - `App.tsx` e `components/` — a barra (recolhida, trocador, trocando, notificação)
  - `manager/` — janela de cadastro e configurações
- `src-tauri/src/` — núcleo em Rust:
  - `window` — janela da barra, modos, posição nas bordas, arraste e visibilidade (hover, tela cheia)
  - `shortcuts` — atalhos globais configuráveis
  - `switcher` — troca de contexto (editor, terminal e Explorador)
  - `size` — tamanho da pasta de um repo
  - `apps` — detecção e escolha do editor e do shell do terminal
  - `git` — status, pull seguro, inspeção de pastas e URL do remoto
  - `monitor` — fetch agendado (cron) e cache de status
  - `actions` — Pull, Sincronizar todos e Abrir repositório
  - `db` — SQLite, migrações e cadastro
  - `project`, `manager`, `tray` — projeto atual, janela de cadastro e bandeja

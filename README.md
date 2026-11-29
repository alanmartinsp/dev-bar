<div align="center">

<img src="src-tauri/icons/128x128.png" alt="" width="72" height="72">

# dev-bar

**Troque de projeto em segundos e veja quais repositórios precisam de você.**

Uma barra flutuante para Windows que reúne seus repositórios git: o estado de cada um, a troca de contexto pelo teclado e o pull seguro, sem sair do que você está fazendo.

[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-blue.svg)](LICENSE)
![Plataforma: Windows 11](https://img.shields.io/badge/Windows-11-0078D4.svg)
![Feito com Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB.svg)
![Estado: beta](https://img.shields.io/badge/estado-beta-orange.svg)

<img src="assets/barra.png" alt="Barra do dev-bar: 3 repositórios em dia, 1 atrasado, 1 com alterações e 1 com problema" width="400">

</div>

## Sumário

- [Recursos](#recursos)
- [Capturas de tela](#capturas-de-tela)
- [Instalação](#instalação)
- [Primeiros passos](#primeiros-passos)
- [Atalhos](#atalhos)
- [Estados dos repositórios](#estados-dos-repositórios)
- [Segurança e privacidade](#segurança-e-privacidade)
- [Solução de problemas](#solução-de-problemas)
- [Desenvolvimento](#desenvolvimento)
- [Contribuição](#contribuição)
- [Licença](#licença)

## Recursos

- **Saúde dos repositórios num relance.** A barra mostra quantos estão em dia, atrasados, alterados ou com problema. Clique num número para ver só aqueles.
- **Troca de projeto pelo teclado.** Abra o trocador, digite parte do nome e tecle `Enter`: o editor do projeto vem para a frente.
- **Pull seguro.** Só avança por fast-forward, com a árvore limpa e na branch padrão. Nunca faz stash, reset ou force.
- **Fetch automático.** Roda a cada 2 horas por padrão, com agenda configurável por expressão cron.
- **Suas ferramentas.** VS Code, VS Code Insiders, Cursor, Windsurf ou outro programa; Git Bash, PowerShell, PowerShell 7 ou cmd no Windows Terminal.
- **Página do repositório.** Abre GitHub, Bitbucket, Azure DevOps e outros serviços, com link ajustável por repositório.
- **Comandos ao abrir.** Cada projeto pode rodar seus próprios comandos no terminal quando você troca para ele.
- **Atualização automática.** Baixa a versão nova em segundo plano, mostra o que mudou e só instala quando você pede.
- **Discreta.** Fica em qualquer ponto das quatro bordas do monitor principal, some quando não é usada e não aparece sobre apps em tela cheia.

## Capturas de tela

**Trocador:** busca, recentes, filtros por estado e ações rápidas.

<img src="assets/trocador.png" alt="Trocador com repositórios recentes, filtros por estado e ações rápidas em cada linha" width="640">

**Repositórios:** grupos, estado detalhado e configurações de cada projeto.

<img src="assets/repositorios.png" alt="Janela de repositórios com a lista agrupada e os detalhes do projeto selecionado" width="860">

<sub>Capturas com repositórios de exemplo.</sub>

## Instalação

### Requisitos

| Requisito | Observação |
| --- | --- |
| Windows 11 (64 bits) | O instalador baixa o WebView2, se faltar |
| [Git](https://git-scm.com/download/win) | Disponível no `PATH` |
| [Windows Terminal](https://aka.ms/terminal) | Usado para abrir o terminal dos projetos |
| Um editor | Da família do VS Code ou outro programa à sua escolha |

### Instalador

1. Baixe o `dev-bar_<versão>_x64-setup.exe` mais recente na [página de releases](https://github.com/alanmartinsp/dev-bar/releases).
2. Execute o instalador. Ele instala só para o seu usuário e não pede administrador.
3. Se o SmartScreen avisar, clique em **Mais informações → Executar assim mesmo**. O instalador ainda não tem assinatura digital.

O dev-bar passa a iniciar com o Windows e fica na bandeja do sistema. Você pode desligar o início automático em **Configurações → Sistema**.

### Atualizações

A partir da versão 0.2.0, o dev-bar procura uma versão nova ao abrir e uma vez por dia, e a baixa em segundo plano. Quando ela está pronta, a engrenagem da barra ganha um ponto e a janela mostra o que mudou. **Nada reinicia sozinho**: a troca acontece quando você clica em **Reiniciar e atualizar**.

Em **Configurações → Sistema** você pode procurar na hora ou desligar a procura automática. Quem usa a 0.1.0 ou uma beta precisa instalar a versão nova à mão uma última vez; saia do dev-bar pela bandeja antes. Os repositórios e as configurações são mantidos.

## Primeiros passos

1. **Cadastre um repositório.** Na primeira execução a janela abre sozinha. Escolha uma pasta ou arraste-a para a janela.
2. **Veja a barra.** Pare o mouse no centro do topo da tela, ou pressione `Ctrl+Alt+K`.
3. **Troque de projeto.** Pressione `Ctrl+Alt+J`, digite parte do nome e tecle `Enter`.
4. **Deixe do seu jeito.** Arraste a barra para outra borda e escolha o editor e o terminal em **Configurações → Aplicativos**.

## Atalhos

### Globais

Funcionam em qualquer aplicativo e podem ser trocados em **Configurações → Atalhos**.

| Atalho padrão | Ação |
| --- | --- |
| `Ctrl+Alt+J` | Abrir o trocador |
| `Ctrl+Alt+K` | Mostrar a barra por alguns segundos |
| `Ctrl+Alt+H` | Ligar ou desligar a barra |

### No trocador

| Atalho | Ação |
| --- | --- |
| `↑` `↓` | Navegar |
| `Enter` | Abrir no editor |
| `1` a `4` | Abrir um recente (com a busca vazia) |
| `Ctrl+U` | Pull seguro |
| `Ctrl+T` | Abrir o terminal |
| `Ctrl+E` | Abrir no Explorador de Arquivos |
| `Ctrl+O` | Abrir a página do repositório |
| `Ctrl+P` | Fixar ou desafixar |
| `Esc` | Fechar |

## Estados dos repositórios

O estado é calculado em relação à branch padrão de cada repositório. Quando mais de um se aplica, vale o primeiro da lista.

| Estado | Significado |
| --- | --- |
| `⚠ conflito` | Há conflitos de merge ou rebase para resolver |
| `⟳ rebase` | Há um rebase ou merge em andamento |
| `● N alterados` | Há arquivos modificados sem commit |
| `↓N` | Faltam N commits da branch padrão remota |
| `✓ em dia` | Nenhum dos anteriores |

## Segurança e privacidade

- **Seus arquivos.** Sincronizar e o fetch automático nunca descartam alterações. Se um pull não for seguro, o dev-bar explica o motivo e não mexe no repositório.
- **Seus dados ficam na sua máquina.** O cadastro é um banco SQLite em `%APPDATA%\dev-bar\dev-bar.db`.
- **Sem telemetria.** O dev-bar não envia dados de uso. Ele acessa a rede pelo `git`, para falar com os seus remotos, e o GitHub, para procurar atualizações. O navegador só abre quando você pede.
- **Atualizações assinadas.** O app só instala pacotes assinados com a chave deste projeto.
- **Suas credenciais.** A autenticação é a do `git` já configurado na sua máquina; o dev-bar não pede nem guarda senhas.
- **Comandos ao abrir** rodam com as suas permissões. Cadastre apenas comandos em que confia.
- **Remover um repositório** apaga só o cadastro, nunca a pasta.

Desinstalar não apaga o banco de dados. Para começar do zero, saia do dev-bar e apague a pasta `%APPDATA%\dev-bar`.

## Solução de problemas

<details>
<summary><strong>A barra não aparece ao parar o mouse na borda</strong></summary>

Confira se **Configurações → Barra → Barra ativa** está ligada; o atalho `Ctrl+Alt+H` também a desliga. A barra não aparece sobre apps em tela cheia e espera um instante antes de surgir (**Atraso para mostrar**).

</details>

<details>
<summary><strong>Um atalho global não funciona</strong></summary>

Outro programa pode estar usando a mesma combinação. Escolha outra em **Configurações → Atalhos**.

</details>

<details>
<summary><strong>A página do repositório não abre no endereço certo</strong></summary>

Em alguns serviços, como Bitbucket próprio, o endereço do remoto é diferente do endereço da página. Corrija o campo **Link da página** no repositório.

</details>

<details>
<summary><strong>O pull está indisponível</strong></summary>

Passe o mouse sobre o botão para ver o motivo: alterações sem commit, outra branch, histórico divergente ou uma operação em andamento. Resolva no terminal e tente de novo.

</details>

<details>
<summary><strong>O estado mostra "remoto inacessível"</strong></summary>

O `git fetch` falhou. Rode `git fetch` na pasta do repositório para ver o erro, em geral de rede ou de credencial.

</details>

## Desenvolvimento

### Tecnologias

[Tauri 2](https://tauri.app) com núcleo em Rust, interface em React 19 e TypeScript, e SQLite para os dados.

### Preparação

Instale o Node.js 22 ou mais recente, o Rust (`stable-x86_64-pc-windows-msvc`) e os [pré-requisitos do Tauri para Windows](https://tauri.app/start/prerequisites/). Depois:

```sh
git clone https://github.com/alanmartinsp/dev-bar.git
cd dev-bar
npm install
npm run tauri dev
```

Feche o dev-bar instalado antes: só uma cópia roda por vez, e a versão de desenvolvimento usa o mesmo banco de dados. Erros da interface aparecem no terminal com o prefixo `[dev-bar:<janela>]`.

### Comandos

| Comando | O que faz |
| --- | --- |
| `npm run tauri dev` | Roda o app em modo de desenvolvimento |
| `npm run check` | Verifica TypeScript, ESLint e Prettier |
| `npm test` | Roda os testes da interface |
| `npm run tauri build` | Gera o instalador em `src-tauri/target/release/bundle/nsis/` |

Para o núcleo, dentro de `src-tauri/`:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

<details>
<summary>Testes manuais com programas reais</summary>

Rodam só quando pedidos, dentro de `src-tauri/`:

```powershell
$env:DEV_BAR_TEST_REPO = "C:\caminho\do\repo"
cargo test -- --ignored foca_editor_real             # foca ou abre o VS Code
cargo test -- --ignored abre_terminal_real           # abre o Windows Terminal
cargo test -- --ignored lista_apps_real --nocapture  # editores e shells detectados
cargo test -- --ignored tela_cheia_agora --nocapture # detecção de tela cheia
```

</details>

### Publicar uma versão

1. `node scripts/release.mjs set-version <x.y.z>` muda a versão em todos os arquivos.
2. Escreva as notas em `release-notes/<x.y.z>.md`. Sem elas, a publicação falha.
3. Com a mudança na `main`, rode o workflow **Release** no GitHub Actions. Ele testa, gera o instalador, assina e publica.

### Estrutura

```text
src/                  Interface React: só desenha, pede ao núcleo e escuta eventos
├── components/       Barra, trocador, troca em andamento e notificação
├── hooks/            Configurações, status e progresso
└── manager/          Janela de repositórios e configurações

src-tauri/src/        Núcleo em Rust
├── actions.rs        Pull, sincronização e página do repositório
├── apps.rs           Detecção e escolha do editor e do shell
├── db/               SQLite, migrações e cadastro
├── git/              Status, pull seguro, inspeção de pastas e URL do remoto
├── monitor.rs        Fetch agendado e cache de status
├── shortcuts.rs      Atalhos globais
├── switcher/         Editor, terminal e Explorador de Arquivos
├── tray.rs           Bandeja do sistema
├── updates.rs        Atualização automática
└── window.rs         Janela da barra: posição, arraste e visibilidade
```

As decisões de projeto do núcleo estão em [src-tauri/README.md](src-tauri/README.md).

## Contribuição

Encontrou um problema ou tem uma ideia? [Abra uma issue](https://github.com/alanmartinsp/dev-bar/issues) com a versão do dev-bar, a versão do Windows e os passos para reproduzir.

Para enviar código, faça um fork, crie sempre a sua branch a partir de `main`, mantenha as verificações acima passando e abra um pull request para a `main` deste repositório. As mesmas verificações rodam automaticamente no pull request.

## Licença

Distribuído sob a [licença MIT](LICENSE). © 2026 Alan Martins.

As marcas GitHub, Bitbucket, Azure DevOps e Visual Studio Code pertencem aos seus donos. O dev-bar não é afiliado a eles.

# dev-bar

Ilha dinâmica no topo da tela do Windows 11 que troca de projeto em cerca de 2 segundos e mostra se o repositório atual está em dia com a branch padrão.

## Pré-requisitos

- Windows 11 com WebView2
- Node.js 22+ e npm
- Rust (toolchain `stable-x86_64-pc-windows-msvc`)
- `git`, VS Code com `code` no PATH e Windows Terminal (`wt`)

## Desenvolvimento

```sh
npm install
npm run tauri dev
```

## Verificações

```sh
npm run check                                   # TypeScript, ESLint e Prettier
npm test                                        # testes da interface (vitest)
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

## Estrutura

- `src/` — interface React. Só desenha; pede ao núcleo e escuta eventos.
- `src-tauri/src/` — núcleo em Rust:
  - `window` — janela da ilha e atalhos globais
  - `git` — fetch agendado e status dos repos
  - `switcher` — troca de contexto (VS Code e terminal)
  - `db` — cadastro e dados em SQLite

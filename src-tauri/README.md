# Núcleo do dev-bar (Rust)

## Decisões

### Cliques fora da barra (T03)

A janela da barra tem sempre o tamanho exato do conteúdo do estado atual (recolhida, trocador...). A interface mede o elemento `.island` com um `ResizeObserver` e chama o comando `set_island_size`, que redimensiona a janela e a mantém no ponto escolhido da borda.

Alternativa descartada: manter a janela grande e alternar `set_ignore_cursor_events` conforme o cursor estiver sobre a barra. Ela exigiria acompanhar o cursor o tempo todo, o que custa CPU em repouso e tem casos de borda (o cursor entra na barra antes de o evento ser religado).

Limitação: os cantos arredondados da barra ficam dentro do retângulo da janela, então um clique exatamente nesses cantos não passa para a janela de baixo. Na prática, é uma área de poucos pixels.

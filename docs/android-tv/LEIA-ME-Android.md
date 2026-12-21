# Nuvio Native 0.3.9 para Android TV

Esta branch contém o código do projeto com as mudanças locais do seletor de fontes de ícones brancos. A revisão de base é 78611648cd262d68357964ffe4b76762bcac27a8.

## Onde começar

- `docs/nuvio/HANDOFF.md` para a passagem técnica existente.
- `docs/nuvio/FEATURE.md` e `ARCHITECTURE.md` na mesma pasta para funcionalidades e arquitetura.
- `docs/nuvio/PLAYBACK.md` e `SIM-LOOP.md` para reprodução e execução no simulador.
- `.impeccable/design.json` para os tokens visuais.
- `rust-modules/screens/`, `ui/` e `gfx/` para telas, foco, componentes e renderização. O seletor está em `screens/src/alt_sources/` e em `ui/src/table.rs`, relativos a `rust-modules/`.
- `rust-modules/platform-desktop/` e `platform-webos/` para exemplos de integração do núcleo com o sistema. `docs/platform-ports.md` descreve a separação por plataforma.

## Escopo do port

Comece pelo Android TV em 16:9 com controle remoto. Reaproveite a interface e as regras do app. Implemente a integração Android para entrada, ciclo de vida, superfície gráfica, armazenamento e reprodução. Preserve foco, navegação, vidro líquido, capas horizontais quando o catálogo indicar e os ícones brancos no seletor. Use [Native-branco.png](Native-branco.png) como referência do seletor aprovado e [inicio-039.png](inicio-039.png) como referência da tela inicial.

Compare as duas versões com o mesmo catálogo e teste controle remoto, lista de 200 fontes, filtros, troca de fonte, elenco, perfis, reprodução, áudio e legendas. Valide HDR, Dolby Vision e Atmos em aparelhos compatíveis. Esta entrega contém código e documentação para iniciar o port. O APK ainda precisa ser implementado.

# Nuvio Native · passagem para Android TV

Use o [código da versão 0.4.6](https://github.com/gabrielsilvagabi07-bot/nuvio-Native/tree/source/0.4.6)
e confira o [guia de continuidade](../nuvio/HANDOFF.md) e o [diagnóstico](../diagnostico-native-0.4.md).
As capturas de 0.3.9 documentam o visual. O pacote webOS não é um APK.

Na comparação de funcionalidades, inclua o [fundo dinâmico](../nuvio/liquid-home/README.md),
o idioma por perfil, a busca progressiva de áudio externo, a retomada após avanço e as
opções de legendas. Para Android, valide os codecs no aparelho e trate instalação,
atualização e controles de áudio com as APIs da plataforma. A fonte opcional não acompanha o código.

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

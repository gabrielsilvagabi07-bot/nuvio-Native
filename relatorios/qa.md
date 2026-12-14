# QA da integração 0.3.9

## Verificações executadas

- **12 testes de importação passaram em um harness Rust isolado.** O harness compilou os arquivos de produção M3U/Xtream e XMLTV com as versões do lockfile da aplicação. Inclui cinco testes IPTV, cinco XMLTV, um teste de mutação determinística e um teste combinado com 1.000 canais e 10.000 programas. Foram consultados todos os canais, inclusive o último, e cada canal encontrou seus dez programas.
- **39 testes do mock Plex Live TV passaram**, incluindo sintonia, sessões, timeline e grupos de canais do mock.
- **10 testes do contrato do workflow de fuzz passaram.** O alvo `livetv_import` está registrado no runner, com três sementes, dicionário e gatilhos para alterações nos parsers. O teste de mutação rodou localmente. O libFuzzer instrumentado depende da execução em nightly no workflow.
- **`make check-nodef` passou** no snapshot de integração registrado em `/tmp/livetv-check-resume3`.

## Teste integrado de importação

O novo teste em `rust-modules/pmsshim/src/shim_livetv_import_tests.rs` usa HTTP de loopback, a cadeia real de importação e Redb. Ele confere coexistência de duas playlists, substituição por URL, preservação após erro e reabertura offline com programação XMLTV. O teste integrado passou no host, inclusive após reabrir o banco.

## Escopo de validação

O teste com 1.000 canais e 10.000 programas cobre parsing e indexação no host. FPS, memória em uso na TV, tempo de abertura com cache, vidro/sólido e reprodução física precisam de verificação com o build exato em webOS. O mock Plex cobre suas próprias rotas. O teste de importação é que exercita a nova integração M3U/XMLTV. A aceitação ainda depende dos fluxos pendentes de interface e fonte, incluindo sintonia TS, gerenciamento de listas Xtream pela UI e prévia real.

## Verificação da candidata
Passaram 113 testes de TV, 42 do painel de fontes, um de agrupamento de áudio e um de persistência das listas. O cenário fork-live-tv-tune abriu a TV, sintonizou o canal simulado, recebeu segmentos HLS e chegou ao player. O pacote com.nuvionative.app 0.3.9 contém ELF ARM EABI5. A verificação de empacotamento passou. A suíte completa e a comparação visual nos dois temas permanecem pendentes.

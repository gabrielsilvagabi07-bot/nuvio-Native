# Engine EPG

Implementado o parser de XMLTV UTF-8 em `rust-modules/data/src/epg.rs`, com testes em `rust-modules/data/src/epg/tests.rs`. O importador entrega horários em UTC, deduplica programas por canal, horário e título, resolve primeiro o identificador TVG, usa nomes apenas quando inequívocos e indexa a consulta por janela. Um programa em andamento aparece quando seu intervalo cruza o início da janela.

A leitura XML usa Quick XML e não abre DTDs externos. Documentos, número de registros, profundidade e campos têm limites de importação. A ausência de fuso significa UTC, conforme XMLTV. Fuso inválido, programa sem título, canal ou duração válida são ignorados. XML malformado e limites excedidos retornam erro.

Cinco testes em harness Rust isolado passaram, incluindo meia-noite, offsets, entidades, CDATA, janelas sobrepostas, deduplicação, ambiguidades e limites de entrada. Download, armazenamento persistente e adaptação ao guia são pontos de integração do aplicativo.

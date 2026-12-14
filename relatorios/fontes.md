# Fontes de reprodução

O painel nativo exibe a lista completa e as fontes por add-on com contagens. Os filtros de MP4, cache e áudio em português combinam entre si. As seleções de 4K e 1080p combinam como alternativas de resolução. A escolha mantém o índice original da fonte enviado pelo servidor local.

Os cartões do painel separam os dados técnicos, os metadados de áudio e tamanho e o nome do arquivo em linhas. Os modos de texto do add-on e modelo JSON preservam as quebras de linha. O painel usa as preferências de descrições coloridas e vidro fosco recebidas do servidor local. O modo sólido usa a base `#121316`. O menu de fontes dentro do player continua usando linhas compactas.

Arquivos principais incluem `screens/src/alt_sources.rs`, `appkit/src/source_list.rs`, `plex/src/plex/nuvio.rs` e os componentes compartilhados de menu, popover e tabela em `ui/src/`.

A navegação atual usa listas verticais e páginas por add-on. Abas e chips horizontais, equivalência visual com as capturas e desempenho em uma TV LG permanecem sem validação nesta frente.

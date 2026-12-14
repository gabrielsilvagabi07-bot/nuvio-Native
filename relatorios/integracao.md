# Integração Nuvio Native 0.3.9

Base local da compilação 0.3.9 sobre Rofocale11 1b00e806a, com as alterações parciais já presentes no checkout.

## Mapa

- TV em data/src/livetv.rs e data/src/stores/livetv.rs. O adaptador do app une o store à camada Plex. pmsshim/src/shim_livetv.rs já projeta canais de addons com sintonia HLS.
- A interface nativa em screens/src/livetv.rs usa os módulos browse, idents e filter_menu. Aproveitar o guia e o foco existentes.
- Fontes em appkit/src/more_menu/nuvio_streams.rs, com formatação em pmsshim/src/shim_source_format.rs. Ajustes em screens/src/settings_addons.rs. Persistência por conta no shim e ponte no app.
- Áudio externo em appkit/src/track_rows.rs e track_menu.rs. A troca chega ao playback pelo app.
- Materiais, foco e movimento em ui e gfx. A especificação colada define o contrato visual solicitado. O arquivo .impeccable/design.json está ausente no checkout inicial.

## Contratos de integração

- M3U/Xtream expõe registros normalizados com id, nome, número opcional, logo, grupo, identificadores TVG e URL. ID estável dentro da fonte. O adaptador faz I/O e entrega o resultado ao store. O formato Plex existente continua sendo o contrato de sintonia.
- XMLTV expõe programas com id do canal, título, descrição, categoria e início/fim UTC em segundos. O parser é puro. O adaptador mapeia pelo id TVG e adapta o resultado ao guia existente.
- Filtros de fontes trabalham com a identidade estável do stream, nunca com o índice da lista filtrada. Aplicar regex sobre os textos originais. Modo preferir ordena mantendo estável a ordem dentro de cada grupo.
- Áudio externo preserva a identidade da faixa e usa a mesma rotina de troca sincronizada. O agrupamento usa a identidade do addon disponível antes de renderizar.

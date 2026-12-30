# Diagnóstico do Nuvio Native 0.4

A lista acompanha a linha 0.4 desde a revisão do código 0.4.4. Os itens marcados já têm implementação na branch de áudio. A validação na TV e a distribuição são etapas próprias.

## Áudio e reprodução

- [x] Separar a conversão de DTS e TrueHD entre PCM estéreo e Dolby Digital 5.1 para faixas multicanal de 48 kHz.
- [x] Verificar os seis canais com o FFmpeg do projeto e testar a conversão para estéreo.
- [x] Incluir Áudio inteligente em Configurações → Add-ons → Áudio de outra fonte. O botão começa desligado e a escolha fica no perfil.
- [x] Priorizar o idioma do perfil. Com “Original”, usar o filtro de idioma externo. Com “Original” e “Todos”, manter a escolha manual.
- [x] Preservar a escolha interna se o arquivo já contiver o idioma. Usar a busca em segundo plano ao abrir o player e permitir uma única seleção externa por reprodução.
- [x] Descartar faixas incompatíveis, comentários identificados e versões com duração desconhecida ou diferença superior a dois segundos. Recusar diferença conhecida acima de 0,05 quadro por segundo.
- [x] Entre as candidatas, priorizar duração próxima, suporte nativo da TV, canais, formato e faixa padrão. Respeitar a troca manual e descartar resultados de outro episódio.
- [ ] Na TV, comparar filmes e episódios com áudio interno, apenas legendas, áudio externo, mudança de idioma, avanço e troca de episódio. Confirmar o sincronismo após a troca. Cortes diferentes podem ter durações semelhantes.
- [ ] Medir o custo do registro de áudio em listas grandes, indexar por mídia e faixa e limitar o crescimento do histórico.
- [ ] Investigar o menu de idiomas das legendas, a disponibilidade do controle de legendas e os trailers do YouTube.

### Como testar a seleção na LG

Em Áudio e legendas, escolha Português. Ative Áudio inteligente na seção Áudio de outra fonte dos Add-ons. Abra um episódio com dublagem interna e outro só com áudio original. No primeiro, confira se o áudio do próprio arquivo continua ativo. No segundo, deixe o player buscar uma faixa externa sem abrir o menu. A escolha ocorre ao concluir a busca ou na primeira verificação após cinco segundos, entre os resultados disponíveis. O vídeo continua tocando durante a busca. Se a escolha automática falhar, use o seletor manual. A seleção automática requer o player de reprodução direta com suporte a faixas externas.

Na verificação local, 12 testes passaram, incluindo seleção com amostras simuladas, persistência após reiniciar e encaixe do menu em 15 idiomas. A seleção usa as informações das faixas e da TV. O resultado audível depende também do equipamento conectado e da edição do vídeo.

## Interface, navegação e catálogo

- [ ] Suavizar a transição entre capas, inclusive com tecla segurada, reversão rápida e capa atrasada.
- [ ] Reutilizar as texturas de capas próximas e medir o tempo de quadro e as pausas no controle.
- [ ] Proteger a preferência exclusiva do Liquid Glass durante a sincronização dos add-ons.
- [ ] Harmonizar limites de imagem, pedir tamanhos menores e repetir falhas temporárias.
- [ ] Medir tempo até os detalhes, evitar consultas de episódios em filmes e deduplicar resultados da filmografia.
- [ ] Separar legendas de dublagem na classificação do seletor, revisar selos da variante, texto internacional e espaço dos ícones.

## Código e distribuição

- [ ] Corrigir o teste de TMDB com o campo de idioma ausente, atualizar os roteiros do seletor e revisar os seis alertas de automação.
- [ ] Repetir o teste de cancelamento com uma conexão controlada.
- [ ] Validar na LG e separar os canais de teste e atualização estável antes da distribuição.

---

# Evidências históricas da auditoria 0.4.4

Revisão de código no commit 1f7ab304d, simulação local, log histórico da TV e verificação do pacote. Dois agentes dividiram interface e otimização. Nenhum arquivo do aplicativo foi alterado. Caminhos relativos a rust-modules.

## Prioridade imediata — transição entre capas

A textura do fundo é sobrescrita no mesmo instante em que chega a paleta. O fundo de quatro cantos também salta para o destino por meio de `wash.jump`. O controle de opacidade do efeito acompanha a posição entre destaque e grade, e permanece constante ao navegar na mesma fileira. Na ausência de paleta, o código desativa a textura. Isso explica por que até navegar com as capas carregadas produz cortes. Ver `screens/src/home/mod.rs:574–590,714–718` e `ui/src/tex/liquid.rs:29–45`.

**Proposta para testar** — iniciar já no primeiro quadro uma mistura de aproximadamente 200 ms, com desaceleração no fim. Manter o fundo visível enquanto a próxima paleta carrega. Misturar as duas texturas pequenas antes de ampliar, sem capturar a tela toda. Se outra tecla chegar no meio, partir da composição visível, descartar o destino antigo e ignorar respostas atrasadas. Preservar o modo Liquid Glass exclusivo. O foco e a leitura do controle continuam independentes da animação.

**Critérios de aceitação** — testar A–B–A, seta segurada, troca de fileira e capa indisponível nos dois modos. Verificar se há flashes ou retorno a cores antigas, quanto demora o primeiro quadro alterado e se o tempo de quadro piorou no aparelho. A duração sugerida ainda precisa de validação.

## Evidências e limites

- IPK ARM 0.4.4 com soma de verificação, estrutura e sete binários aprovados. Oito dos 14 verificadores internos passaram.
- Simulador com a mesma lógica antes da mudança de versão de 0.4.3 para 0.4.4. Passaram 23 de 34 cenários na execução acelerada. O áudio passou isoladamente em velocidade normal. Outros sete passaram em cópia temporária com a posição do primeiro card corrigida, também em velocidade normal. Esses resultados não representam 31 aprovações no roteiro original.
- Permaneceram três cenários sem confirmação. O menu de legendas mostrou 16 opções sem “Outros idiomas” onde o teste esperava até quatro. O teste de logo parou ao procurar o controle de legendas. O trailer falhou na comunicação com YouTube. Não foi possível concluir que o logo ou a reprodução de trailers estão quebrados na TV.
- Áudio com dados simulados — primeira faixa observada em 1,52 s e 99 em 5,61 s. O cenário incluiu três expirações e uma resposta 503. Isso confirma entrega progressiva nesse cenário, sem prever o tempo dos provedores reais.
- Testes Rust de bibliotecas no host, excluindo módulos específicos de webOS e Tizen e o módulo Stremio bloqueado pela compilação dos testes. Na rodada principal, 17.605 passaram, 50 falharam e 137 foram ignorados. Sem o proxy do ambiente, 49 das 50 falhas passaram nos retestes. O caso de cancelamento durante conexão recebeu erro imediato de transporte antes de poder cancelar. Repetir com destino de teste controlado que mantenha a conexão pendente. Ver `net/src/curlio.rs:4858`.

## 1. Capas e detalhes

- **Limites incompatíveis.** O serviço de imagens admite 12 MiB e encerra a busca ao reconhecer um formato. O cliente aceita 8 MiB e considera o excesso definitivo. Uma imagem válida entre esses limites pode ficar em branco mesmo com alternativa. O limite de gravação em disco é outro, 4 MiB. Pedir uma variante menor antes de transferir o original e testar respostas de 4, 8 e 12 MiB. Ver `pmsshim/src/shim_pms.rs:15802–15833`, `plex/src/http.rs:187`, `plex/src/plex/client.rs:905`, `src/app/adapters/poster.rs:426–430`, `os/src/imgcache.rs:25`.
- **Falhas temporárias.** Se a primeira imagem responde 404 e a seguinte expira sem resposta, a rotina pode preservar o 404 definitivo. Tratar como temporário quando alguma alternativa falhou por indisponibilidade. Ver a mesma rotina de imagens.
- **Detalhes.** Em três consultas do mesmo título no log anterior, o tempo total foi 63, 1.374 e 173 ms. Na mais lenta, os metadados levaram 1.356 ms. Instrumentar provedor, fila e cache separadamente. O fluxo completo também inicia consultas de temporadas e episódios antes de saber se é filme. Evitá-las para filmes conhecidos e medir o tempo até a primeira ficha útil. Não há prova de que essas consultas causaram o atraso do log. Ver `data/src/metadata.rs:4354–4364,4418–4424`.
- **Elenco.** Sem créditos do TMDB, a alternativa verifica até 16 resultados brutos da busca, com orçamento de 6 s checado entre consultas. Repetições podem gastar a cota. Deduplicar antes do limite e distinguir indisponibilidade de filmografia vazia. Ver `pmsshim/src/shim_pms.rs:11128–11203`.

## 2. Interface e controle

- **Idioma.** O texto “Legendas PT-BR” satisfaz a regra de dublagem mesmo com áudio EN. Já o filtro de português só consulta os idiomas estruturados. Usar um classificador comum que separe faixas, legendas e indícios textuais. Testar PT-BR, POB, PT-PT, EN com legendas e áudio desconhecido. Ver `screens/src/alt_sources/native.rs:3–37` e `appkit/src/source_list.rs:795–801`.
- **Fonte selecionada.** Ao trocar a variante no mesmo card, o selo “Melhor opção” é reaproveitado. Vinculá-lo à variante recomendada. O corte Unicode também remove scripts inteiros de nomes de arquivos, e a linha de selos pode omitir informações sem aviso. Preservar caracteres suportados e indicar excedentes. Ver `screens/src/alt_sources.rs:662–672`, `screens/src/alt_sources/native.rs:59–65` e `ui/src/table.rs:4254–4281`.
- **Fundo.** A mudança imediata depende da capa já disponível. Sem ela, o efeito some e a cor provisória pode esperar 200 ms. Ao voltar a um título, o código recalcula 14.400 pixels e reenvia a textura. Testar uma pequena cache de vizinhos e comparar o percentil 95 de duração de quadro, memória e atraso do foco na TV. Ver `screens/src/home/mod.rs:407,574–590` e `ui/src/tex/liquid.rs:29–45`.
- **Preferência de vidro.** Existe uma sequência possível em que a atualização dos add-ons lê o valor antigo e invalida a gravação pendente. Separar a atualização de catálogos da troca de perfil. Testar alternância durante sincronização e reinício. Ver `src/app/nuvio_addons.rs:140–146,177–190` e `src/app/nuvio.rs:605`.

## 3. Player, distribuição e manutenção

- **Áudio externo.** A busca automática usa até três consultas simultâneas e chega a quatro com o menu aberto. O registro de faixas percorre uma fila sob trava para cada faixa e só remove acima de 512 se encontrar outra mídia. Medir o custo em listas grandes, indexar por mídia, URL e faixa e liberar ao trocar de item. Não inferir travamento só pela complexidade. Ver `pmsshim/src/shim_pms.rs:8675–8710` e `base/src/local_server.rs:82–101`.
- **Distribuição.** A consulta ao manifesto webos-updates apontou 0.3.9. A 0.4.4 está em canal manual de teste. Definir um canal separado para testes e validar versão, integridade e instalação na TV antes de promover.
- **Automação.** A inicialização do cliente TMDB em `stremio/src/addons_tmdb.rs:1003` não informa language. A suíte de bibliotecas para no compilador se incluir esse módulo. Os testes do seletor devem localizar a primeira fonte por função em vez da posição fixa. O roteiro de teste deve rejeitar explicitamente comandos recusados.
- **Verificações internas.** Seis verificadores apontaram pendências de camadas, indicador de carregamento, inventário de requisições, limites de listas, User-Agent e máquina de autenticação. Parte requer revisão das regras. Por exemplo, o verificador de camadas atribui live_preview_active ao app apesar de ser definido em base/src/lib.rs. Não interpretar os alertas como seis defeitos de execução.
- **TV física.** O log histórico registrou quatro pausas de 406 a 902 ms sem identificar a rotina. Repetir com marcações por etapa na 0.4.4. Medir partida fria e quente, navegação rápida, abertura de detalhes, primeiro áudio externo, sincronismo depois de avançar e troca de episódio. Separar testes com cache vazio e cheio.

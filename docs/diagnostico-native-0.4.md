# Diagnóstico do Nuvio Native 0.4

A versão de teste deste fork é **0.4.6**. Veja o [guia de continuidade](nuvio/HANDOFF.md)
para localizar o código, o pacote, os módulos e os registros históricos.
Uma marca de implementação indica que o código existe. A validação em TV é separada.

## 0.4.6 · o que falta verificar

| Prioridade | Pendência | Como concluir |
| --- | --- | --- |
| Alta | Abertura de fontes na LG | Repetir o mesmo filme e episódio com áudio inteligente desligado e ligado. Separar erro ao abrir (`media_source`) de interrupção após iniciar (`playback_interrupted`). Registrar horário, perfil de vídeo, codec e status HTTP sem URL privada. |
| Alta | Troca e sincronização de áudio | Testar idioma interno preferido, arquivo sem dublagem, seleção manual, retomada no meio, avanço e próximo episódio. Simular fonte auxiliar indisponível. Conferir áudio e vídeo após a troca e se o carregamento termina. |
| Alta | Compatibilidade Dolby Vision | Em TV sem suporte a P5 sem base compatível, testar escolha explícita com mensagem e seleção automática com alternativa compatível. Para filme com duração conhecida, conferir diferença máxima de dois segundos. Repetir com P8 com base HDR10. |
| Média | Imagens e fluidez | Medir cache frio e quente, primeira capa, abertura de detalhes, inversão rápida do foco e transição da paleta com Liquid Glass ligado e desligado. |
| Média | Legendas e trailers | Confirmar o controle de legendas no player, a memória de faixa na troca de episódio e o trailer com rede disponível. |
| Distribuição | Canal de atualização | Na conferência desta versão, os dois arquivos de `webos-updates` indicavam 0.3.9. A 0.4.6 está em teste manual. Validar antes de promover. |

### Evidência da versão

- O pacote ARM passou nas verificações de empacotamento, incluindo os sete arquivos ELF.
  O download foi comparado com o IPK local. O teste físico na LG segue pendente.
- Na rodada de host usada para a entrega, `plx_media` teve 2.853 testes aprovados e 111 ignorados,
  `plx_play_feed` teve 498 aprovados e `plx_pmsshim` teve 642 aprovados e quatro ignorados.
  Total de 3.993 aprovados, 115 ignorados e zero falhas nesses módulos.
- A checagem geral não passou. Os resultados abaixo são alertas reproduzidos na análise
  estática. Eles não demonstram por si só falhas de som, autenticação ou animação na TV.

### Verificações que ainda falham

Execute na raiz. Resolva as causas e repita `make check` antes de declarar a suíte aprovada.

| Comando | Resultado observado |
| --- | --- |
| `bash ci/check-deps.sh` | Três regras falharam. Operações matemáticas em `ui/src/tex/liquid.rs` e na geração de sinais de teste de `play-feed/src/ff_donor_sync.rs`, acesso a arquivos em `screens/src/livetv.rs` e caminhos diferentes de teste e produção em `favorite_request` e `update`. |
| `python3 ci/check-module-layers.py` | Quatro referências apontadas em `decision.rs`, `feed_pump.rs`, `shim_livetv_import_tests.rs` e `livetv.rs`. Conferir a origem de cada símbolo antes de mudar dependências. |
| `python3 ci/check-user-agent.py` | Dois usos de User-Agent próprio em `net/src/curlio.rs` e `pmsshim/src/shim_media.rs`. Conferir requisitos dos provedores antes de unificar. |
| `python3 ci/check-machine-shape.py` | O verificador não comprovou os limites de leitura e alteração da máquina de sessão em `session/src/auth/owner.rs`. |

### Código publicado e empacotamento

- O ZIP de `source/0.4.6` contém os 3.658 arquivos rastreados da árvore principal.
  A comparação de conteúdo com o Git não encontrou divergências. O submódulo externo
  `store/` é uma referência separada.
- A nova execução de `make check` parou após cinco falhas em testes das regras de
  dependência. A etapa de testes Rust foi interrompida. Não somar essa execução aos
  resultados focados da entrega.
- Em uma cópia limpa de `source/0.4.6`, `python3 ci/test_source_bundle.py -k packaged_and_tracked`
  passou. Na árvore com a fonte pessoal, esse teste acusa o arquivo local fora do Git.
- Em cópia limpa, `python3 ci/test_shipped_faces.py -k every_packager` sinalizou Arimo.
  O teste procura nomes literais no bloco `expected`, enquanto `ci/check-package.py`
  monta os nomes a partir de `SUBTITLE_FONTS`. Revisar o teste para conferir a lista
  calculada. A inspeção do IPK baixado com `dpkg-deb -c` confirmou tanto Arimo Bold
  quanto Netflix Sans Medium. Manter a fonte opcional fora do código.

### Correções implementadas na 0.4.6

- [x] Detectar a incompatibilidade de Dolby Vision P5 antes de tentar uma conversão de vídeo ausente no servidor local.
- [x] Continuar a busca se a janela de cinco segundos terminar sem candidato compatível e ainda houver trabalho dentro dos limites. Liberar a fila ao escolher uma faixa.
- [x] Na retomada, preferir o índice de vídeo da fonte auxiliar. Em falha de abertura, tentar áudio interno com codec compatível.
- [x] Permitir [Netflix Sans Medium](fonte-opcional.md) em builds pessoais. A fonte não faz parte do código versionado.

## Lista funcional da linha 0.4

## Áudio e reprodução

- [x] Separar a conversão de DTS e TrueHD entre PCM estéreo e Dolby Digital 5.1 para faixas multicanal de 48 kHz.
- [x] Verificar os seis canais com o FFmpeg do projeto e testar a conversão para estéreo.
- [x] Incluir Áudio inteligente em Configurações → Add-ons → Áudio de outra fonte. O botão começa desligado e a escolha fica no perfil.
- [x] Priorizar o idioma do perfil. Com “Original”, usar o filtro de idioma externo. Com “Original” e “Todos”, manter a escolha manual.
- [x] Preservar a escolha interna se o arquivo já contiver o idioma. Usar a busca em segundo plano ao abrir o player e permitir uma única seleção externa por reprodução.
- [x] Descartar faixas incompatíveis, comentários identificados e versões com duração desconhecida ou diferença superior a dois segundos. Recusar diferença conhecida acima de 0,05 quadro por segundo.
- [x] Entre as candidatas, priorizar duração próxima, suporte nativo da TV, canais, formato e faixa padrão. Respeitar a troca manual e descartar resultados de outro episódio.
- [ ] Na TV, comparar filmes e episódios com áudio interno, apenas legendas, áudio externo, mudança de idioma, avanço e troca de episódio. Confirmar o sincronismo após a troca. Cortes diferentes podem ter durações semelhantes.
- [x] Indexar faixas por mídia, URL e faixa, com até 512 registros. No computador de compilação, a mediana de 20 rodadas de 102.400 registros repetidos de 512 faixas caiu de 40,5 para 12,8 ms. O teste mede apenas o registro em memória, sem rede, decodificação ou TV.
- [x] Restaurar o submenu de outros idiomas. A adaptação local descartava o agrupamento e colocava todas as faixas na raiz.
- [ ] Conferir a disponibilidade do controle de legendas no HUD e validar trailers com acesso ao YouTube.

### Como testar a seleção na LG

Em Áudio e legendas, escolha Português. Ative Áudio inteligente na seção Áudio de outra fonte dos Add-ons. Abra um episódio com dublagem interna e outro só com áudio original. No primeiro, confira se o áudio do próprio arquivo continua ativo. No segundo, deixe o player buscar uma faixa externa sem abrir o menu. A escolha pode ocorrer ao concluir a busca ou após cinco segundos se houver uma faixa compatível. Sem candidata, a busca pode continuar até atingir os limites ou esgotar as fontes. O vídeo continua tocando durante a busca. Se a escolha automática falhar, use o seletor manual. A seleção automática requer o player de reprodução direta com suporte a faixas externas.

Na verificação local, 12 testes passaram, incluindo seleção com amostras simuladas, persistência após reiniciar e encaixe do menu em 15 idiomas. A seleção usa as informações das faixas e da TV. O resultado audível depende também do equipamento conectado e da edição do vídeo.

## Interface, navegação e catálogo

- [x] Misturar as cores por 200 ms a partir do quadro visível, inclusive com inversão de foco. Manter a última paleta durante o carregamento.
- [x] Guardar os quatro últimos fundos calculados.
- [ ] Medir quadros, pausas, tempo até os detalhes e carregamento de imagens na TV.
- [x] Proteger a preferência exclusiva do Liquid Glass contra atualização do catálogo durante a gravação.
- [x] Harmonizar o limite de 8 MiB e preservar falhas temporárias ao tentar outras imagens.
- [ ] Avaliar tamanhos menores por provedor sem quebrar URLs assinadas.
- [x] Evitar consultas de episódios em filmes e deduplicar candidatos da filmografia antes do limite de busca.
- [x] Diferenciar legendas e áudio em português, preservar texto internacional e indicar a quantidade de selos excedentes.

## Código e distribuição

- [x] Corrigir inicialização do teste TMDB, identificar a primeira fonte pela ação e reprovar comandos de acessibilidade recusados.
- [x] Atualizar inventários de requisições e limites de listas e documentar o estado de carregamento do seletor.
- [ ] Revisar três alertas restantes sobre dependências entre módulos, User-Agent dos provedores e máquina de autenticação.
- [x] Testar cancelamento com uma conexão TLS local controlada, sem depender de rotas externas.
- [ ] Validar na LG e separar os canais de teste e atualização estável antes da distribuição.

---

## Validação da versão de teste 0.4.5

- O pacote ARM passou nas verificações de estrutura, SHA-256 e sete executáveis ou bibliotecas ELF. A promoção automática continua desativada.
- Na execução ampla de bibliotecas no computador, 17.764 testes passaram, cinco falharam e 139 foram ignorados. Quatro dos cinco passaram após corrigir as expectativas de navegação e transição, isolar o teste de dados e retirar o proxy do teste local. O teste de memória de faixas entre episódios passou uma vez isolado, mas voltou a falhar. O servidor simulado recebeu nove das onze requisições previstas. Verificar a mudança de episódio com áudio e legenda escolhidos manualmente na LG.
- Dez de onze cenários do seletor passaram no simulador, incluindo áudio externo em série, retomada, idiomas das legendas e elenco. No cenário do logotipo, a captura do controle de legendas foi inconsistente. Em ensaio separado, o trailer não iniciou após falhas de conexão ao YouTube.
- Dos seis verificadores internos revistos, três passaram e três permanecem em aberto. Não há medição em TV física nesta rodada.

# Evidências históricas da auditoria 0.4.4

Revisão de código no commit 1f7ab304d, simulação local, log histórico da TV e verificação do pacote. Dois agentes dividiram interface e otimização. Nenhum arquivo do aplicativo foi alterado. Caminhos relativos a rust-modules.

## Histórico da 0.4.4 — transição entre capas

A textura do fundo é sobrescrita no mesmo instante em que chega a paleta. O fundo de quatro cantos também salta para o destino por meio de `wash.jump`. O controle de opacidade do efeito acompanha a posição entre destaque e grade, e permanece constante ao navegar na mesma fileira. Na ausência de paleta, o código desativa a textura. Isso explica por que até navegar com as capas carregadas produz cortes. Ver `screens/src/home/mod.rs:574–590,714–718` e `ui/src/tex/liquid.rs:29–45`.

**Proposta para testar** — iniciar já no primeiro quadro uma mistura de aproximadamente 200 ms, com desaceleração no fim. Manter o fundo visível enquanto a próxima paleta carrega. Misturar as duas texturas pequenas antes de ampliar, sem capturar a tela toda. Se outra tecla chegar no meio, partir da composição visível, descartar o destino antigo e ignorar respostas atrasadas. Preservar o modo Liquid Glass exclusivo. O foco e a leitura do controle continuam independentes da animação.

**Critérios de aceitação** — testar A–B–A, seta segurada, troca de fileira e capa indisponível nos dois modos. Verificar se há flashes ou retorno a cores antigas, quanto demora o primeiro quadro alterado e se o tempo de quadro piorou no aparelho. A duração sugerida ainda precisa de validação.

## Evidências e limites da revisão anterior

- IPK ARM 0.4.4 com soma de verificação, estrutura e sete binários aprovados. Oito dos 14 verificadores internos passaram.
- Simulador com a mesma lógica antes da mudança de versão de 0.4.3 para 0.4.4. Passaram 23 de 34 cenários na execução acelerada. O áudio passou isoladamente em velocidade normal. Outros sete passaram em cópia temporária com a posição do primeiro card corrigida, também em velocidade normal. Esses resultados não representam 31 aprovações no roteiro original.
- Permaneceram três cenários sem confirmação. O menu de legendas mostrou 16 opções sem “Outros idiomas” onde o teste esperava até quatro. O teste de logo parou ao procurar o controle de legendas. O trailer falhou na comunicação com YouTube. Não foi possível concluir que o logo ou a reprodução de trailers estão quebrados na TV.
- Áudio com dados simulados — primeira faixa observada em 1,52 s e 99 em 5,61 s. O cenário incluiu três expirações e uma resposta 503. Isso confirma entrega progressiva nesse cenário, sem prever o tempo dos provedores reais.
- Testes Rust de bibliotecas no host, excluindo módulos específicos de webOS e Tizen e o módulo Stremio bloqueado pela compilação dos testes. Na rodada principal, 17.605 passaram, 50 falharam e 137 foram ignorados. Sem o proxy do ambiente, 49 das 50 falhas passaram nos retestes. O caso de cancelamento durante conexão recebeu erro imediato de transporte antes de poder cancelar. Repetir com destino de teste controlado que mantenha a conexão pendente. Ver `net/src/curlio.rs:4858`.

### 1. Capas e detalhes

- **Limites incompatíveis.** O serviço de imagens admite 12 MiB e encerra a busca ao reconhecer um formato. O cliente aceita 8 MiB e considera o excesso definitivo. Uma imagem válida entre esses limites pode ficar em branco mesmo com alternativa. O limite de gravação em disco é outro, 4 MiB. Pedir uma variante menor antes de transferir o original e testar respostas de 4, 8 e 12 MiB. Ver `pmsshim/src/shim_pms.rs:15802–15833`, `plex/src/http.rs:187`, `plex/src/plex/client.rs:905`, `src/app/adapters/poster.rs:426–430`, `os/src/imgcache.rs:25`.
- **Falhas temporárias.** Se a primeira imagem responde 404 e a seguinte expira sem resposta, a rotina pode preservar o 404 definitivo. Tratar como temporário quando alguma alternativa falhou por indisponibilidade. Ver a mesma rotina de imagens.
- **Detalhes.** Em três consultas do mesmo título no log anterior, o tempo total foi 63, 1.374 e 173 ms. Na mais lenta, os metadados levaram 1.356 ms. Instrumentar provedor, fila e cache separadamente. O fluxo completo também inicia consultas de temporadas e episódios antes de saber se é filme. Evitá-las para filmes conhecidos e medir o tempo até a primeira ficha útil. Não há prova de que essas consultas causaram o atraso do log. Ver `data/src/metadata.rs:4354–4364,4418–4424`.
- **Elenco.** Sem créditos do TMDB, a alternativa verifica até 16 resultados brutos da busca, com orçamento de 6 s checado entre consultas. Repetições podem gastar a cota. Deduplicar antes do limite e distinguir indisponibilidade de filmografia vazia. Ver `pmsshim/src/shim_pms.rs:11128–11203`.

### 2. Interface e controle

- **Idioma.** O texto “Legendas PT-BR” satisfaz a regra de dublagem mesmo com áudio EN. Já o filtro de português só consulta os idiomas estruturados. Usar um classificador comum que separe faixas, legendas e indícios textuais. Testar PT-BR, POB, PT-PT, EN com legendas e áudio desconhecido. Ver `screens/src/alt_sources/native.rs:3–37` e `appkit/src/source_list.rs:795–801`.
- **Fonte selecionada.** Ao trocar a variante no mesmo card, o selo “Melhor opção” é reaproveitado. Vinculá-lo à variante recomendada. O corte Unicode também remove scripts inteiros de nomes de arquivos, e a linha de selos pode omitir informações sem aviso. Preservar caracteres suportados e indicar excedentes. Ver `screens/src/alt_sources.rs:662–672`, `screens/src/alt_sources/native.rs:59–65` e `ui/src/table.rs:4254–4281`.
- **Fundo.** A mudança imediata depende da capa já disponível. Sem ela, o efeito some e a cor provisória pode esperar 200 ms. Ao voltar a um título, o código recalcula 14.400 pixels e reenvia a textura. Testar uma pequena cache de vizinhos e comparar o percentil 95 de duração de quadro, memória e atraso do foco na TV. Ver `screens/src/home/mod.rs:407,574–590` e `ui/src/tex/liquid.rs:29–45`.
- **Preferência de vidro.** Existe uma sequência possível em que a atualização dos add-ons lê o valor antigo e invalida a gravação pendente. Separar a atualização de catálogos da troca de perfil. Testar alternância durante sincronização e reinício. Ver `src/app/nuvio_addons.rs:140–146,177–190` e `src/app/nuvio.rs:605`.

### 3. Player, distribuição e manutenção

- **Áudio externo.** A busca automática usa até três consultas simultâneas e chega a quatro com o menu aberto. O registro de faixas percorre uma fila sob trava para cada faixa e só remove acima de 512 se encontrar outra mídia. Medir o custo em listas grandes, indexar por mídia, URL e faixa e liberar ao trocar de item. Não inferir travamento só pela complexidade. Ver `pmsshim/src/shim_pms.rs:8675–8710` e `base/src/local_server.rs:82–101`.
- **Distribuição.** A consulta ao manifesto webos-updates apontou 0.3.9. A 0.4.4 está em canal manual de teste. Definir um canal separado para testes e validar versão, integridade e instalação na TV antes de promover.
- **Automação.** A inicialização do cliente TMDB em `stremio/src/addons_tmdb.rs:1003` não informa language. A suíte de bibliotecas para no compilador se incluir esse módulo. Os testes do seletor devem localizar a primeira fonte por função em vez da posição fixa. O roteiro de teste deve rejeitar explicitamente comandos recusados.
- **Verificações internas.** Seis verificadores apontaram pendências de camadas, indicador de carregamento, inventário de requisições, limites de listas, User-Agent e máquina de autenticação. Parte requer revisão das regras. Por exemplo, o verificador de camadas atribui live_preview_active ao app apesar de ser definido em base/src/lib.rs. Não interpretar os alertas como seis defeitos de execução.
- **TV física.** O log histórico registrou quatro pausas de 406 a 902 ms sem identificar a rotina. Repetir com marcações por etapa na 0.4.4. Medir partida fria e quente, navegação rápida, abertura de detalhes, primeiro áudio externo, sincronismo depois de avançar e troca de episódio. Separar testes com cache vazio e cheio.

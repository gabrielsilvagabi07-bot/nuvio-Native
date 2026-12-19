# Início, elenco e fontes

Integração local da 0.3.9 com Rofocale11/nuvio-native até 8882fd83. As notas oficiais de [0.1.5](../docs/nuvio/release-notes/v0.1.5.md), [0.1.6](../docs/nuvio/release-notes/v0.1.6.md) e [0.1.7](../docs/nuvio/release-notes/v0.1.7.md) descrevem as mudanças, incluindo cache, reprodução, trailers, legendas e Minha Lista. O fork preserva sua versão e as preferências locais. A preferência por capas originais no Início tem prioridade sobre o pôster vertical padrão do upstream.

## Diagnóstico do log fornecido

- 2.699 das 2.919 linhas repetiam uma consulta de prévia em repouso. A atualização oficial usa uma consulta silenciosa no ciclo da música de tema. O descarte real continua registrado.
- Seis aberturas de detalhes levaram de 27 a 3.026 ms. Quatro gastaram mais de 2,6 s na etapa de metadados. Os tempos individuais das fotos não foram registrados.
- O cache de imagens ocupava 134.152.039 dos 134.217.728 bytes. O armazenamento de metadados descartou 176 linhas de cache. Esses dados não provam que faltou memória.
- Houve dois tempos esgotados no SkipDB, um no IntroDB e uma recusa HTTP 404 do canal de notificações, suspenso na sessão. Não há indicação de que o 404 fosse de uma imagem.
- Na TV antes das alterações, a mediana das 39 amostras do Início foi de 48 fps. Na Minha Lista foram 46 fps em nove amostras. Os números do simulador com renderização por software não são diretamente comparáveis.

## Verificação manual

Abrir um catálogo com capas horizontais e avançar além do primeiro lote. Conferir as capas, o foco, os títulos e o retorno de Detalhes. Em Fontes, usar esquerda e direita na primeira linha para trocar de add-on e na segunda para escolher um filtro. OK alterna o filtro. Descer para testar a seleção da fonte pelo índice original.

O perfil usa os dados estruturados do add-on quando disponíveis. Se ele enviar só nomes, a foto e a biografia continuam dependendo do TMDB configurado. O teste local não contém credenciais reais. Os emojis usam os glifos de Noto Color Emoji para caracteres individuais. Sequências compostas e bandeiras não têm cobertura integral.

## Resultados locais

- Verificação sem recursos padrão do webOS aprovada e simulador desktop compilado.
- 610 testes do plx_pmsshim aprovados e 4 ignorados. Mais 308 de Início e fontes e 61 de elenco e perfis aprovados.
- Simulador com add-on local, uma fileira de provedores, uma de filtros e oito cartões. Passou a verificação de dez elementos. Os rótulos longos usam reticências. As imagens da massa de teste têm padrões sintéticos.
- O cenário de 41 fileiras com 300 filmes, sem compilação concorrente e com renderização por software, teve mediana de 44 fps e mínimo de 11 fps. A cadência do ciclo teve mediana de 44 e mínimo robusto de 14 para uma meta de 50. O cenário falhou. Não há validação no hardware LG nem novo instalador.

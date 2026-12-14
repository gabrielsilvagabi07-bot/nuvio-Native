# Listas IPTV

Implementei o parser puro em `rust-modules/data/src/livetv/iptv.rs`, sem dependências novas. O contrato devolve canais normalizados, uma URL EPG opcional e a contagem de registros que foram ignorados.

- M3U aceita BOM, CRLF, atributos com vírgula entre aspas, títulos Unicode, URL relativa, HLS e TS. Ignora entradas incompletas e deduplica pela URL resultante.
- Xtream normaliza streams e categorias, monta os endpoints para o adaptador, codifica as credenciais e distingue rejeição de autenticação de resposta inválida. Deduplica pelo ID do stream.
- Limites de entrada e de quantidade interrompem listas grandes demais com um erro tipado. URLs aceitas usam HTTP ou HTTPS.

Os cinco testes unitários passaram em uma compilação isolada com as versões de serde e serde_json do lockfile do projeto.

A persistência, o download e a sintonia dependem da integração do adaptador com o store existente. A URL de reprodução e a URL XMLTV podem incluir credenciais e devem passar pelos mesmos cuidados de registro e armazenamento de credenciais do aplicativo.

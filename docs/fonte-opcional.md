# Netflix Sans Medium para legendas no webOS

Para incluir essa opção em uma compilação pessoal pelo Makefile, coloque uma cópia autorizada do arquivo OpenType em `pkg/subfont-netflix-medium.otf` antes de compilar. Use a família interna Netflix Sans Med, peso 500. O arquivo fica fora do Git. A licença OFL da Arimo não se aplica a ele.

O Makefile detecta a fonte e o empacotador verifica a família. Ao executar testes diretamente com Cargo, defina `NUVIO_NETFLIX_FONT=pkg/subfont-netflix-medium.otf` se o arquivo estiver presente. Sem a fonte, a lista continua com Inter, LG Display e Arimo.

Em **Estilo das legendas → Tipo de letra**, a linha compacta mostra **Netflix Sans**. O menu do player mostra **Netflix Sans Medium**. Inter continua sendo a opção inicial. Legendas em imagem ou com estilo próprio não seguem necessariamente a troca.

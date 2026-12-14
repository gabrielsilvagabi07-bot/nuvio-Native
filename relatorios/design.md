# Design e Impeccable

## Contrato

O checkout inicial tinha o índice visual `docs/DESIGN.md`. Reconstruí o sidecar de esquema 2 a partir da seção 6 da especificação. A estrutura JSON foi definida neste trabalho porque o arquivo original e um esquema de validação local estavam ausentes. As cores, estados, raios e condições de material vêm da especificação. A direção é Cinema contemporâneo. Os fluxos seguem o modo Operate, com texto e foco legíveis do sofá.

O launcher Impeccable está indisponível no checkout. A revisão usa o contrato escrito, os componentes nativos e as imagens entregues. O parser JSON confirmou a sintaxe do contrato. A conformidade com um schema do launcher segue sem validação.

## Primitivas nativas

| Papel | Primitiva atual | Diferença a verificar na implementação |
|---|---|---|
| Tipografia | `plx_ui::theme::size`, `ui::label::Label`, `ui::text_view::TextView` | Manter CAPTION 24 para conteúdo comum e usar métricas reais para texto localizado |
| Acento e tinta | `plx_ui::theme::ACCENT` e `ACCENT_INK` | Os tokens atuais são constantes. Os ajustes dinâmicos `ajustes_acento()` do contrato ainda precisam de equivalência nativa |
| Ilha e vidro | `ui::popover_glass`, `ui::frame::glass` e `gfx::GlassFace` | A face padrão já traz uma borda de 1 px. As superfícies novas pedem face sem borda, fallback sólido e uma sombra curta |
| Dither | `rust-modules/gfx/src/shaders/dither.glsl` e `plx_dither` | Este é o ponto nativo para gradientes. A referência `nv_dither` e o caminho Bayer nível 1 não foram encontrados |
| Cartões de TV | `plx_ui::cards::Shelf`, `RowStyle::CHANNEL`, `RowStyle::PROGRAMME` | Usar o foco e a virtualização existentes. O card neutro pedido tem raio 20–22 e muda a superfície ao receber foco |
| Abas e chips | `plx_ui::widgets::TabStrip` e `ui::menu` | Os controles ativos usam preenchimento de acento. O foco do card da mesma tela usa superfície neutra |
| Ajustes e áudio | `plx_ui::form`, `FormSection`, `FormTable`, `appkit::track_rows` | Manter labels e controles, trocar a divisão das seções sem perder a faixa ativa ou o retorno do foco |
| Movimento | `plx_ui::panel_motion` e máquina de foco | O modo reduzido precisa propagar a seleção completa com transições desativadas |

## Comparação das referências

- **TV ao vivo.** A imagem da TV define a navegação dentro do app. O ícone fica entre Filmes e Séries. A imagem desktop mostra a mesma divisão entre canais e prévia e serve de referência de composição para a tela nativa. Nenhuma das imagens mostra a grade selecionada. O guia temporal existente fornece a geometria inicial desse modo.
- **Fontes.** As fotos mostram título e duração acima das abas. Os filtros rápidos ficam numa fileira própria. As descrições longas precisam truncar no cartão e manter o nome do arquivo à vista quando houver espaço. O contrato define selos brancos, inclusive quando a descrição de um addon contém ícones coloridos.
- **Ajustes de fontes.** A referência posiciona os controles no campo de formulário com o título à esquerda. Importar, editar, salvar e escolher o modo têm focos distintos. Preferir texto localizado e retorno visual de erro após validação.
- **Áudio externo.** A referência distingue áudio original, faixas comuns e grupos externos. Cada grupo tem título discreto, descrição da qualidade e indicação de estéreo quando aplicável. O indicador de cache deve seguir os dados da faixa.

## Revisão final pendente

Capturar a tela de TV nos três modos, o seletor com filtros ativos, os ajustes com um erro de regex e o áudio com dois provedores. Comparar as capturas em vidro e sólido. Validar o acento por controle remoto, a leitura em focos consecutivos e o movimento reduzido. Confirmar áudio mudo e foco estável na prévia em uma TV física. As imagens fornecidas estabeleceram a direção e os estados de referência. A auditoria visual em execução ainda depende das telas integradas.

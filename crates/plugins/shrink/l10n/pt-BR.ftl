# Catálogo de português (Brasil) de shrink, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
shrink_already = { $copy } já era uma cópia menor de { $file }

# draft
shrink_already_there = { $name } já está lá

# draft
shrink_as_small = { $name } já é o menor possível: nenhuma cópia foi feita

# draft
shrink_at_most = No máximo

# draft
shrink_at_most_placeholder = Sem limite, ou um tamanho: 2 MB, 500 KB

# draft
shrink_at_most_refused = No máximo: { $why }

# draft
shrink_both = { $pixels ->
        [one] Imagens do PDF com no máximo { $dpi } dpi; fotos { $pixels } pixel de largura
       *[other] Imagens do PDF com no máximo { $dpi } dpi; fotos { $pixels } pixels de largura
    }

# draft
shrink_cancelled = A criação da cópia foi cancelada

# draft
shrink_clash_cancelled = Cancelado: nada foi reduzido

# draft
shrink_closing = O Skwir está fechando

# draft
shrink_dialog_accept = { $count ->
        [1] Criar cópia
       *[other] Criar cópias
    }

# draft
shrink_dialog_intro = { $count ->
        [1] Uma cópia menor é feita ao lado dele; o arquivo fica como está.
       *[other] Uma cópia menor é feita ao lado de cada arquivo; os arquivos ficam como estão.
    }

# draft
shrink_dialog_title = { $count ->
        [1] Reduzir tamanho de { $name }
       *[other] Reduzir tamanho de { $count } arquivos
    }

# draft
shrink_gray = Em cinza

# draft
shrink_gray_help = Em tons de cinza

# draft
shrink_gray_help_pdfs = Fotos, e as imagens de um PDF, em tons de cinza

# draft
shrink_in_place_only = { $name } só aceita cópias gravadas no lugar: nenhuma cópia menor é feita lá

# draft
shrink_lossless = Sem perdas

# draft
shrink_lossless_at_most = A qualidade `lossless` não recodifica nada, então não consegue manter uma cópia abaixo de um tamanho: use `at_most` com a qualidade `print`, `screen` ou `small`

# draft
shrink_lossless_jpeg = Sem perdas deixa um JPEG como está: escolha Imprimir, Tela ou Pequeno, ou remova sua localização e os detalhes da câmera

# draft
shrink_made = fez { $copy }, uma cópia menor de { $file }

# draft
shrink_make = fazer { $copy }, uma cópia menor de { $file }

# draft
shrink_make_verb = Criar cópia menor

# draft
shrink_no_folder = O arquivo não está em nenhuma pasta

# draft
shrink_no_size = { $typed } não é um tamanho

# draft
shrink_no_unit = { $unit } não é uma unidade: escreva KB ou MB

# draft
shrink_none_made_note = Nenhuma cópia menor de { $name } foi feita: { $said }

# draft
shrink_none_made_strip = Nenhuma cópia menor de { $name } foi feita, então sua localização e os detalhes da câmera também não foram removidos

# draft
shrink_not_a_folder = { $name } não é uma pasta

# draft
shrink_not_a_picture = { $name } não é uma foto JPEG ou PNG nem um PDF

# draft
shrink_not_placed = { $name } não pôde ser colocado em { $folder }

# draft
shrink_not_under = { $name } não pôde ser trazido para abaixo do tamanho pedido: sua menor cópia tem { $size }

# draft
shrink_note = { $name }: { $said }

# draft
shrink_nothing = Nada para reduzir

# draft
shrink_nothing_made = Nada é reduzido até você escolher.

# draft
shrink_nothing_re_encoded = Nada recodificado

# draft
shrink_pdf_dpi = Imagens com no máximo { $dpi } dpi

# draft
shrink_picture_pixels = { $pixels ->
        [one] No máximo { $pixels } pixel de largura
       *[other] No máximo { $pixels } pixels de largura
    }

# draft
shrink_plan = { $count ->
        [1] fazer uma cópia menor de { $name }
       *[other] fazer cópias menores de { $count } arquivos
    }

# draft
shrink_plugin_description = Fazer cópias menores de fotos e PDFs ao lado deles: Reduzir tamanho…, em Compactar e no menu de uma pré-visualização

# draft
shrink_plugin_off = Cópias menores precisam do plugin ativado

# draft
shrink_plugin_title = Cópias menores

# draft
shrink_print = Imprimir

# draft
shrink_quality = Qualidade

# draft
shrink_reduce = Criar cópias menores

# draft
shrink_reduce_ask_description = Perguntar quão pequeno, depois fazer uma cópia menor de cada foto e PDF ao lado dele, como `shrink.reduce` faz

# draft
shrink_reduce_description = Fazer uma cópia menor de cada foto (JPEG, PNG) e PDF ao lado dela, ou em `dest`, nomeada `name (reduced).ext`: `quality` lossless, print (fotos com 3840 pixels de largura, imagens de um PDF a 300 dpi), screen (1920, 150 dpi) ou small (1280, 96 dpi); `gray`; `strip`, a localização e os detalhes da câmera de uma foto deixados de fora; `at_most` um tamanho em que cada cópia cabe, passos menores tentados. Uma cópia que não seria menor não é feita (plano)

# draft
shrink_reduce_size = Reduzir tamanho…

# draft
shrink_requirement = Fazer cópias menores

# draft
shrink_same_pixels = Os mesmos pixels, nada perdido

# draft
shrink_screen = Tela

# draft
shrink_small = Pequeno

# draft
shrink_strip = Remover localização e detalhes da câmera

# draft
shrink_strip_help = A data em que foi tirada fica

# draft
shrink_went_missing = { $name } sumiu enquanto era feito

# draft
shrink_work_folder = Uma pasta para fazer a cópia

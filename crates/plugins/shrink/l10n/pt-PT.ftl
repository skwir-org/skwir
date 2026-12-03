# Catálogo de português (Portugal) de shrink, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
shrink_closing = O Skwir está a fechar

# draft
shrink_dialog_intro = { $count ->
        [1] Uma cópia menor é feita ao lado dele; o ficheiro fica como está.
       *[other] Uma cópia menor é feita ao lado de cada ficheiro; os ficheiros ficam como estão.
    }

# draft
shrink_dialog_title = { $count ->
        [1] Reduzir tamanho de { $name }
       *[other] Reduzir tamanho de { $count } ficheiros
    }

# draft
shrink_gray = Em cinzento

# draft
shrink_gray_help = Em tons de cinzento

# draft
shrink_gray_help_pdfs = Fotos, e as imagens de um PDF, em tons de cinzento

# draft
shrink_lossless_jpeg = Sem perdas deixa um JPEG como está: escolha Imprimir, Ecrã ou Pequeno, ou remova a sua localização e os detalhes da câmara

# draft
shrink_no_folder = O ficheiro não está em nenhuma pasta

# draft
shrink_none_made_strip = Nenhuma cópia menor de { $name } foi feita, então a sua localização e os detalhes da câmara também não foram removidos

# draft
shrink_not_under = { $name } não pôde ser trazido para abaixo do tamanho pedido: a sua cópia mais pequena tem { $size }

# draft
shrink_nothing_made = Nada é reduzido até escolher.

# draft
shrink_plan = { $count ->
        [1] fazer uma cópia menor de { $name }
       *[other] fazer cópias menores de { $count } ficheiros
    }

# draft
shrink_plugin_description = Fazer cópias menores de fotos e PDFs ao lado deles: Reduzir tamanho…, em Comprimir e no menu de uma pré-visualização

# draft
shrink_reduce_description = Fazer uma cópia menor de cada foto (JPEG, PNG) e PDF ao lado dela, ou em `dest`, com o nome `name (reduced).ext`: `quality` lossless, print (fotos com 3840 pixels de largura, imagens de um PDF a 300 dpi), screen (1920, 150 dpi) ou small (1280, 96 dpi); `gray`; `strip`, a localização e os detalhes da câmara de uma foto deixados de fora; `at_most` um tamanho em que cada cópia cabe, passos menores tentados. Uma cópia que não seria menor não é feita (plano)

# draft
shrink_screen = Ecrã

# draft
shrink_strip = Remover localização e detalhes da câmara

# draft
shrink_went_missing = { $name } desapareceu enquanto era feito

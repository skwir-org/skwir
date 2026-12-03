# Catálogo de português (Portugal) de print, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
print_alone = Cada PDF com o nome do seu ficheiro, nesta pasta

# draft
print_already_saved = { $what ->
        [file] { $name } já foi guardado como { $pdf } em { $folder }
        [files] { $name } e mais { $more } já foram guardados como { $pdf } em { $folder }
        [sheet] { $count ->
            [one] uma folha de contactos de { $count } ficheiro já foi guardada como { $pdf } em { $folder }
           *[other] uma folha de contactos de { $count } ficheiros já foi guardada como { $pdf } em { $folder }
        }
       *[listing] a listagem de { $name } já foi guardada como { $pdf } em { $folder }
    }

# draft
print_as_shown_detail = Cada página numa folha

# draft
print_beside_each = Ao lado de cada ficheiro; um PDF de todos eles ao lado do primeiro

# draft
print_booklet_one_side = Um livreto é impresso nos dois lados: num lado, imprima os lados ímpares, vire as folhas e depois os pares

# draft
print_cancelled_save = Cancelado: nada foi guardado como PDF

# draft
print_closing = O Skwir está a fechar

# draft
print_column_deleted = Eliminado

# draft
print_contact_sheet = Folha de contactos

# draft
print_contact_sheet_detail = As imagens, várias numa página

# draft
print_contact_sheet_title = Folha de contactos

# draft
print_every_sheet = Todas as folhas numa dobra

# draft
print_fold_three_times = Dobre cada folha ao meio três vezes, a página 1 para fora e direita, corte as suas dobras fechadas e ponha as folhas uma após a outra

# draft
print_fold_twice = Dobre cada folha ao meio duas vezes, a página 1 para fora e direita, corte a sua dobra de cima e ponha as folhas uma após a outra

# draft
print_font_sample = Zé, o meu velho xerife, pediu bons queijos à gentil Clara 0123456789

# draft
print_handed = Entregou { $pages ->
        [0] {""}
        [one] { $pages } página de{" "}
       *[other] { $pages } páginas de{" "}
    }{ $what ->
        [file] { $name }
        [files] { $count ->
            [one] { $count } ficheiro
           *[other] { $count } ficheiros
        }
        [sheet] uma folha de contactos
       *[listing] a listagem de { $name }
    } à impressão do ambiente para { $to ->
        [file] { $target }
        [printer] { $printer }
       *[system] a impressora
    }, que não confirmou que a recebeu

# draft
print_in_no_folder = O ficheiro não está em nenhuma pasta

# draft
print_joined_needs_pdfium = Imprimir vários ficheiros como um só precisa do PDFium, que não está aqui

# draft
print_keeping = Manter { $name } para o imprimir

# draft
print_keeping_document = Manter o PDF do documento para o imprimir

# draft
print_name_of_one = Um nome é de um PDF: estes ficheiros fazem um cada (`together` faz um de todos eles)

# draft
print_no_home = Guardar como: não há pasta pessoal para «~»

# draft
print_no_listing_folder = Não há pasta onde guardar a listagem: escolha uma

# draft
print_no_longer_shown = { $name } já não é mostrado, por isso a sua listagem não é conhecida

# draft
print_no_such_folder = Guardar como: não existe a pasta { $path }

# draft
print_no_whole_path = Guardar como: { $typed } não é um caminho inteiro: escreva-o desde o topo, ou desde ~

# draft
print_not_own_file = O PDF feito não é um ficheiro próprio

# draft
print_not_pictures = { $count ->
        [1] { $name } não é uma imagem e ficou de fora
       *[other] { $count } ficheiros não são imagens e ficaram de fora
    }

# draft
print_not_printed = { $what ->
        [file] { $name } não foi impresso
        [files] { $count ->
            [one] { $count } ficheiro não foi impresso
           *[other] { $count } ficheiros não foram impressos
        }
        [sheet] Uma folha de contactos não foi impressa
       *[listing] A listagem de { $name } não foi impressa
    }

# draft
print_nothing_saved = Nada é guardado como PDF até escolher.

# draft
print_pages_need_pdfium = Imprimir as suas páginas precisa do PDFium, que não está aqui

# draft
print_past = { $count ->
        [one] Tem { $count } página; as que vêm depois dela ficaram de fora
       *[other] Tem { $count } páginas; as que vêm depois delas ficaram de fora
    }

# draft
print_place_files = { $count ->
        [one] { $count } ficheiro
       *[other] { $count } ficheiros
    }

# draft
print_plugin_description = Imprimir o que uma pré-visualização mostra, como está, como livreto ou como folha de contactos, ou guardá-lo como PDF

# draft
print_plugin_off = Guardar como PDF precisa do plugin Impressão ativado

# draft
print_print_description = Imprimir ficheiros como as suas pré-visualizações os mostram, um trabalho pela ordem deles (`layout`: como mostrado, um livreto dobrado em cadernos de `signature` páginas com `trim`, uma folha de contactos das imagens, a listagem de um painel), as `pages` escolhidas; a janela pergunta primeiro na caixa do Skwir sem `asked`, depois a caixa do sistema escolhe a impressora, o papel e os lados

# draft
print_ranges_placeholder = A partir de 1: 1-3, 7, 10- (até ao fim)

# draft
print_save = Guardar

# draft
print_save_as = Guardar como

# draft
print_save_as_refused = Guardar como: { $why }

# draft
print_save_each = { $count ->
        [one] { $form ->
            [booklet] guardar { $count } ficheiro como livretos
           *[pdf] guardar { $count } ficheiro como PDFs
        }
       *[other] { $form ->
            [booklet] guardar { $count } ficheiros como livretos
           *[pdf] guardar { $count } ficheiros como PDFs
        }
    }

# draft
print_save_listing = guardar a listagem de { $name } como PDF

# draft
print_save_one = { $form ->
        [booklet] guardar { $name } como livreto
       *[pdf] guardar { $name } como PDF
    }

# draft
print_save_pdf = Guardar como PDF

# draft
print_save_pdf_description = Fazer um PDF de cada ficheiro como a sua pré-visualização o mostra, ao lado dele ou em `dest` (um de todos eles com `together`), no papel da localidade do sistema, disposto e das páginas que Imprimir… aceita (plano)

# draft
print_save_sheet = { $count ->
        [one] guardar uma folha de contactos de { $count } ficheiro como PDF
       *[other] guardar uma folha de contactos de { $count } ficheiros como PDF
    }

# draft
print_save_step = { $what ->
        [file] guardar { $name } como { $pdf } em { $folder }
        [files] guardar { $name } e mais { $more } como { $pdf } em { $folder }
        [sheet] { $count ->
            [one] guardar uma folha de contactos de { $count } ficheiro como { $pdf } em { $folder }
           *[other] guardar uma folha de contactos de { $count } ficheiros como { $pdf } em { $folder }
        }
       *[listing] guardar a listagem de { $name } como { $pdf } em { $folder }
    }

# draft
print_save_together = { $count ->
        [one] { $form ->
            [booklet] guardar { $count } ficheiro como um livreto
           *[pdf] guardar { $count } ficheiro como um PDF
        }
       *[other] { $form ->
            [booklet] guardar { $count } ficheiros como um livreto
           *[pdf] guardar { $count } ficheiros como um PDF
        }
    }

# draft
print_save_verb = Guardar como PDF

# draft
print_saved_step = { $what ->
        [file] guardou { $name } como { $pdf } em { $folder }
        [files] guardou { $name } e mais { $more } como { $pdf } em { $folder }
        [sheet] { $count ->
            [one] guardou uma folha de contactos de { $count } ficheiro como { $pdf } em { $folder }
           *[other] guardou uma folha de contactos de { $count } ficheiros como { $pdf } em { $folder }
        }
       *[listing] guardou a listagem de { $name } como { $pdf } em { $folder }
    }

# draft
print_sent = Enviou { $pages ->
        [0] {""}
        [one] { $pages } página de{" "}
       *[other] { $pages } páginas de{" "}
    }{ $what ->
        [file] { $name }
        [files] { $count ->
            [one] { $count } ficheiro
           *[other] { $count } ficheiros
        }
        [sheet] uma folha de contactos
       *[listing] a listagem de { $name }
    } { $to ->
        [file] para { $target }
        [printer] para { $printer }
       *[system] para a impressora
    }

# draft
print_sheets_in_fold = { $count ->
        [one] { $count } folha, uma dobra
       *[other] { $count } folhas numa dobra
    }

# draft
print_smaller = Ficheiro menor

# draft
print_smaller_help = Imagens nele com no máximo 150 dpi, como o Ecrã de Reduzir tamanho

# draft
print_title = { $what ->
        [file] Imprimir { $name }
        [files] { $count ->
            [one] Imprimir { $count } ficheiro
           *[other] Imprimir { $count } ficheiros
        }
        [sheet] Imprimir uma folha de contactos
       *[listing] Imprimir a listagem de { $name }
    }

# draft
print_went_missing = { $name } desapareceu enquanto era feito

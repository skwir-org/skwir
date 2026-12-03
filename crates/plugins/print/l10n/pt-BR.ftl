# Catálogo de português (Brasil) de print, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
print_alone = Cada PDF nomeado a partir do seu arquivo, nesta pasta

# draft
print_already_saved = { $what ->
        [file] { $name } já foi salvo como { $pdf } em { $folder }
        [files] { $name } e mais { $more } já foram salvos como { $pdf } em { $folder }
        [sheet] { $count ->
            [one] uma folha de contato de { $count } arquivo já foi salva como { $pdf } em { $folder }
           *[other] uma folha de contato de { $count } arquivos já foi salva como { $pdf } em { $folder }
        }
       *[listing] a listagem de { $name } já foi salva como { $pdf } em { $folder }
    }

# draft
print_already_there = { $name } já está lá

# draft
print_as_shown = Como mostrado

# draft
print_as_shown_detail = Cada página em uma folha

# draft
print_beside = { $count ->
        [1] Ao lado dele
       *[other] Ao lado deles
    }

# draft
print_beside_each = Ao lado de cada arquivo; um PDF de todos eles ao lado do primeiro

# draft
print_booklet = Livreto

# draft
print_booklet_detail = Páginas nos dois lados, dobradas

# draft
print_booklet_needs_pdfium = Dobrar um livreto precisa do PDFium, que não está aqui

# draft
print_booklet_one_side = Um livreto é impresso nos dois lados: em um lado, imprima os lados ímpares, vire as folhas e depois os pares

# draft
print_bound_right = Encadernado à direita

# draft
print_bound_right_help = Para um livro lido da direita para a esquerda

# draft
print_cancelled = A impressão foi cancelada

# draft
print_cancelled_save = Cancelado: nada foi salvo como PDF

# draft
print_chosen_before = Escolhidas antes

# draft
print_closing = O Skwir está fechando

# draft
print_column_deleted = Excluído

# draft
print_column_folder = Pasta

# draft
print_column_modified = Modificado

# draft
print_column_name = Nome

# draft
print_column_size = Tamanho

# draft
print_column_type = Tipo

# draft
print_contact_sheet = Folha de contato

# draft
print_contact_sheet_detail = As imagens, várias em uma página

# draft
print_contact_sheet_title = Folha de contato

# draft
print_copies_only = { $name } só aceita cópias: nenhum PDF é feito lá

# draft
print_count_needs_reader = Contar as páginas de um PDF precisa de um leitor de documentos, que não está aqui

# draft
print_dialog_accept = Imprimir…

# draft
print_eight_sheets = 8 folhas por dobra

# draft
print_every_sheet = Todas as folhas em uma dobra

# draft
print_filtered = { $named }, filtrado por { $filter }

# draft
print_fold_three_times = Dobre cada folha ao meio três vezes, a página 1 para fora e em pé, corte suas dobras fechadas e ponha as folhas uma após a outra

# draft
print_fold_twice = Dobre cada folha ao meio duas vezes, a página 1 para fora e em pé, corte sua dobra de cima e ponha as folhas uma após a outra

# draft
print_folded_as = Dobrado como

# draft
print_folded_once = Dobrado uma vez

# draft
print_folded_three_times = Dobrado três vezes, cortado

# draft
print_folded_twice = Dobrado duas vezes, com o topo cortado

# draft
print_folder_listed = A pasta listada

# draft
print_folder_of = A pasta a que pertence

# draft
print_font_sample = Um pequeno jabuti xereta viu dez cegonhas felizes 0123456789

# draft
print_four_sheets = 4 folhas por dobra

# draft
print_handed = Entregou { $pages ->
        [0] {""}
        [one] { $pages } página de{" "}
       *[other] { $pages } páginas de{" "}
    }{ $what ->
        [file] { $name }
        [files] { $count ->
            [one] { $count } arquivo
           *[other] { $count } arquivos
        }
        [sheet] uma folha de contato
       *[listing] a listagem de { $name }
    } à impressão do ambiente para { $to ->
        [file] { $target }
        [printer] { $printer }
       *[system] a impressora
    }, que não confirmou que a recebeu

# draft
print_in_folder = Em { $folder }

# draft
print_in_folder_listed = Na pasta listada

# draft
print_in_no_folder = O arquivo não está em nenhuma pasta

# draft
print_job_files = { $first } e mais { $more }

# draft
print_joined_needs_pdfium = Imprimir vários arquivos como um só precisa do PDFium, que não está aqui

# draft
print_keeping = Mantendo { $name } para imprimi-lo

# draft
print_keeping_document = Mantendo o PDF do documento para imprimi-lo

# draft
print_kind_folder = Pasta

# draft
print_kind_place = Lugar

# draft
print_layout = Layout

# draft
print_left_out = { $name } ficou de fora: { $error }

# draft
print_name_of_one = Um nome é de um PDF: estes arquivos fazem um cada (`together` faz um de todos eles)

# draft
print_no_folder_of_its_own = Não tem uma pasta própria

# draft
print_no_home = Salvar como: não há pasta pessoal para “~”

# draft
print_no_listing_folder = Não há pasta onde salvar a listagem: escolha uma

# draft
print_no_longer_shown = { $name } não é mais mostrado, então sua listagem não é conhecida

# draft
print_no_page_asked = Nenhuma página dele está entre as pedidas

# draft
print_no_page_dialog = Nenhuma página dele está entre as que a caixa de impressão pediu

# draft
print_no_page_shown = Nenhuma página dele é mostrada

# draft
print_no_paper = { $paper } não é um papel: a4, letter, a5, a3 ou legal

# draft
print_no_picture = Nenhum deles é uma imagem

# draft
print_no_such_folder = Salvar como: não existe a pasta { $path }

# draft
print_no_such_pane = Não existe esse painel

# draft
print_no_whole_path = Salvar como: { $typed } não é um caminho inteiro: digite-o desde o topo, ou desde ~

# draft
print_none_printable = Nenhum deles pode ser impresso

# draft
print_not_a_folder = { $name } não é uma pasta

# draft
print_not_own_file = O PDF feito não é um arquivo próprio

# draft
print_not_pictures = { $count ->
        [1] { $name } não é uma imagem e ficou de fora
       *[other] { $count } arquivos não são imagens e ficaram de fora
    }

# draft
print_not_placed = { $name } não pôde ser colocado em { $folder }

# draft
print_not_printed = { $what ->
        [file] { $name } não foi impresso
        [files] { $count ->
            [one] { $count } arquivo não foi impresso
           *[other] { $count } arquivos não foram impressos
        }
        [sheet] Uma folha de contato não foi impressa
       *[listing] A listagem de { $name } não foi impressa
    }

# draft
print_not_smaller = O PDF não pôde ser feito menor

# draft
print_not_there = { $name } não está lá

# draft
print_nothing_printable = { $name } não mostra nada que possa ser impresso

# draft
print_nothing_saved = Nada é salvo como PDF até você escolher.

# draft
print_nothing_selected = Nada dele está selecionado

# draft
print_nothing_there = Não há nada para imprimir

# draft
print_nothing_to_print = Nada para imprimir

# draft
print_notice_of = { $name }: { $notice }

# draft
print_notice_of_file = { $name }: { $notice }

# draft
print_one_booklet = Um livreto

# draft
print_other_pane = O outro painel

# draft
print_page_alt = Página { $page }

# draft
print_page_count = { $count ->
        [one] { $count } página
       *[other] { $count } páginas
    }

# draft
print_pages = Páginas

# draft
print_pages_all = Todas

# draft
print_pages_current = Página { $page }

# draft
print_pages_need_pdfium = Imprimir suas páginas precisa do PDFium, que não está aqui

# draft
print_pages_ranges = Páginas…

# draft
print_pages_refused = Páginas para imprimir: { $why }

# draft
print_pages_selection = Seleção

# draft
print_pages_to_print = Páginas para imprimir

# draft
print_paper = Papel

# draft
print_past = { $count ->
        [one] Ele tem { $count } página; as além dela ficaram de fora
       *[other] Ele tem { $count } páginas; as além delas ficaram de fora
    }

# draft
print_pdf_each = Um PDF cada

# draft
print_pdf_one = Um PDF de todos eles

# draft
print_pdfs = PDFs

# draft
print_per_side = { $count ->
        [one] { $count } página por lado: um livreto tem 2, 4 ou 8
       *[other] { $count } páginas por lado: um livreto tem 2, 4 ou 8
    }

# draft
print_per_side_choice = { $count } por lado

# draft
print_per_side_field = Páginas por lado

# draft
print_place_files = { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    }

# draft
print_places = Lugares

# draft
print_plugin_description = Imprimir o que uma pré-visualização mostra, como está, como livreto ou como folha de contato, ou salvá-lo como PDF

# draft
print_plugin_off = Salvar como PDF precisa do plugin Impressão ativado

# draft
print_plugin_title = Impressão

# draft
print_print = Imprimir…

# draft
print_print_description = Imprimir arquivos como suas pré-visualizações os mostram, um trabalho na ordem deles (`layout`: como mostrado, um livreto dobrado em cadernos de `signature` páginas com `trim`, uma folha de contato das imagens, a listagem de um painel), as `pages` escolhidas; a janela pergunta primeiro na caixa do Skwir sem `asked`, depois a caixa do sistema escolhe a impressora, o papel e os lados

# draft
print_print_listing = Imprimir listagem…

# draft
print_ranges_placeholder = A partir de 1: 1-3, 7, 10- (até o fim)

# draft
print_save = Salvar

# draft
print_save_as = Salvar como

# draft
print_save_as_help = Uma pasta desde ~ ou o topo, depois o nome: Tab completa uma pasta

# draft
print_save_as_refused = Salvar como: { $why }

# draft
print_save_each = { $count ->
        [one] { $form ->
            [booklet] salvar { $count } arquivo como livretos
           *[pdf] salvar { $count } arquivo como PDFs
        }
       *[other] { $form ->
            [booklet] salvar { $count } arquivos como livretos
           *[pdf] salvar { $count } arquivos como PDFs
        }
    }

# draft
print_save_listing = salvar a listagem de { $name } como PDF

# draft
print_save_one = { $form ->
        [booklet] salvar { $name } como livreto
       *[pdf] salvar { $name } como PDF
    }

# draft
print_save_pdf = Salvar como PDF

# draft
print_save_pdf_description = Fazer um PDF de cada arquivo como sua pré-visualização o mostra, ao lado dele ou em `dest` (um de todos eles com `together`), no papel da localidade do sistema, disposto e das páginas que Imprimir… aceita (plano)

# draft
print_save_sheet = { $count ->
        [one] salvar uma folha de contato de { $count } arquivo como PDF
       *[other] salvar uma folha de contato de { $count } arquivos como PDF
    }

# draft
print_save_step = { $what ->
        [file] salvar { $name } como { $pdf } em { $folder }
        [files] salvar { $name } e mais { $more } como { $pdf } em { $folder }
        [sheet] { $count ->
            [one] salvar uma folha de contato de { $count } arquivo como { $pdf } em { $folder }
           *[other] salvar uma folha de contato de { $count } arquivos como { $pdf } em { $folder }
        }
       *[listing] salvar a listagem de { $name } como { $pdf } em { $folder }
    }

# draft
print_save_together = { $count ->
        [one] { $form ->
            [booklet] salvar { $count } arquivo como um livreto
           *[pdf] salvar { $count } arquivo como um PDF
        }
       *[other] { $form ->
            [booklet] salvar { $count } arquivos como um livreto
           *[pdf] salvar { $count } arquivos como um PDF
        }
    }

# draft
print_save_verb = Salvar como PDF

# draft
print_saved_step = { $what ->
        [file] salvou { $name } como { $pdf } em { $folder }
        [files] salvou { $name } e mais { $more } como { $pdf } em { $folder }
        [sheet] { $count ->
            [one] salvou uma folha de contato de { $count } arquivo como { $pdf } em { $folder }
           *[other] salvou uma folha de contato de { $count } arquivos como { $pdf } em { $folder }
        }
       *[listing] salvou a listagem de { $name } como { $pdf } em { $folder }
    }

# draft
print_sent = Enviou { $pages ->
        [0] {""}
        [one] { $pages } página de{" "}
       *[other] { $pages } páginas de{" "}
    }{ $what ->
        [file] { $name }
        [files] { $count ->
            [one] { $count } arquivo
           *[other] { $count } arquivos
        }
        [sheet] uma folha de contato
       *[listing] a listagem de { $name }
    } { $to ->
        [file] para { $target }
        [printer] para { $printer }
       *[system] para a impressora
    }

# draft
print_sets_of_16 = Conjuntos de 16 páginas

# draft
print_sets_of_32 = Conjuntos de 32 páginas

# draft
print_sheets_in_fold = { $count ->
        [one] { $count } folha, uma dobra
       *[other] { $count } folhas em uma dobra
    }

# draft
print_shows_nothing = O painel não mostra nada

# draft
print_smaller = Arquivo menor

# draft
print_smaller_folder = Uma pasta para fazer o PDF menor

# draft
print_smaller_help = Imagens nele com no máximo 150 dpi, como a Tela de Reduzir tamanho

# draft
print_then = { $said }. { $then }

# draft
print_title = { $what ->
        [file] Imprimir { $name }
        [files] { $count ->
            [one] Imprimir { $count } arquivo
           *[other] Imprimir { $count } arquivos
        }
        [sheet] Imprimir uma folha de contato
       *[listing] Imprimir a listagem de { $name }
    }

# draft
print_to = Para

# draft
print_to_pdf = PDF

# draft
print_to_printer = Impressora

# draft
print_trim = Cortar margens brancas

# draft
print_trim_help = Páginas ajustadas pela sua tinta, todas iguais

# draft
print_went_missing = { $name } sumiu enquanto era feito

# draft
print_work_folder = Uma pasta para fazer o documento

# draft
print_wrong_size = uma imagem do tamanho errado

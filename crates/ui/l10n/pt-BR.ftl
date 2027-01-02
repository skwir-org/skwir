# Catálogo de português (Brasil) de ui, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
about_close = Fechar

# draft
about_copied = Versão do Skwir e o que ele executa copiados

# draft
about_copy_details = Copiar detalhes

# draft
about_debug_build = { $version } (compilação de depuração)

# draft
about_detail = { $label }: { $value }

# draft
about_display = Servidor gráfico

# draft
about_display_forced = { $display }, escala { $scale }, GPUI_X11_SCALE_FACTOR={ $forced }

# draft
about_display_is = { $display }, escala { $scale }

# draft
about_graphics = Gráficos

# draft
about_graphics_software = { $graphics } (desenhado pelo processador)

# draft
about_language = Idioma

# draft
about_language_draft = { $languages } ({ $draft }: um rascunho, ainda não revisado por completo); números { $numbers }, datas { $dates }

# draft
about_language_is = { $languages }; números { $numbers }, datas { $dates }

# draft
about_licences = Licenças

# draft
about_named = Sobre o Skwir

# draft
about_source = Código-fonte

# draft
about_summary = Um gerenciador de arquivos ampliado, para pessoas e agentes.

# draft
about_system = Sistema

# draft
about_text = { $font } { $px } px ({ $pt } pt) { $source }; tamanhos: interface { $interface }, arquivos { $files }, leitura { $reading }, código { $code }

# draft
about_text_from = de { $desktop }

# draft
about_text_label = Texto

# draft
about_text_own_size = Tamanho próprio do Skwir

# draft
about_text_scaled = { $font } { $px } px ({ $pt } pt) { $source }, escala de texto { $scaling }; tamanhos: interface { $interface }, arquivos { $files }, leitura { $reading }, código { $code }

# draft
about_version = Versão { $version } · { $licence }

# draft
about_website = Site

# draft
activity_actions = { $count ->
        [one] { $count } operação
       *[other] { $count } operações
    }

# draft
activity_announced = { $title } · { $doing }

# draft
activity_announced_heard = { $title } iniciada

# draft
activity_announced_waiting = { $what } · { $why }

# draft
activity_announced_waiting_heard = { $what } { $why }

# draft
activity_announced_waits_turn = { $what } · aguardando a vez

# draft
activity_at_left = { $percent } · { $left }

# draft
activity_cancel = Cancelar

# draft
activity_cancel_all = Cancelar tudo

# draft
activity_cancel_all_tip = { $count ->
        [1] Cancelar 1 operação
        [one] Cancelar { $count } operação
       *[other] Cancelar todas as { $count } operações
    }

# draft
activity_cancel_waiting = Cancelar as que aguardam

# draft
activity_card_getting_ready = Preparando, { $amount }

# draft
activity_card_going_on = Continuando, { $amount }

# draft
activity_card_paused = Pausado em { $amount }

# draft
activity_card_sending = { $sending }, { $amount }

# draft
activity_card_stopping = Parando em { $amount }

# draft
activity_dismiss = Dispensar

# draft
activity_earlier = Anteriores

# draft
activity_earlier_count = Anteriores ({ $count })

# draft
activity_fold = Recolher no rodapé

# draft
activity_fold_tip = Recolher a Atividade no rodapé

# draft
activity_getting_ready = preparando…

# draft
activity_getting_ready_opening = Preparando…

# draft
activity_how_waiting = { $how } · { $count ->
        [one] { $count } aguardando
       *[other] { $count } aguardando
    }

# draft
activity_into = Para { $folders }

# draft
activity_into_more = { $count ->
        [one] mais { $count } pasta
       *[other] mais { $count } pastas
    }

# draft
activity_left_waiting = { $left } · { $count ->
        [one] { $count } aguardando
       *[other] { $count } aguardando
    }

# draft
activity_name = Atividade

# draft
activity_next = { $what } · { $why }

# draft
activity_nothing_under_way = Nada em andamento. O que foi feito está no Histórico de desfazer.

# draft
activity_pause = Pausar

# draft
activity_pause_all = Pausar tudo

# draft
activity_paused_at = pausado em { $percent }

# draft
activity_paused_at_opening = Pausado em { $percent }

# draft
activity_percent = { $percent }%

# draft
activity_queue = { $at } de { $of }

# draft
activity_queue_how = { $queue } · { $how }

# draft
activity_resume = Retomar

# draft
activity_resume_all = Retomar tudo

# draft
activity_retry = Tentar de novo

# draft
activity_spell_at = { $at } de { $of } · { $percent }

# draft
activity_spell_label = { $at ->
        [one] { $at } de { $of ->
            [one] { $of } operação
           *[other] { $of } operações
        }
       *[other] { $at } de { $of ->
            [one] { $of } operação
           *[other] { $of } operações
        }
    }

# draft
activity_stopped = Interrompido

# draft
activity_stopped_heading = Interrompido

# draft
activity_stopped_title = { $title }: interrompido

# draft
activity_stopping = parando…

# draft
activity_stopping_button = Parando…

# draft
activity_stopping_opening = Parando…

# draft
activity_strip_label = Atividade: { $said }

# draft
activity_waiting_count = { $count ->
        [one] { $count } aguardando
       *[other] { $count } aguardando
    }

# draft
activity_waiting_heading = Aguardando

# draft
activity_waiting_list = Aguardando

# draft
activity_waiting_not_counted = Aguardando · { $count ->
        [one] { $count } rapidinha
       *[other] { $count } rapidinhas
    }, fora da contagem

# draft
activity_what_how = { $what } · { $how }

# draft
activity_what_queue_how = { $what } · { $queue } · { $how }

# draft
activity_working = trabalhando…

# draft
activity_working_opening = Trabalhando…

# draft
address_a_to_z = A a Z

# draft
address_a_to_z_said = A a Z

# draft
address_about = Sobre o Skwir

# draft
address_above = Acima { GENDER($place) ->
        [masculine] { FORM($place, case: "de") }
        [feminine] { FORM($place, case: "de") }
       *[other] de { $place }
    }

# draft
address_at_the_bottom = Na parte de baixo

# draft
address_auto = Automático

# draft
address_back_tip = Voltar · mantenha pressionado ou clique com o botão direito para o histórico

# draft
address_buttons = Botões…

# draft
address_buttons_tip = Escolher os botões ao lado do endereço: quais visualizações têm um, e se Subir fica depois de Voltar e Avançar

# draft
address_caption_accessed = Se cada bloco diz, embaixo do nome, quando foi lido pela última vez

# draft
address_caption_created = Se cada bloco diz, embaixo do nome, quando foi criado

# draft
address_caption_deleted = Se cada bloco diz, embaixo do nome, quando foi excluído

# draft
address_caption_dimensions = Se cada bloco diz as dimensões embaixo do nome

# draft
address_caption_duration = Se cada bloco diz a duração embaixo do nome

# draft
address_caption_extension = Se cada bloco diz a extensão embaixo do nome

# draft
address_caption_folder = Se cada bloco diz a pasta embaixo do nome

# draft
address_caption_kind = Se cada bloco diz a categoria embaixo do nome

# draft
address_caption_matched = Se cada miniatura diz sob o nome onde as palavras de uma pesquisa foram encontradas nela

# draft
address_caption_modified = Se cada bloco diz, embaixo do nome, quando foi modificado

# draft
address_caption_name = Se cada bloco diz o nome

# draft
address_caption_owner = Se cada bloco diz o proprietário embaixo do nome

# draft
address_caption_rating = Se cada bloco diz a avaliação embaixo do nome

# draft
address_caption_size = Se cada bloco diz o tamanho embaixo do nome

# draft
address_caption_tags = Se cada bloco diz as etiquetas embaixo do nome

# draft
address_caption_taken = Se cada bloco diz, embaixo do nome, quando a foto foi tirada

# draft
address_caption_type = Se cada bloco diz o tipo embaixo do nome

# draft
address_caption_vcs = Se cada bloco diz, embaixo do nome, o estado no Git

# draft
address_changes_first = Alterações primeiro

# draft
address_changes_first_said = alterações primeiro

# draft
address_changes_last = Alterações por último

# draft
address_changes_last_said = alterações por último

# draft
address_collapse_all = Recolher tudo

# draft
address_collapse_all_tip = Fechar todas as pastas abertas no lugar

# draft
address_companions = Arquivos companheiros

# draft
address_companions_tip = Listar também os arquivos que guardam as anotações de outro arquivo ao lado dele (arquivos ._ de Mac, sidecars)

# draft
address_default_buttons = Botões padrão

# draft
address_default_buttons_tip = Voltar aos botões que o Skwir traz

# draft
address_default_levels = Níveis padrão

# draft
address_default_size = Tamanho padrão

# draft
address_direction = Direção

# draft
address_earliest_pages = primeiras páginas

# draft
address_earliest_pages_first = Primeiras páginas primeiro

# draft
address_edit_search = Editar esta pesquisa

# draft
address_fewer_levels = Menos níveis (ou Ctrl e a roda)

# draft
address_folders_above = Pastas acima { GENDER($folder) ->
        [masculine] { FORM($folder, case: "de") }
        [feminine] { FORM($folder, case: "de") }
       *[other] de { $folder }
    }

# draft
address_folders_first = Pastas primeiro

# draft
address_folders_first_tip = Listar as pastas antes dos arquivos: nesta pasta, se ela lembra sua ordem, senão em todas as pastas; desligado, ordenar tudo junto

# draft
address_grid_pack_folders = Mostrar lado a lado os grupos pequenos de pastas

# draft
address_grid_pack_folders_tip = Deixar grupos pequenos dividirem uma linha ao agrupar por pasta

# draft
address_hidden_go_tip = Onde os arquivos e pastas ocultos são listados, qualquer que seja a ordenação: nesta pasta, se ela lembra sua ordem, senão em todas as pastas

# draft
address_forward_tip = Avançar · mantenha pressionado ou clique com o botão direito para o histórico

# draft
address_grid_fill = Preencher miniaturas

# draft
address_grid_fill_tip = Recortar as miniaturas da grade para preencher a caixa

# draft
address_group_by = Agrupar por { $key }

# draft
address_group_by_menu = Agrupar por

# draft
address_hidden_go_menu = Onde ficam os arquivos ocultos

# draft
address_group_none = Nenhum

# draft
address_group_none_tip = Não agrupar

# draft
address_group_same = Igual à ordenação

# draft
address_group_same_tip = Agrupar pelo que os arquivos são ordenados, na direção dele

# draft
address_hidden = Arquivos ocultos

# draft
address_hidden_tip = Mostrar arquivos ocultos

# draft
address_highest = mais alta

# draft
address_highest_first = Mais alta primeiro

# draft
address_in = Dentro { GENDER($place) ->
        [masculine] { FORM($place, case: "de") }
        [feminine] { FORM($place, case: "de") }
       *[other] de { $place }
    }

# draft
address_larger = Maior (ou Ctrl e a roda)

# draft
address_largest = maior

# draft
address_largest_first = Maior primeiro

# draft
address_latest_pages = últimas páginas

# draft
address_latest_pages_first = Últimas páginas primeiro

# draft
address_layout_member = Arquivo dentro de um compactado

# draft
address_layout_preview = Pré-visualização

# draft
address_layout_split = Dividir

# draft
address_least_relevant = menos relevantes

# draft
address_least_relevant_first = Menos relevantes primeiro

# draft
address_levels = Níveis

# draft
address_longest = mais longa

# draft
address_longest_first = Mais longa primeiro

# draft
address_lowest = mais baixa

# draft
address_lowest_first = Mais baixa primeiro

# draft
address_member_auto = Automático: embaixo dos arquivos do compactado enquanto a pré-visualização está à direita, à direita deles enquanto ela está embaixo

# draft
address_more = Mais

# draft
address_more_levels = Mais níveis (ou Ctrl e a roda)

# draft
address_most_relevant = mais relevantes

# draft
address_most_relevant_first = Mais relevantes primeiro

# draft
address_navigation_buttons = Botões de navegação

# draft
address_new_tab = Nova aba

# draft
address_new_window = Nova janela

# draft
address_newest = mais recente

# draft
address_newest_first = Mais recentes primeiro

# draft
address_oldest = mais antigo

# draft
address_oldest_first = Mais antigos primeiro

# draft
address_on_the_right = À direita

# draft
address_one_above = Um acima do outro

# draft
address_palette = Paleta de comandos…

# draft
address_palette_tip = Paleta de comandos

# draft
address_panel_pin = Encaixar o painel ao lado dos arquivos

# draft
address_panes_auto = Automático: um acima do outro quando a janela é mais alta do que larga, senão lado a lado

# draft
address_path = Caminho

# draft
address_preview = Pré-visualização

# draft
address_preview_auto = Automático: embaixo quando a janela é mais alta do que larga, senão à direita

# draft
address_preview_floats = Pré-visualização sobre os arquivos

# draft
address_properties = Propriedades

# draft
address_quick_filters = Filtros rápidos

# draft
address_quick_filters_tip = Oferecer as categorias, os anos e as etiquetas dos arquivos deste painel acima deles, cada um com quantos arquivos, para mostrar só aqueles até serem retirados

# draft
address_quit = Sair

# draft
address_quit_tip = Sair do Skwir

# draft
address_redo = Refazer

# draft
address_redo_plan = Refazer { $plan }

# draft
address_remember_folder = Lembrar para esta pasta

# draft
address_remember_folder_dialog_tip = Mostrar esta pasta na ordem definida acima onde quer que uma janela que responde ao diálogo de outro programa a mostre, seja o que for que suas próprias janelas lembrem, nesta visualização em que o painel mostra a lista ou a grade, à parte a do próprio painel; desligado, ela toma a do painel

# draft
address_remember_folder_tip = Mostrar esta pasta na ordem definida acima onde quer que suas janelas a mostrem, nesta visualização em que o painel mostra a lista ou a grade, à parte a do próprio painel; desligado, ela toma a do painel

# draft
address_remember_place = Lembrar para este local

# draft
address_remember_place_dialog_tip = Mostrar este local na ordem definida acima onde quer que uma janela que responde ao diálogo de outro programa o mostre, seja o que for que suas próprias janelas lembrem, nesta visualização em que o painel mostra a lista ou a grade, à parte a do próprio painel; desligado, ele toma a do painel

# draft
address_remember_place_tip = Mostrar este local na ordem definida acima onde quer que suas janelas o mostrem, nesta visualização em que o painel mostra a lista ou a grade, à parte a do próprio painel; desligado, ele toma a do painel

# draft
address_remember_search_tip = A ordem de uma pesquisa não é lembrada: os termos dela são o que ela é

# draft
address_remove_kept = Remover da barra lateral

# draft
address_search_folder = Pesquisar nesta pasta e nas subpastas

# draft
address_search_place = Pesquisar { GENDER($place) ->
        [masculine] { FORM($place, case: "em") }
        [feminine] { FORM($place, case: "em") }
       *[other] em { $place }
    }

# draft
address_settings = Configurações…

# draft
address_settings_tip = Configurações

# draft
address_shortcuts = Atalhos…

# draft
address_shortcuts_tip = Atalhos daqui

# draft
address_shortest = mais curta

# draft
address_shortest_first = Mais curta primeiro

# draft
address_side_by_side = Lado a lado

# draft
address_sidebar = Barra lateral

# draft
address_sidebar_floats = Barra lateral sobre os arquivos

# draft
address_sidebar_pin = Encaixar a barra lateral ao lado dos arquivos

# draft
address_size = Tamanho

# draft
address_smaller = Menor (ou Ctrl e a roda)

# draft
address_smallest = menor

# draft
address_smallest_first = Menor primeiro

# draft
address_sort_by = Ordenar por { $key }

# draft
address_sort_by_menu = Ordenar por

# draft
address_sort_said = { $key }, { $direction }

# draft
address_split = Dividir

# draft
address_terminal = Terminal

# draft
address_timeline = Linha do tempo

# draft
address_timeline_tip = Mostrar quando os arquivos deste painel mudaram, abaixo deles, uma barra para cada dia, semana, mês ou ano; uma barra pressionada mostra só os arquivos dela

# draft
address_under_names_menu = Sob os nomes

# draft
address_under_names_none = Nada

# draft
address_under_names_shown = { $captions }

# draft
address_undo = Desfazer

# draft
address_undo_history = Histórico de desfazer…

# draft
address_undo_history_tip = Histórico de desfazer

# draft
address_undo_once_ended = Desfazer { $plan } (quando terminar)

# draft
address_undo_plan = Desfazer { $plan }

# draft
address_up_button = Subir

# draft
address_up_button_tip = Se Subir fica depois de Voltar e Avançar: ele vai para a pasta que contém esta, como Alt+Seta para cima faz

# draft
address_up_tip = Subir um nível

# draft
address_view_button_tip = Se a visualização { $view } tem um botão

# draft
address_view_buttons = Botões de visualização

# draft
address_view_buttons_tip = Se as visualizações têm botões ao lado do endereço; desligado, um botão, o da visualização mostrada, abre o menu Visualizar

# draft
address_view_menu = Ordenar, arquivos ocultos e zoom

# draft
address_view_menu_of = Visualização { $view }, ordenar, arquivos ocultos e zoom

# draft
address_view_menu_views = Visualizações, ordenar, arquivos ocultos e zoom

# draft
address_views = Visualizações

# draft
address_z_to_a = Z a A

# draft
address_z_to_a_said = Z a A

# draft
address_zoom_default = Padrão

# draft
bytes_forward_only = A visualização hexadecimal só pesquisa para frente

# draft
bytes_no_view = sem visualização de bytes

# draft
bytes_offset_refused = Digite um deslocamento decimal ou hexadecimal

# draft
choose_choices = Escolhas

# draft
choose_empty = Nada para escolher

# draft
choose_needs = { $command } precisa de escolhas ou de uma origem

# draft
choose_nothing = nada para escolher

# draft
choose_placeholder = Digite para filtrar

# draft
choose_unreadable = escolhas ilegíveis

# draft
chooser_accept_folder = Selecionar

# draft
chooser_accept_folders = { $count ->
        [one] Selecionar { $count } pasta
       *[other] Selecionar { $count } pastas
    }

# draft
chooser_accept_open = Abrir

# draft
chooser_accept_open_files = { $count ->
        [one] Abrir { $count } arquivo
       *[other] Abrir { $count } arquivos
    }

# draft
chooser_accept_save = Salvar

# draft
chooser_accept_save_files = { $count ->
        [one] Salvar { $count } arquivo
       *[other] Salvar { $count } arquivos
    }

# draft
chooser_all_files = Todos os arquivos

# draft
chooser_cancel = Cancelar

# draft
chooser_choose_file = Escolha um arquivo primeiro

# draft
chooser_choose_folder = Escolha uma pasta primeiro

# draft
chooser_filter = Arquivos mostrados

# draft
chooser_folder_forgotten = { $folder } removida das Pastas recentes

# draft
chooser_folder_put_back = { $folder } recolocada nas Pastas recentes

# draft
chooser_folder_taken = Há uma pasta chamada { $name } em { $folder }: escolha outra pasta para salvar

# draft
chooser_folders_cleared = Pastas recentes limpas

# draft
chooser_folders_put_back = Pastas recentes recolocadas

# draft
chooser_name = Nome

# draft
chooser_name_placeholder = Nome do arquivo

# draft
chooser_no_folder = Não existe a pasta { $folder }

# draft
chooser_no_window_folder = Nenhuma das suas janelas mostra uma pasta para ir

# draft
chooser_not_given = Os arquivos { GENDER($place) ->
        [masculine] { FORM($place, case: "de") }
        [feminine] { FORM($place, case: "de") }
       *[other] de { $place }
    } não podem ser escolhidos

# draft
chooser_replace = Substituir { $name }? Já existe um arquivo com esse nome em { $folder }.

# draft
chooser_replace_several = { $count ->
        [one] Substituir o arquivo de mesmo nome que já está em { $folder }?
       *[other] Substituir os { $count } arquivos com os mesmos nomes que já estão em { $folder }?
    }

# draft
chooser_save_in_folder = Vá para uma pasta para salvar

# draft
chooser_title_folder = Escolher uma pasta

# draft
chooser_title_open = Abrir

# draft
chooser_title_save = Salvar

# draft
chooser_type_name = Digite um nome para salvar

# draft
clashes_cancel = Cancelar

# draft
clashes_copy = Copiar

# draft
clashes_files_and_folders_for_all = Arquivos e pastas, para todos

# draft
clashes_files_for_all = Arquivos, para todos

# draft
clashes_folders_for_all = Pastas, para todas

# draft
clashes_folders_onto_folders_for_all = Pastas sobre pastas, para todas

# draft
clashes_for_good = { $folder } está em uma pasta de rede, que não tem Lixeira: o que for substituído ali será excluído definitivamente.

# draft
clashes_keep_both = Manter ambos


# draft
clashes_kept_as = → { $name }

# draft
clashes_kept_as_field = →

# draft
clashes_keys_naming = ↑↓ uma linha, ←→ a escolha dela, F2 o nome mantido · Enter continua, Escape cancela

# draft
clashes_link = Criar link

# draft
clashes_merge = Mesclar

# draft
clashes_more_waiting = { $count ->
        [one] mais { $count } aguardando
       *[other] mais { $count } aguardando
    }

# draft
clashes_move = Mover

# draft
clashes_name_label = Mantido como

# draft
clashes_name_taken = { $name } já está em uso ali

# draft
clashes_named = Nomes já em uso

# draft
clashes_nothing_copied = Nada é copiado até você escolher.

# draft
clashes_nothing_linked = Nenhum link é criado até você escolher.

# draft
clashes_nothing_moved = Nada é movido até você escolher.

# draft
clashes_replace = Substituir

# draft
clashes_replace_if_newer = Substituir se mais novo

# draft
clashes_side_file = arquivo

# draft
clashes_side_file_at = arquivo, { $time }

# draft
clashes_side_folder = pasta

# draft
clashes_side_folder_at = pasta, { $time }

# draft
clashes_side_size = { $size }

# draft
clashes_side_size_at = { $size }, { $time }

# draft
clashes_sides = Seu: { $yours } — No destino: { $theirs }

# draft
clashes_sides_theirs_newer = Seu: { $yours } — No destino: { $theirs } · mais novo

# draft
clashes_sides_yours_newer = Seu: { $yours } · mais novo — No destino: { $theirs }

# draft
clashes_skip = Pular

# draft
clashes_title = { $count ->
        [one] { $count } nome já em { $folder }
       *[other] { $count } nomes já em { $folder }
    }

# draft
clipboard_unread = Não foi possível ler a área de transferência: tente de novo

# draft
clipboard_all_gone = Os itens copiados não existem mais

# draft
clipboard_nothing_to_paste = Nada para colar

# draft
clipboard_some_gone = { $count ->
        [one] { $count } item copiado não existe mais
       *[other] { $count } itens copiados não existem mais
    }

# draft
clipboard_unreachable = { $count ->
        [one] A área de transferência tem { $count } item { $scheme }, que o Skwir não alcança
       *[other] A área de transferência tem { $count } itens { $scheme }, que o Skwir não alcança
    }

# draft
clipboard_unreachable_remote = { $count ->
        [one] A área de transferência tem { $count } item remoto que o Skwir não alcança
       *[other] A área de transferência tem { $count } itens remotos que o Skwir não alcança
    }

# draft
code_preview_folded = … { $count ->
        [one] { $count } linha
       *[other] { $count } linhas
    }

# draft
commands_about = Sobre o Skwir

# draft
commands_about_description = Mostrar a versão e a licença do Skwir, e o sistema em que ele roda

# draft
commands_accept = Confirmar

# draft
commands_accept_description = Responder sim à pergunta feita

# draft
commands_activity = Atividade

# draft
commands_activity_cancel_all = Cancelar todas as operações

# draft
commands_activity_cancel_all_description = Cancelar toda operação em andamento e toda operação que aguarda a vez: o que cada uma fez fica, desfazível, e o que ficou pela metade é desfeito

# draft
commands_activity_description = Abrir a Atividade acima da faixa no rodapé, com o teclado, ou recolhê-la quando ela tiver o teclado: o que roda, com Pausar e Cancelar, o que aguarda, e o que terminou nesta sessão que o Histórico de desfazer não guarda (o que falhou, foi cancelado ou não pode ser desfeito, e respostas que não são de operação alguma), com Tentar de novo ou Desfazer. Ela fica aberta até ser recolhida, e abre sozinha quando uma operação pedida na janela demora (Abrir a Atividade depois de, 1,5 s por padrão) (ADR-114)

# draft
commands_activity_earlier = Mostrar os Anteriores na Atividade

# draft
commands_activity_earlier_description = Desdobrar os Anteriores no pé da Atividade, ou recolhê-los de novo: o que terminou nesta sessão que o Histórico de desfazer não guarda

# draft
commands_activity_pause_all = Pausar todas as operações

# draft
commands_activity_pause_all_description = Pausar toda operação em andamento, ou retomar todas quando todas estiverem pausadas; o que aguarda continua aguardando

# draft
commands_agent_copies = para um agente, { $command } copia por ui.preview_copy, que pergunta ao usuário primeiro

# draft
commands_agent_follows_label = para um agente, { $command } segue um link pelo alvo (`link`), não por um rótulo digitado

# draft
commands_agent_opens_address = para um agente, { $command } abre um endereço por ui.open_url, que pergunta ao usuário primeiro

# draft
commands_ask = Pedir uma linha de texto

# draft
commands_ask_description = Pedir ao usuário uma linha de texto e rodar um comando com ela

# draft
commands_choose = Pedir uma escolha

# draft
commands_choose_description = Pedir ao usuário que escolha entre opções, dadas ou listadas por um comando, e rodar a escolhida

# draft
commands_choose_option = Alternar a opção

# draft
commands_choose_option_description = Alternar a opção da escolha (Sempre usar para…)

# draft
commands_chooser_accept = Responder ao diálogo

# draft
commands_chooser_accept_description = Em uma janela que responde ao diálogo Abrir ou Salvar de outro programa: escolher o que está selecionado, ou o nome digitado na pasta mostrada, como o programa pediu

# draft
commands_chooser_cancel = Cancelar o diálogo

# draft
commands_chooser_cancel_description = Em uma janela que responde ao diálogo Abrir ou Salvar de outro programa: não escolher nada, e fechar a janela

# draft
commands_chooser_choice = Definir uma escolha do diálogo

# draft
commands_chooser_choice_description = Em uma janela que responde ao diálogo de outro programa: definir a escolha `id` como `value`, verdadeiro ou falso para um interruptor, o id de uma opção para uma lista

# draft
commands_chooser_clear_folders = Limpar as Pastas recentes

# draft
commands_chooser_filter = Mostrar os arquivos de um filtro

# draft
commands_chooser_filter_description = Em uma janela que responde ao diálogo de outro programa: mostrar os arquivos do filtro `index` do programa (a partir de 0), ou todos os arquivos sem ele

# draft
commands_chooser_forget_folders = Esquecer onde o programa escolheu

# draft
commands_chooser_forget_folders_description = Em uma janela que responde ao diálogo de outro programa: tirar `folder` das pastas em que esse programa escolheu por último, ou todas sem ele (sem nenhuma restante, o próximo diálogo dele começa como o de um programa que nunca escolheu em lugar algum); com `restore`, recolocar as pastas dadas, mais recentes primeiro, e quando ele escolheu por último (`used`), como o Desfazer de tirar `folder` (ou todas) faz, com o Refazer dele tirando de novo; `undo` diz que é um Desfazer, dito com Refazer

# draft
commands_chooser_last_window = Ir para a pasta da última janela

# draft
commands_chooser_last_window_description = Em uma janela que responde ao diálogo Abrir ou Salvar de outro programa: ir para a pasta da janela usada por último, a primeira em Abas do Skwir na barra lateral; Voltar vai para onde ela estava

# draft
commands_close_window = Fechar janela

# draft
commands_close_window_description = Fechar esta janela e suas abas, que Reabrir aba fechada traz de volta; a última janela fecha como o botão de fechar dela faz, o que roda continuando sem ela

# draft
commands_columns = Mostrar ou ocultar uma coluna

# draft
commands_columns_description = Mostrar ou ocultar uma das colunas de detalhe da lista

# draft
commands_columns_reset = Restaurar as larguras das colunas

# draft
commands_columns_reset_description = Dar às colunas de detalhe da lista, e às da visualização em colunas, as larguras padrão

# draft
commands_compare_copied = Comparar com o copiado

# draft
commands_compare_copied_description = Dizer se a área de transferência tem um texto (um checksum que uma página de download dá, uma palavra dele ou todas), ignorando maiúsculas e minúsculas

# draft
commands_contents_pin = Pré-visualização: manter o sumário aberto

# draft
commands_contents_pin_description = Manter o sumário aberto ao lado do que é lido, o conteúdo estreitado, ou deixar que escolher uma parte o feche

# draft
commands_context_menu = Abrir o menu

# draft
commands_context_menu_description = Abrir o menu da seleção, ou da pasta mostrada

# draft
commands_copy_other = Copiar para o outro painel

# draft
commands_copy_other_description = Copiar a seleção para o que o outro painel mostra

# draft
commands_copy_text = Copiar

# draft
commands_copy_text_description = Pôr um texto na área de transferência

# draft
commands_create_here = Novo aqui…

# draft
commands_create_here_description = Criar o que o local cria (uma etiqueta na pasta de uma etiqueta)

# draft
commands_cursor = Mover o cursor

# draft
commands_cursor_description = Mover o cursor da lista de arquivos (`to`), e com ele a seleção como `step` diz

# draft
commands_cursor_extend_to = { $to ->
        [up] Estender a seleção para cima
        [down] Estender a seleção para baixo
        [left] Estender a seleção para a esquerda
        [right] Estender a seleção para a direita
        [page_up] Estender a seleção uma página para cima
        [page_down] Estender a seleção uma página para baixo
        [half_page_up] Estender a seleção meia página para cima
        [half_page_down] Estender a seleção meia página para baixo
        [home] Estender a seleção até o primeiro item
        [end] Estender a seleção até o último item
        [here] Estender a seleção até o item sob o cursor
        [previous] Estender a seleção até o item anterior
       *[next] Estender a seleção até o próximo item
    }

# draft
commands_cursor_family_extend = Estender a seleção

# draft
commands_cursor_family_extend_paged = Estender a seleção uma página para cima ou para baixo

# draft
commands_cursor_family_go = Ir

# draft
commands_cursor_family_go_paged = Ir uma página para cima ou para baixo

# draft
commands_cursor_family_move = Mover o cursor

# draft
commands_cursor_family_move_paged = Mover o cursor uma página para cima ou para baixo

# draft
commands_cursor_family_select = Selecionar

# draft
commands_cursor_family_select_paged = Selecionar uma página para cima ou para baixo

# draft
commands_cursor_go_to = { $to ->
        [up] Ir para cima
        [down] Ir para baixo
        [left] Ir para a esquerda
        [right] Ir para a direita
        [page_up] Ir uma página para cima
        [page_down] Ir uma página para baixo
        [half_page_up] Ir meia página para cima
        [half_page_down] Ir meia página para baixo
        [home] Ir para o primeiro item
        [end] Ir para o último item
        [here] Ir para o item sob o cursor
        [previous] Ir para o item anterior
       *[next] Ir para o próximo item
    }

# draft
commands_cursor_move_to = { $to ->
        [up] Mover o cursor para cima
        [down] Mover o cursor para baixo
        [left] Mover o cursor para a esquerda
        [right] Mover o cursor para a direita
        [page_up] Mover o cursor uma página para cima
        [page_down] Mover o cursor uma página para baixo
        [half_page_up] Mover o cursor meia página para cima
        [half_page_down] Mover o cursor meia página para baixo
        [home] Mover o cursor para o primeiro item
        [end] Mover o cursor para o último item
        [here] Mover o cursor para o item sob o cursor
        [previous] Mover o cursor para o item anterior
       *[next] Mover o cursor para o próximo item
    }

# draft
commands_cursor_pick = Marcar ou desmarcar

# draft
commands_cursor_pick_description = Marcar ou desmarcar o item sob o cursor, como a marca do yazi, e depois ir para o próximo

# draft
commands_cursor_select_to = { $to ->
        [up] Selecionar para cima
        [down] Selecionar para baixo
        [left] Selecionar para a esquerda
        [right] Selecionar para a direita
        [page_up] Selecionar uma página para cima
        [page_down] Selecionar uma página para baixo
        [half_page_up] Selecionar meia página para cima
        [half_page_down] Selecionar meia página para baixo
        [home] Selecionar até o primeiro item
        [end] Selecionar até o último item
        [here] Selecionar só o item sob o cursor
        [previous] Selecionar até o item anterior
       *[next] Selecionar até o próximo item
    }

# draft
commands_cursor_toggle = Selecionar ou desselecionar

# draft
commands_cursor_toggle_description = Selecionar ou desselecionar o item sob o cursor

# draft
commands_dismiss = Cancelar

# draft
commands_dismiss_description = Responder não à pergunta feita

# draft
commands_dismiss_floating_panel = Fechar o painel sobre os arquivos

# draft
commands_dismiss_floating_panel_description = Fechar a barra lateral, ou então o painel da pré-visualização, quando está sobre os arquivos, e devolver o teclado ao painel ativo

# draft
commands_family_preview_page = Pré-visualização: virar a página

# draft
commands_family_preview_zoom = Pré-visualização: zoom

# draft
commands_family_text_size = Tamanho do texto

# draft
commands_family_zoom = Zoom

# draft
commands_field_complete = Aceitar o que o campo oferece

# draft
commands_field_complete_description = Entre o que o campo em que se digita oferece conforme continua (um marcador começado, um sinal), mover o destaque por `step`, aceitar o item que `group` e `item` nomeiam, ou o aceso: ele toma o lugar da parte digitada (ADR-137)

# draft
commands_field_edit = Editar o texto do campo

# draft
commands_field_edit_description = Fazer no texto do campo que tem o teclado o que uma linha do menu dele faz (`edit`: undo, redo, cut, copy, paste, delete, select_all), como as teclas dele fazem

# draft
commands_field_reference = O que o campo aceita

# draft
commands_field_reference_description = Mostrar embaixo do campo em que se digita o que ele aceita: seus marcadores, termos ou sinais, cada um com o que significa e dá aqui, uma linha aceita escrita onde está o cursor (ADR-137); mostrado, F1 mostra as teclas do local. O campo de endereço diz isso no cartão dele; `field` (o `?` dele) liga e desliga isso

# draft
commands_file_chooser_list = O que responde aos diálogos abrir e salvar

# draft
commands_file_chooser_list_description = O que responde aos diálogos Abrir e Salvar de outros programas, como Configurações lista: os back ends do portal do desktop instalados para eles, cada um com o `dialogs.choose` que o escolhe, e o que a configuração dele nomeia. Responde de memória

# draft
commands_file_chooser_put_back = Recolocar o que respondia aos diálogos abrir e salvar

# draft
commands_file_chooser_put_back_description = Recolocar a configuração de portal do usuário como era antes da escolha `done` (o que o Desfazer de `dialogs.choose` roda, a partir da notificação dele), só enquanto o arquivo mantém o que essa escolha escreveu

# draft
commands_file_chooser_set = Escolher o que responde aos diálogos abrir e salvar

# draft
commands_file_chooser_set_description = Nomear `portal` (um back end do portal do desktop, pelo nome do arquivo .portal dele; vazio para nenhum) para os diálogos Abrir e Salvar de outros programas na configuração de portal do usuário, as outras linhas dela mantidas; vale quando o portal começar de novo. A notificação oferece Desfazer

# draft
commands_filter = Filtrar…

# draft
commands_filter_description = Filtrar a pasta mostrada a partir do campo de endereço conforme se digita, as subpastas deixadas de fora, começando de `text` quando dado; o que se digita ali é procurado só na pasta

# draft
commands_find = Encontrar um nome…

# draft
commands_find_description = Encontrar um nome no painel conforme se digita, depois do cursor ou antes dele

# draft
commands_find_next = Encontrar o próximo nome

# draft
commands_find_next_description = Encontrar de novo o nome procurado por último, depois do cursor (ou antes dele)

# draft
commands_focus_address = Focar a barra de endereço

# draft
commands_focus_address_description = Editar o caminho do painel ativo

# draft
commands_focus_next_part = Focar a próxima parte da janela

# draft
commands_focus_next_part_description = Dar o teclado à próxima parte da janela mostrada: a barra lateral, os arquivos, a pré-visualização

# draft
commands_focus_other_pane = Focar o outro painel

# draft
commands_focus_other_pane_description = Dar o teclado ao outro painel da divisão

# draft
commands_focus_pane = Focar a lista de arquivos

# draft
commands_focus_pane_description = Dar o teclado ao painel ativo

# draft
commands_focus_player = Focar o reprodutor

# draft
commands_focus_player_description = Dar o teclado ao reprodutor fixado, senão ao da pré-visualização; a partir do reprodutor, voltar aos arquivos

# draft
commands_focus_preview = Focar a pré-visualização

# draft
commands_focus_preview_description = Dar o teclado à pré-visualização, ligada se estiver desligada; a partir dela, voltar aos arquivos

# draft
commands_focus_sidebar = Focar a barra lateral

# draft
commands_focus_sidebar_description = Dar o teclado à barra lateral

# draft
commands_focus_timeline = Focar a linha do tempo

# draft
commands_focus_timeline_description = Dar o teclado à linha do tempo, aberta se estiver fechada; a partir dela, voltar aos arquivos

# draft
commands_folders_hide = Ocultar das Pastas

# draft
commands_form_complete = Completar a pasta

# draft
commands_form_complete_description = Completar a pasta digitada no Salvar como de um diálogo: a pasta acesa na lista dela, senão o começo que as pastas que a completam compartilham, senão a primeira delas, o nome mantido

# draft
commands_form_up = Pasta acima

# draft
commands_form_up_description = No Salvar como de um diálogo, a pasta acima da digitada, o nome mantido

# draft
commands_full_width = Alternar a leitura em largura total

# draft
commands_full_width_description = Ler o texto por todo o painel

# draft
commands_fullscreen_controls = Tela cheia: controles

# draft
commands_fullscreen_controls_description = Mostrar ou ocultar a barra sobre a pré-visualização na tela inteira

# draft
commands_fullscreen_step = Tela cheia: próximo

# draft
commands_fullscreen_step_description = Na tela inteira, mostrar a próxima ou a anterior imagem do painel, ou virar a página

# draft
commands_give_other = Enviar para o outro painel…

# draft
commands_give_other_description = Perguntar o que a seleção faz no que o outro painel mostra, como uma soltura pergunta: mover, copiar ou criar um link ali, ou o que um plugin oferece (extrair um compactado)

# draft
commands_grammar_choose = Escolher a gramática de uma linguagem

# draft
commands_grammar_choose_description = Colorir `language` (o nome dele em minúsculas) com `grammar`: auto (como o automático usa), bat, plain, ou onde a gramática tree-sitter dele foi encontrada (skwir, tree-sitter, zed, helix, neovim, system, emacs)

# draft
commands_grammar_folders = Onde as gramáticas foram procuradas

# draft
commands_grammar_folders_description = Onde as gramáticas tree-sitter foram procuradas quando encontradas por último: o que quase foi encontrado, cada um dizendo o que fazer, depois cada pasta lida e as linguagens que ela tinha

# draft
commands_grid_caption = Mostrar ou ocultar uma legenda da grade

# draft
commands_grid_caption_description = Dizer uma legenda embaixo de cada nome na grade, ou deixar de dizer: as etiquetas dele ou um dos detalhes da lista, conforme a configuração (ui.grid_caption_tags, ui.grid_caption_size…)

# draft
commands_grid_fill = Alternar miniaturas preenchidas

# draft
commands_grid_fill_description = Recortar as miniaturas da grade para preencher a caixa

# draft
commands_grid_pack_folders = Alternar grupos de pastas lado a lado

# draft
commands_grid_pack_folders_description = Deixar grupos pequenos de pastas dividirem uma linha da grade

# draft
commands_history_menu = Voltar: histórico…

# draft
commands_history_menu_description = Listar o histórico atrás de Voltar, ou à frente de Avançar

# draft
commands_inspect = Ação da pré-visualização

# draft
commands_inspect_description = Fazer algo em uma pré-visualização estruturada (`action`: search, copy, outline, source, hex…)

# draft
commands_jump = Ir para…

# draft
commands_jump_description = Digitar no campo de endereço, os locais a que se vai oferecidos primeiro

# draft
commands_key_about_close = Fechar Sobre

# draft
commands_key_actions_down = Ir para a ação abaixo

# draft
commands_key_actions_first = Ir para a primeira ação

# draft
commands_key_actions_last = Ir para a última ação

# draft
commands_key_actions_left = Ir para a tecla à esquerda

# draft
commands_key_actions_open = Alterar a tecla, ou adicionar uma

# draft
commands_key_actions_page_down = Ir uma página para baixo nas ações

# draft
commands_key_actions_page_up = Ir uma página para cima nas ações

# draft
commands_key_actions_remove = Remover a tecla

# draft
commands_key_actions_right = Ir para a tecla à direita

# draft
commands_key_actions_up = Ir para a ação acima

# draft
commands_key_adjust_least = O mínimo

# draft
commands_key_adjust_less = Menos, ou a escolha anterior

# draft
commands_key_adjust_more = Mais, ou a próxima escolha

# draft
commands_key_adjust_most = O máximo

# draft
commands_key_adjust_much_less = Muito menos

# draft
commands_key_adjust_much_more = Muito mais

# draft
commands_key_bar_first = Primeira barra

# draft
commands_key_bar_last = Última barra

# draft
commands_key_bar_next = Próxima barra

# draft
commands_key_bar_next_too = Escolher também a próxima barra

# draft
commands_key_bar_previous = Barra anterior

# draft
commands_key_bar_previous_too = Escolher também a barra anterior

# draft
commands_key_bars_earlier = Barras anteriores

# draft
commands_key_bars_later = Barras posteriores

# draft
commands_key_bars_to_first = Escolher as barras até a primeira

# draft
commands_key_bars_to_last = Escolher as barras até a última

# draft
commands_key_case_next = Próximo formato de caixa

# draft
commands_key_case_previous = Formato anterior de caixa

# draft
commands_key_exclusions_down = Ir para a pasta abaixo

# draft
commands_key_exclusions_first = Ir para a primeira categoria

# draft
commands_key_exclusions_last = Ir para a última pasta

# draft
commands_key_exclusions_left = Recolher a categoria, ou ir para ela

# draft
commands_key_exclusions_menu = Abrir o menu da pasta

# draft
commands_key_exclusions_open = Alternar o interruptor ou a marca

# draft
commands_key_exclusions_page_down = Ir uma página para baixo nas pastas

# draft
commands_key_exclusions_page_up = Ir uma página para cima nas pastas

# draft
commands_key_exclusions_remove = Remover a pasta que você adicionou

# draft
commands_key_exclusions_right = Desdobrar a categoria

# draft
commands_key_exclusions_up = Ir para a pasta acima

# draft
commands_key_fullscreen_next = Tela cheia: próxima imagem ou página

# draft
commands_key_fullscreen_previous = Tela cheia: imagem ou página anterior

# draft
commands_key_in_menu = Uma tecla em um menu

# draft
commands_key_in_settings = Uma tecla nas configurações

# draft
commands_key_inspect_back = Fechar o arquivo mostrado

# draft
commands_key_inspect_end = Rolar até o fim

# draft
commands_key_inspect_fold = Recolher a pasta, ou ir para ela

# draft
commands_key_inspect_larger = Pré-visualização: texto maior

# draft
commands_key_inspect_links_close = Parar de rotular os links

# draft
commands_key_inspect_next = Próximo arquivo

# draft
commands_key_inspect_page_down = Rolar uma página para baixo

# draft
commands_key_inspect_page_up = Rolar uma página para cima

# draft
commands_key_inspect_previous = Arquivo anterior

# draft
commands_key_inspect_reset = Pré-visualização: texto no tamanho dele

# draft
commands_key_inspect_scroll_down = Rolar para baixo

# draft
commands_key_inspect_scroll_up = Rolar para cima

# draft
commands_key_inspect_smaller = Pré-visualização: texto menor

# draft
commands_key_inspect_start = Rolar até o começo

# draft
commands_key_inspect_unfold = Desdobrar a pasta

# draft
commands_key_list_left = Anterior na linha

# draft
commands_key_list_next = Próximo na lista

# draft
commands_key_list_page_down = Uma página para baixo na lista

# draft
commands_key_list_page_up = Uma página para cima na lista

# draft
commands_key_list_previous = Anterior na lista

# draft
commands_key_list_right = Próximo na linha

# draft
commands_key_map_down = Mapa: mover para baixo

# draft
commands_key_map_left = Mapa: mover para a esquerda

# draft
commands_key_map_next = Mapa: próximo local

# draft
commands_key_map_previous = Mapa: local anterior

# draft
commands_key_map_right = Mapa: mover para a direita

# draft
commands_key_map_up = Mapa: mover para cima

# draft
commands_key_media_mute = Silenciar ou reativar o som

# draft
commands_key_media_play = Reproduzir ou pausar

# draft
commands_key_media_volume_down = Baixar o volume

# draft
commands_key_media_volume_up = Aumentar o volume

# draft
commands_key_model_move_down = Modelo: mover para baixo

# draft
commands_key_model_move_left = Modelo: mover para a esquerda

# draft
commands_key_model_move_right = Modelo: mover para a direita

# draft
commands_key_model_move_up = Modelo: mover para cima

# draft
commands_key_model_turn_down = Modelo: girar para baixo

# draft
commands_key_model_turn_left = Modelo: girar para a esquerda

# draft
commands_key_model_turn_right = Modelo: girar para a direita

# draft
commands_key_model_turn_up = Modelo: girar para cima

# draft
commands_key_offer_next = Próximo do que o campo oferece

# draft
commands_key_offer_previous = Anterior do que o campo oferece

# draft
commands_key_open_named = Abrir o arquivo nomeado

# draft
commands_key_pick = Marcar ou desmarcar

# draft
commands_key_pick_advance = Marcar ou desmarcar, e depois ir para o próximo

# draft
commands_key_player_back = Reprodutor: voltar cinco segundos

# draft
commands_key_player_forward = Reprodutor: avançar cinco segundos

# draft
commands_key_player_fullscreen = Reprodutor: tela cheia

# draft
commands_key_player_mute = Reprodutor: silenciar ou reativar

# draft
commands_key_player_next = Reprodutor: próxima faixa

# draft
commands_key_player_previous = Reprodutor: faixa anterior

# draft
commands_key_player_volume_down = Reprodutor: baixar o volume

# draft
commands_key_player_volume_up = Reprodutor: aumentar o volume

# draft
commands_key_preview_down = Pré-visualização: rolar para baixo

# draft
commands_key_preview_left = Pré-visualização: rolar para a esquerda, ou a página ou imagem anterior

# draft
commands_key_preview_next_track = Pré-visualização: próxima faixa

# draft
commands_key_preview_previous_track = Pré-visualização: faixa anterior

# draft
commands_key_preview_right = Pré-visualização: rolar para a direita, ou a próxima página ou imagem

# draft
commands_key_preview_up = Pré-visualização: rolar para cima

# draft
commands_key_record_down = Mover o registro para baixo

# draft
commands_key_record_up = Mover o registro para cima

# draft
commands_key_review_next = Próxima escolha

# draft
commands_key_review_previous = Escolha anterior

# draft
commands_key_search_contents = Pesquisar no conteúdo…

# draft
commands_key_search_everywhere = Pesquisar em tudo

# draft
commands_key_settings_page_next = Próxima página

# draft
commands_key_settings_page_previous = Página anterior

# draft
commands_key_sidebar_down = Ir para o local abaixo

# draft
commands_key_sidebar_first = Ir para o primeiro local

# draft
commands_key_sidebar_last = Ir para o último local

# draft
commands_key_sidebar_left = Ir para o grupo dele, ou recolher o grupo

# draft
commands_key_sidebar_menu = Abrir o menu dele

# draft
commands_key_sidebar_move_down = Mover para baixo

# draft
commands_key_sidebar_move_up = Mover para cima

# draft
commands_key_sidebar_open = Abrir o local, ou recolher o grupo

# draft
commands_key_sidebar_remove = Remover ou ocultá-lo

# draft
commands_key_sidebar_rename = Renomeá-lo

# draft
commands_key_sidebar_right = Desdobrar o grupo, ou entrar nele

# draft
commands_key_sidebar_tab = Abrir o local em uma nova aba

# draft
commands_key_sidebar_up = Ir para o local acima

# draft
commands_key_submenu_back = Voltar do submenu

# draft
commands_key_submenu_change_value = Alterar o valor no submenu

# draft
commands_key_submenu_first = Primeiro no submenu

# draft
commands_key_submenu_last = Último no submenu

# draft
commands_key_submenu_next = Próximo no submenu

# draft
commands_key_submenu_next_value = Próximo valor no submenu

# draft
commands_key_submenu_open = Abrir o submenu

# draft
commands_key_submenu_previous = Anterior no submenu

# draft
commands_key_submenu_previous_value = Valor anterior no submenu

# draft
commands_key_terminal_page_down = Terminal: uma página para baixo

# draft
commands_key_terminal_page_up = Terminal: uma página para cima

# draft
commands_key_terminal_paste_primary = Terminal: colar o texto selecionado por último

# draft
commands_key_view_buttons = Escolher os botões da linha: os das visualizações, Subir

# draft
commands_key_viewer_next = Visualizador: próximo arquivo

# draft
commands_key_viewer_previous = Visualizador: arquivo anterior

# draft
commands_key_volume_down = Volume: baixar

# draft
commands_key_volume_highest = Volume: máximo

# draft
commands_key_volume_lowest = Volume: mínimo

# draft
commands_key_volume_up = Volume: aumentar

# draft
commands_languages = Linguagens e suas gramáticas

# draft
commands_languages_description = As linguagens para as quais uma gramática foi encontrada ou adicionada, como encontradas por último: os arquivos de cada uma e o que a colore, automático ou escolhido, com o que pode ser escolhido; as gramáticas combinadas de duas fontes verificadas primeiro

# draft
commands_layout = Organizar a janela

# draft
commands_layout_description = Para onde vão os painéis divididos, a pré-visualização e um arquivo de um compactado

# draft
commands_list_move = Próximo na lista

# draft
commands_list_move_description = Mover-se na lista em que se digita (a paleta, uma escolha, Ir para, o editor de etiquetas, as sugestões do endereço) ou que se responde (os nomes que uma cópia achou em uso): as linhas dão a volta nas pontas, ou uma página, ou até uma ponta

# draft
commands_map_open = Mapa: abrir no Maps

# draft
commands_map_open_description = Abrir o local mostrado nos mapas do desktop

# draft
commands_map_pan = Mapa: deslocar

# draft
commands_map_pan_description = Mover o mapa

# draft
commands_map_point = Mapa: próximo local

# draft
commands_map_point_description = Ir para o próximo local no mapa (ou o anterior), com o mapa centrado nele

# draft
commands_map_view_fit = Mapa: ajustar aos arquivos

# draft
commands_map_view_fit_description = Ajustar a visualização de mapa aos arquivos dela

# draft
commands_map_view_search_area = Mapa: pesquisar as imagens e os vídeos desta área

# draft
commands_map_view_search_area_description = Pesquisar as imagens e os vídeos tirados na área mostrada

# draft
commands_map_view_spread = Mapa: espalhar os arquivos de um local, ou agrupá-los

# draft
commands_map_view_spread_description = Espalhar os arquivos de um local, ou agrupá-los

# draft
commands_maximize_window = Maximizar janela

# draft
commands_maximize_window_description = Maximizar esta janela, ou devolver a ela o tamanho que tinha quando está maximizada

# draft
commands_media_autoplay = Reprodutor: reproduzir ao selecionar

# draft
commands_media_autoplay_description = Reproduzir o que está selecionado na hora

# draft
commands_media_continue = Reprodutor: quando uma faixa termina

# draft
commands_media_continue_description = O que toca quando uma faixa termina: nada, a próxima, ou uma aleatória

# draft
commands_media_control = Reprodutor: controlar

# draft
commands_media_control_description = Reproduzir, pausar, buscar ou definir o volume do que a pré-visualização reproduz

# draft
commands_media_escape = Reprodutor: sair

# draft
commands_media_escape_files_description = Sair da tela cheia, senão voltar aos arquivos

# draft
commands_media_keep_playing = Reprodutor: continuar tocando enquanto você navega

# draft
commands_media_keep_playing_description = Continuar tocando quando a seleção se move

# draft
commands_media_pin = Reprodutor: fixar ou soltar esta faixa

# draft
commands_media_pin_description = Manter o que toca tocando enquanto a seleção se move, ou soltá-lo

# draft
commands_media_play = Reprodutor: reproduzir a seleção

# draft
commands_media_play_description = Reproduzir o que está selecionado sem abrir a pré-visualização: músicas no reprodutor no pé do painel, as faixas selecionadas na ordem delas (as faixas de uma lista de reprodução no lugar dela, uma faixa sozinha com as da pasta em volta); um filme na pré-visualização rápida

# draft
commands_media_scrub = Reprodutor: arrastar a posição

# draft
commands_media_scrub_description = Arrastar a posição de reprodução

# draft
commands_media_step = Reprodutor: próxima faixa

# draft
commands_media_step_description = Selecionar a próxima faixa ou a anterior

# draft
commands_menu_activate = Executar o item

# draft
commands_menu_close = Fechar o menu

# draft
commands_menu_collapse = Sair do submenu, ou o valor anterior

# draft
commands_menu_down = Próximo item

# draft
commands_menu_expand = Abrir o submenu, ou o próximo valor

# draft
commands_menu_first = Primeiro item

# draft
commands_menu_last = Último item

# draft
commands_menu_up = Item anterior

# draft
commands_minimize_window = Minimizar janela

# draft
commands_minimize_window_description = Ocultar esta janela até que ela seja escolhida de novo

# draft
commands_mkdir_prompt = Nova pasta…

# draft
commands_mkdir_prompt_description = Pedir um nome e criar uma pasta na pasta mostrada

# draft
commands_model_pan = Modelo: mover

# draft
commands_model_pan_description = Mover a visualização do modelo 3D mostrado, em passos para a direita (dx) e para baixo (dy)

# draft
commands_model_perspective = Modelo: perspectiva

# draft
commands_model_perspective_description = Desenhar modelos 3D em perspectiva, com as partes mais próximas maiores, ou não

# draft
commands_model_smooth = Modelo: sombreamento suave

# draft
commands_model_smooth_description = Sombrear modelos 3D suavemente entre as faces, ou cada face plana

# draft
commands_model_turn = Modelo: girar

# draft
commands_model_turn_description = Girar em torno do modelo 3D mostrado, em passos para a direita (dx) e para baixo (dy)

# draft
commands_models_list = Modelos não usados

# draft
commands_models_list_description = Os modelos neste computador que nenhum plugin ativado usa, como Configurações › IA os lista: de cada um, o id, o nome, o que faz, o tamanho em bytes e de quem é a pasta em que está (`place`: own, system ou package). Um modelo que um plugin ativado usa aparece ali, na linha do próprio plugin

# draft
commands_models_remove = Remover um modelo

# draft
commands_models_remove_description = Excluir um modelo da pasta de dados do Skwir, pelo id como `packs.list` ou a lista própria de um plugin em Configurações › IA o lista; o plugin que o usa o libera primeiro. Nunca um modelo que o sistema ou um pacote instalou, nem um que esteja sendo baixado

# draft
commands_move_other = Mover para o outro painel

# draft
commands_move_other_description = Mover a seleção para o que o outro painel mostra

# draft
commands_new_file_prompt = Novo arquivo…

# draft
commands_new_file_prompt_description = Pedir um nome e criar um arquivo vazio (uma pasta para um nome terminado em /)

# draft
commands_note = Nota

# draft
commands_note_description = Fechar uma nota de livro, ou ir até onde ela está

# draft
commands_omnibox_complete = Completar

# draft
commands_omnibox_complete_description = Completar o que está digitado no campo de endereço: com a parte que os nomes correspondentes compartilham, senão com a sugestão destacada; uma pasta completada é então listada

# draft
commands_omnibox_forget = Esquecer a sugestão

# draft
commands_omnibox_forget_description = Esquecer a pesquisa recente destacada nas sugestões do campo de endereço

# draft
commands_omnibox_scopes = Onde pesquisar

# draft
commands_omnibox_scopes_description = Listar os escopos em que as palavras do campo de endereço podem pesquisar, ou fechar a lista

# draft
commands_omnibox_submit = Ir

# draft
commands_omnibox_submit_description = Executar a sugestão do endereço, pesquisar a pasta pessoal ou abrir o arquivo que ele nomeia

# draft
commands_open_url = Abrir um endereço

# draft
commands_open_url_description = Abrir um endereço (http, https, mailto) com o aplicativo do ambiente

# draft
commands_palette = Paleta de comandos

# draft
commands_palette_description = Encontrar um comando e executá-lo

# draft
commands_parents_menu = Pastas acima…

# draft
commands_parents_menu_description = Listar as pastas acima da primeira da trilha, da raiz para baixo

# draft
commands_peek = Espiar

# draft
commands_peek_close = Fechar a espiada

# draft
commands_peek_close_description = Fechar a pré-visualização grande

# draft
commands_peek_description = Ver o arquivo sob o cursor em uma pré-visualização grande, que se fecha quando isto roda de novo ou quando sua tecla, mantida, é solta

# draft
commands_peek_header = Cabeçalho na espiada e no visualizador

# draft
commands_peek_header_description = Mostrar ou esconder o cabeçalho da espiada e do visualizador, com os botões que ele tem

# draft
commands_plan_cancel = Parar de calcular

# draft
commands_plan_cancel_description = Abandonar o plano sendo calculado para o que foi pedido (Escape enquanto ele dura): sua resposta é esquecida, e o que esperava por ele segue

# draft
commands_player = Reprodutor

# draft
commands_player_description = Pedir ao que toca, o reprodutor fixado senão o da pré-visualização, o que `request` diz: `play`, `pause`, `play_pause`, `next`, `previous`, `stop`, `seek_by` alguns segundos…

# draft
commands_player_volume = Reprodutor: volume

# draft
commands_player_volume_description = Alterar o volume do reprodutor fixado

# draft
commands_preview_close = Pré-visualização: fechar

# draft
commands_preview_close_description = Fechar a espiada ou ocultar a pré-visualização no painel lateral

# draft
commands_preview_contents = Pré-visualização: sumário

# draft
commands_preview_contents_description = Mostrar ou ocultar o sumário: o de um documento, os títulos de uma pré-visualização estruturada

# draft
commands_preview_copy = Pré-visualização: copiar

# draft
commands_preview_copy_description = Copiar o texto selecionado, senão o que está selecionado (um bloco), senão tudo o que a pré-visualização mostra

# draft
commands_preview_copy_path = Pré-visualização: copiar caminho

# draft
commands_preview_copy_path_description = Copiar o caminho do arquivo mostrado

# draft
commands_preview_find = Pré-visualização: localizar texto

# draft
commands_preview_find_close = Pré-visualização: fechar a busca

# draft
commands_preview_find_close_description = Fechar o campo de busca da pré-visualização

# draft
commands_preview_find_description = Localizar texto no que a pré-visualização mostra

# draft
commands_preview_fullscreen = Pré-visualização: tela cheia

# draft
commands_preview_fullscreen_description = Mostrar a pré-visualização na tela inteira (uma imagem, páginas, texto, um filme), ou sair

# draft
commands_preview_goto = Pré-visualização: ir para página ou capítulo…

# draft
commands_preview_goto_description = Digitar a página a mostrar, ou um capítulo do livro

# draft
commands_preview_header = Cabeçalho acima da pré-visualização

# draft
commands_preview_header_description = Mostrar ou esconder o ícone, o nome, o tipo, o tamanho, a data, a avaliação e as etiquetas do arquivo acima do painel de pré-visualização

# draft
commands_preview_invoke = Pré-visualização: executar com o que é mostrado

# draft
commands_preview_invoke_description = Executar `command` com o arquivo que a pré-visualização mostra, a página em que está (`page`) e o que está selecionado nele (`selection`) acrescentados aos seus `args`: o que os itens de plugin do menu da pré-visualização e suas teclas ali executam

# draft
commands_preview_match = Pré-visualização: próxima ocorrência

# draft
commands_preview_match_description = Ir para a próxima ou a anterior ocorrência do que a busca procura

# draft
commands_preview_menu = Menu da pré-visualização

# draft
commands_preview_menu_description = Abrir ou fechar um dos menus da pré-visualização

# draft
commands_preview_open_external = Pré-visualização: abrir externamente

# draft
commands_preview_open_external_description = Abrir o arquivo mostrado com o aplicativo do ambiente

# draft
commands_preview_page = Pré-visualização: próxima página

# draft
commands_preview_page_description = Avançar ou voltar uma página, uma seção ou um capítulo

# draft
commands_preview_scroll = Pré-visualização: rolar

# draft
commands_preview_scroll_description = Mover o que a pré-visualização mostra um passo para cima, para baixo ou para o lado; onde couber, Esquerda e Direita vão para a página ou seção anterior ou seguinte, e em tela cheia para a imagem

# draft
commands_preview_seek = Pré-visualização: avançar

# draft
commands_preview_seek_description = Avançar ou voltar segundos no que está tocando

# draft
commands_preview_select_all = Pré-visualização: selecionar tudo

# draft
commands_preview_select_all_description = Selecionar todo o texto que a pré-visualização mostra

# draft
commands_preview_zoom = Pré-visualização: zoom

# draft
commands_preview_zoom_description = Ampliar ou reduzir o que a pré-visualização mostra (uma imagem, uma página, um mapa, um modelo), ou aumentar ou diminuir o texto do que ela lê (um livro, um documento)

# draft
commands_printed_pages = Números de página impressos

# draft
commands_printed_pages_description = Contar as páginas de um livro como impressas, onde ele as lista

# draft
commands_properties = Propriedades

# draft
commands_properties_count = Propriedades: contar o que as pastas contêm

# draft
commands_properties_count_description = Contar o tamanho, o espaço ocupado, os arquivos e as pastas do que as Propriedades mostram (a seleção, com vários selecionados), ou parar a contagem com `stop`

# draft
commands_properties_description = Mostrar ou ocultar as propriedades da seleção (ou da pasta mostrada) no painel lateral, sobre a pré-visualização ou sozinhas; o painel permanece enquanto a pré-visualização é mostrada

# draft
commands_properties_fold = Propriedades: recolher um grupo

# draft
commands_properties_fold_description = Recolher um dos grupos das Propriedades, pela sua chave (`Checksums`, `Volume`…), ou expandi-lo, para todo item a partir de agora

# draft
commands_quick_filters = Alternar Filtros rápidos

# draft
commands_quick_filters_description = Mostrar os Filtros rápidos acima dos arquivos do painel ativo, onde quer que ele vá: suas categorias, anos e etiquetas, cada uma com quantos arquivos, uma escolha que filtra o painel até ser retirada

# draft
commands_quit = Sair

# draft
commands_quit_description = Sair, terminando o que roda sem a janela ou interrompendo-o

# draft
commands_reader_continuous = Documento: alternar rolagem contínua

# draft
commands_reader_continuous_description = Rolar as páginas de um documento como uma só, ou uma de cada vez

# draft
commands_reader_drag = Documento: alternar arrastar para mover a página

# draft
commands_reader_drag_description = Arrastar sobre o texto de uma página para mover a página, ou para selecionar o texto

# draft
commands_reader_link = Documento: seguir um link

# draft
commands_reader_link_description = Seguir um dos links de uma página

# draft
commands_reader_page = Documento: ir para página

# draft
commands_reader_page_cancel = Documento: sair do campo de página

# draft
commands_reader_page_cancel_description = Sair do campo de página como estava

# draft
commands_reader_page_description = Mostrar uma página do documento

# draft
commands_reader_page_submit = Documento: mostrar a página digitada

# draft
commands_reader_page_submit_description = Mostrar a página digitada

# draft
commands_reader_pointer = Documento: ponteiro

# draft
commands_reader_pointer_description = Um clique, um arrasto ou uma soltura em uma página de documento

# draft
commands_reader_search = Documento: pesquisar

# draft
commands_reader_search_description = Pesquisar em um documento o que o campo de busca contém

# draft
commands_rename_bulk_case = Alterar caixa

# draft
commands_rename_bulk_case_description = Escolher a próxima caixa que Renomear vários dá aos nomes, voltando à primeira depois da última; com um `delta`, avançar essa quantidade de caixas, parando na primeira ou na última

# draft
commands_rename_bulk_next = Próximo campo

# draft
commands_rename_bulk_next_description = Ir para o próximo campo de Renomear vários

# draft
commands_rename_bulk_prev = Campo anterior

# draft
commands_rename_bulk_prev_description = Ir para o campo anterior de Renomear vários

# draft
commands_rename_bulk_prompt = Renomear vários…

# draft
commands_rename_bulk_prompt_description = Renomear os itens selecionados juntos

# draft
commands_rename_prompt = Renomear…

# draft
commands_rename_prompt_description = Renomear o item selecionado, ou um local da barra lateral do modo como sua localização o renomeia

# draft
commands_restart = Reiniciar

# draft
commands_restart_description = Sair e iniciar o Skwir de novo, com suas janelas e abas como estão: depois de uma atualização, o que a conclui. Não enquanto houver operações em andamento

# draft
commands_reveal = Mostrar na pasta

# draft
commands_reveal_description = Mostrar um arquivo em sua pasta, em uma linha de sua pré-visualização

# draft
commands_review_apply = Aplicar o plano

# draft
commands_review_apply_description = Aplicar o plano em revisão

# draft
commands_review_cancel = Descartar o plano

# draft
commands_review_cancel_description = Descartar o plano em revisão

# draft
commands_review_choose = Próxima escolha

# draft
commands_review_choose_description = Nos nomes que uma cópia, uma movimentação ou um link encontrou ocupados: a próxima escolha da linha em que o teclado está, ou a anterior com um delta negativo

# draft
commands_review_name = Dar nome ao que é mantido

# draft
commands_review_name_description = Nos nomes que uma cópia, uma movimentação ou um link encontrou ocupados: digitar o nome sob o qual a linha em que o teclado está mantém o que chega, ao lado do que já está lá

# draft
commands_review_toggle = Manter ou deixar de fora a etapa

# draft
commands_review_toggle_description = Na revisão de um plano cujas etapas têm marcas: manter ou deixar de fora a etapa em que o teclado está; Aplicar aplica as etapas mantidas

# draft
commands_review_unsure_toggle = Manter ou deixar de fora as incertas

# draft
commands_review_unsure_toggle_description = Na revisão de um plano cujas etapas têm marcas: deixar de fora cada etapa de que o autor dela tem menos certeza que o limite do plano, ou manter todas quando nenhuma estiver mantida; o botão da revisão diz qual das duas coisas faz

# draft
commands_search = Pesquisar…

# draft
commands_search_chip = Menu da pílula de pesquisa

# draft
commands_search_chip_description = Abrir ou fechar o menu de uma pílula de pesquisa

# draft
commands_search_description = Pesquisar a pasta mostrada e suas subpastas a partir do campo de endereço, começando em `text` quando dado; o que está digitado ali é procurado abaixo da pasta

# draft
commands_select_group = Selecionar o grupo

# draft
commands_select_group_description = Selecionar os itens de um grupo que o painel desenha sob seu cabeçalho (ADR-130): o grupo `group`, contado a partir do primeiro cabeçalho, de 0, senão o do cursor; com `add`, ao lado do que está selecionado. O clique em um cabeçalho e o Selecionar estes de seu menu executam isto

# draft
commands_settings = Configurações…

# draft
commands_settings_adjust = Alterar o valor

# draft
commands_settings_close = Fechar as configurações

# draft
commands_settings_description = Abrir as configurações, em uma opção ou uma página

# draft
commands_settings_enter = Para dentro da página

# draft
commands_settings_exclusion = Tecla da página Exclusões

# draft
commands_settings_exclusion_description = Uma tecla na lista da página Exclusões: percorrer as categorias e suas pastas, recolher uma, alternar um interruptor ou uma marca, remover uma pasta que você adicionou, abrir o menu de uma pasta

# draft
commands_settings_exclusion_item = Item de menu da página Exclusões

# draft
commands_settings_exclusion_item_description = O que o menu de uma linha da página Exclusões faz: duplicar, editar, mover, redefinir ou remover uma pasta; renomear ou excluir uma de suas categorias, ou adicionar uma pasta a uma

# draft
commands_settings_key = Tecla da página Teclado

# draft
commands_settings_key_description = Uma tecla na lista de ações da página Teclado: percorrer as ações e suas teclas, alterar, adicionar ou remover uma

# draft
commands_settings_move = Mover o registro

# draft
commands_settings_next = Próximo controle

# draft
commands_settings_page = Próxima página

# draft
commands_settings_prev = Controle anterior

# draft
commands_settings_search = Pesquisar configurações

# draft
commands_shortcuts = Atalhos

# draft
commands_shortcuts_description = Listar as teclas de onde o teclado está

# draft
commands_sidebar_key = Tecla da barra lateral

# draft
commands_sidebar_key_description = Uma tecla na barra lateral: percorrer, abrir, mover, renomear ou remover seus locais

# draft
commands_sidebar_place = Organizar um local da barra lateral

# draft
commands_sidebar_place_description = Mover, renomear, mostrar ou ocultar um local que a barra lateral oferece

# draft
commands_sidebar_section = Organizar um grupo da barra lateral

# draft
commands_sidebar_section_description = Mover, mostrar, ocultar ou redefinir os grupos da barra lateral

# draft
commands_slideshow = Pré-visualização: apresentação

# draft
commands_slideshow_description = Reproduzir as imagens do painel uma após a outra em tela cheia, a partir da mostrada, ou pausar

# draft
commands_slideshow_pace = Apresentação: ritmo

# draft
commands_slideshow_pace_description = Quanto tempo uma apresentação mostra cada imagem, em segundos

# draft
commands_split = Dividir painel

# draft
commands_split_description = Dividir a janela em dois painéis, ou juntá-los

# draft
commands_subfolder_menu = Pastas dentro…

# draft
commands_subfolder_menu_description = Listar as pastas ou locais dentro de uma das pastas da trilha

# draft
commands_suggest = Sugestões de endereço

# draft
commands_suggest_description = O que o campo de endereço oferece para `text`: suas linhas, cada uma com sua seção, título, detalhe e a invocação que Enter executa, e os trechos com que o texto é desenhado

# draft
commands_tag_editor_apply = Aplicar etiquetas

# draft
commands_tag_editor_apply_description = Aplicar o que o editor de etiquetas alterou

# draft
commands_tags_prompt = Etiquetas…

# draft
commands_tags_prompt_description = Editar as etiquetas da seleção, ou dos arquivos nomeados

# draft
commands_terminal = Alternar terminal

# draft
commands_terminal_clear = Terminal: limpar o histórico

# draft
commands_terminal_clear_description = Esquecer as linhas roladas para fora acima da tela do terminal

# draft
commands_terminal_copy = Terminal: copiar

# draft
commands_terminal_copy_description = Copiar a seleção do terminal

# draft
commands_terminal_description = Mostrar ou ocultar o terminal

# draft
commands_terminal_escape = Terminal: Escape

# draft
commands_terminal_escape_description = Parar de rotular os links do terminal, ou enviar Escape ao programa que roda ali

# draft
commands_terminal_links = Terminal: seguir um link…

# draft
commands_terminal_links_description = Rotular os links do terminal para o teclado

# draft
commands_terminal_menu = Terminal: menu

# draft
commands_terminal_menu_description = Abrir o menu do terminal: copiar, colar, seus links

# draft
commands_terminal_page = Terminal: rolar

# draft
commands_terminal_page_description = Rolar o terminal por páginas

# draft
commands_terminal_paste = Terminal: colar

# draft
commands_terminal_paste_description = Colar no terminal

# draft
commands_terminal_paths = Terminal: digitar os caminhos da seleção

# draft
commands_terminal_paths_description = Digitar os caminhos dos arquivos selecionados no prompt do terminal, citados para o seu shell

# draft
commands_terminal_select_all = Terminal: selecionar tudo

# draft
commands_terminal_select_all_description = Selecionar tudo o que o terminal mostra e manteve

# draft
commands_text_continuous = Rolagem contínua de texto

# draft
commands_text_continuous_description = Ler um livro, um documento ou uma mensagem como uma coluna rolável, ou uma tela de cada vez

# draft
commands_text_size = Tamanho do texto

# draft
commands_text_size_description = Escrever uma parte da janela maior ou menor, um passo de cada vez, ou de volta a 100%: as visualizações de arquivos por padrão, senão a interface, a leitura ou o código, conforme sua configuração

# draft
commands_timeline = Linha do tempo

# draft
commands_timeline_bucket = Barras da linha do tempo

# draft
commands_timeline_bucket_description = O que cada barra da linha do tempo conta, um dia, uma semana, um mês ou um ano, enquanto o painel mostra o que mostra: por padrão o mais fino que mostra todas as datas

# draft
commands_timeline_cursor = Linha do tempo: ir para uma barra

# draft
commands_timeline_cursor_description = Mover a barra do teclado da linha do tempo, ou estender as barras escolhidas

# draft
commands_timeline_date = Linha do tempo: qual tempo

# draft
commands_timeline_date_description = Contar arquivos na linha do tempo por quando foram modificados, criados, abertos por último ou capturados (o relógio de uma foto ou de um vídeo)

# draft
commands_timeline_description = Mostrar ou ocultar a linha do tempo sob os arquivos do painel ativo, onde quer que ele vá: quando mudaram, uma barra para cada período, uma barra pressionada mostrando só os seus arquivos

# draft
commands_timeline_list = Linha do tempo: listar as barras escolhidas

# draft
commands_timeline_list_description = Mostrar os arquivos das barras escolhidas da linha do tempo

# draft
commands_timeline_measure = Linha do tempo: arquivos ou tamanho

# draft
commands_timeline_measure_description = Fazer as barras da linha do tempo tão altas quanto seu número de arquivos, ou quanto seu tamanho

# draft
commands_timeline_pan = Linha do tempo: mover ao longo

# draft
commands_timeline_pan_description = Mostrar as barras anteriores ou posteriores da linha do tempo, quando há muitas para mostrar de uma vez

# draft
commands_timeline_subtree = Linha do tempo: pastas dentro

# draft
commands_timeline_subtree_description = Contar também os arquivos das pastas dentro

# draft
commands_toggle_folders = Alternar árvore de pastas

# draft
commands_toggle_folders_description = Mostrar ou ocultar a árvore de pastas na barra lateral, ou escolher onde ela se desdobra: sob cada local ou em sua própria seção

# draft
commands_toggle_preview = Alternar pré-visualização

# draft
commands_toggle_preview_description = Mostrar ou ocultar a pré-visualização no painel lateral; o painel permanece enquanto as Propriedades são mostradas

# draft
commands_toggle_sidebar = Alternar barra lateral

# draft
commands_toggle_sidebar_description = Mostrar ou ocultar a barra lateral

# draft
commands_toolbar_activate = Pressionar o botão

# draft
commands_toolbar_activate_description = Pressionar o botão que está com o teclado

# draft
commands_toolbar_close = Fechar o menu

# draft
commands_toolbar_close_description = Fechar o menu aberto da barra de ferramentas

# draft
commands_toolbar_first = Primeira linha

# draft
commands_toolbar_first_description = Dar o teclado à primeira linha do menu aberto

# draft
commands_toolbar_last = Última linha

# draft
commands_toolbar_last_description = Dar o teclado à última linha do menu aberto

# draft
commands_toolbar_menu = Menu da barra de ferramentas

# draft
commands_toolbar_menu_description = Abrir ou fechar Mais, o menu Visualizar, a escolha dos botões de visualização, os planos de fundo da visualização de mapa, a ordem da visualização de jogos ou o Mais do reprodutor fixado (kind: more, view_options, view_buttons, map_backgrounds, games_sort, player)

# draft
commands_toolbar_next = Próximo botão

# draft
commands_toolbar_next_description = Dar o teclado ao próximo botão

# draft
commands_toolbar_prev = Botão anterior

# draft
commands_toolbar_prev_description = Dar o teclado ao botão anterior

# draft
commands_toolbar_submenu = Menu da pré-visualização: submenu

# draft
commands_toolbar_submenu_description = Abrir um submenu do Mais da pré-visualização ou do menu Visualizar ao lado de sua linha (`open`, ou `here`: aquele cuja linha tem o teclado), voltar à sua linha (`back`), mover o teclado ao longo de suas linhas (`step`, `end`), ou escolher o valor anterior (`value` -1), o posterior (1) ou o próximo ciclo (0) na linha de uma configuração

# draft
commands_type_end = Parar de digitar para encontrar

# draft
commands_type_end_description = Abandonar o que foi digitado na lista de arquivos para alcançar um arquivo pelo nome: seu rótulo some, e o próximo caractere começa um novo nome

# draft
commands_undo_history = Histórico de desfazer

# draft
commands_undo_history_description = Abrir ou fechar o histórico do que Desfazer pode reverter, acima do Desfazer do rodapé. Cada ação ali tem seu próprio Desfazer, uma desfeita tem seu próprio Refazer, que a recupera sozinha quando nada feito depois tocou o que ela fez; senão o histórico nomeia a ação que tocou, e oferece desfazê-la junto com as posteriores (ADR-079, 13)

# draft
commands_up_button = Mostrar o botão Acima

# draft
commands_up_button_description = Mostrar Acima depois de Voltar e Avançar na linha de cada painel, ou deixá-lo para a trilha e Alt+Acima

# draft
commands_usage_mode = O mapa de Uso mostra

# draft
commands_usage_mode_description = Dimensionar os blocos do mapa de Uso pelo espaço ou pelos arquivos que contêm, ou colori-los por quando mudaram ou pelas categorias de seus arquivos

# draft
commands_usage_refresh = Medir de novo

# draft
commands_usage_refresh_description = Medir de novo o que a visualização de Uso mostra

# draft
commands_view = Mostrar uma visualização

# draft
commands_view_button = Mostrar ou ocultar o botão de uma visualização

# draft
commands_view_button_description = Dar a uma visualização um botão ao lado do endereço, ou retirá-lo; a visualização mostrada mantém seu botão enquanto mostrada

# draft
commands_view_buttons_reset = Botões de visualização padrão

# draft
commands_view_buttons_reset_description = Dar um botão às visualizações que mostram os arquivos como listados (lista, grade, colunas), e a nenhuma outra

# draft
commands_view_buttons_shown = Mostrar botões de visualização

# draft
commands_view_buttons_shown_description = Mostrar os botões das visualizações ao lado do endereço, ou um botão para elas, a visualização mostrada, que abre o menu Visualizar

# draft
commands_view_description = Mostrar os arquivos do painel em uma visualização

# draft
commands_viewer_reveal = Mostrar no Skwir

# draft
commands_viewer_reveal_description = Abrir no Skwir a pasta do arquivo que a janela de um visualizador mostra, com o arquivo selecionado

# draft
commands_viewer_step = Visualizador: próximo arquivo

# draft
commands_viewer_step_description = Em uma janela de visualizador, mostrar o próximo ou o anterior arquivo de sua pasta, ou dos arquivos que ela recebeu

# draft
commands_volume_step = Volume: passo

# draft
commands_volume_step_description = Alterar o volume do reprodutor cujo popup de volume está aberto

# draft
commands_wrap_lines = Quebrar linhas

# draft
commands_wrap_lines_description = Quebrar as linhas longas de um texto no painel, ou deixá-las seguir para o lado

# draft
commands_zoom = Zoom

# draft
commands_zoom_description = Dimensionar o que a visualização dimensiona (blocos, linhas, a escala de um mapa): ampliar, reduzir ou restaurar

# draft
count_files = { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    }

# draft
count_folders = { $count ->
        [one] { $count } pasta
       *[other] { $count } pastas
    }

# draft
count_items = { $count ->
        [one] { $count } item
       *[other] { $count } itens
    }

# draft
deleting_already_gone = Já não existe

# draft
deleting_at_least_empty_folders = Pelo menos { $folders ->
        [one] { $folders } pasta vazia
       *[other] { $folders } pastas vazias
    }

# draft
deleting_at_least_files = Pelo menos { $size } em { $files ->
        [one] { $files } arquivo
       *[other] { $files } arquivos
    }

# draft
deleting_at_least_files_folders = Pelo menos { $size } em { $files ->
        [one] { $files } arquivo
       *[other] { $files } arquivos
    } e { $folders ->
        [one] { $folders } pasta
       *[other] { $folders } pastas
    }

# draft
deleting_counting = Contando…

# draft
deleting_counting_so_far = Contando… { $size } até agora

# draft
deleting_deleted_with = { $count ->
        [one] Excluído com ele:
       *[other] Excluído com ele:
    }
        { $paths }

# draft
deleting_empty_folders = { $folders ->
        [one] { $folders } pasta vazia
       *[other] { $folders } pastas vazias
    }

# draft
deleting_files = { $size } em { $files ->
        [one] { $files } arquivo
       *[other] { $files } arquivos
    }

# draft
deleting_files_folders = { $size } em { $files ->
        [one] { $files } arquivo
       *[other] { $files } arquivos
    } e { $folders ->
        [one] { $folders } pasta
       *[other] { $folders } pastas
    }

# draft
deleting_folder = pasta

# draft
deleting_folder_at_least = pelo menos { $size } · { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    }

# draft
deleting_folder_counting = { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    }…

# draft
deleting_folder_empty = vazia

# draft
deleting_folder_holds = { $size } · { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    }

# draft
deleting_from_trash = { $count ->
        [one] Excluir { $count } item da Lixeira definitivamente? Isto não pode ser desfeito.
       *[other] Excluir { $count } itens da Lixeira definitivamente? Isto não pode ser desfeito.
    }

# draft
deleting_in_folder = Em { $folder }

# draft
deleting_in_trash = Na Lixeira

# draft
deleting_in_trash_from = Na Lixeira, de { $folder }

# draft
deleting_items = { $count ->
        [one] Excluir { $count } item definitivamente? Isto não pode ser desfeito.
       *[other] Excluir { $count } itens definitivamente? Isto não pode ser desfeito.
    }

# draft
deleting_kept = { $count ->
        [one] Excluir { $count } item? Ele vai para { $trash }; o Skwir não consegue colocá-lo de volta.
       *[other] Excluir { $count } itens? Eles vão para { $trash }; o Skwir não consegue colocá-los de volta.
    }

# draft
deleting_kept_one = Excluir { $name }? Ele vai para { $trash }; o Skwir não consegue colocá-lo de volta.

# draft
deleting_link = link

# draft
deleting_list = O que é excluído

# draft
deleting_not_there = não está lá

# draft
deleting_noted = { $asked } { $then }.

# draft
deleting_one = Excluir { $name } definitivamente? Isto não pode ser desfeito.

# draft
deleting_said_and = { $said }, { $fact }

# draft
deleting_said_with = { $count ->
        [one] excluído com ele: { $names }
       *[other] excluído com ele: { $names }
    }

# draft
deleting_size = { $size }

# draft
deleting_summary = { $place } · { $held }

# draft
deleting_with_metadata = + metadados

# draft
dnd_cancel = Cancelar

# draft
dnd_cannot_drop_here = Não é possível soltar arquivos aqui

# draft
dnd_copy_dragged = { $count ->
        [1] Copiar { $name }
       *[other] Copiar { $count } itens
    }

# draft
dnd_copy_here = Copiar aqui

# draft
dnd_dropped_gone = Os itens soltos não existem mais

# draft
dnd_link_dragged = { $count ->
        [1] Criar link de { $name }
       *[other] Criar link de { $count } itens
    }

# draft
dnd_link_here = Criar link aqui

# draft
dnd_move_dragged = { $count ->
        [1] Mover { $name }
       *[other] Mover { $count } itens
    }

# draft
dnd_move_here = Mover para aqui

# draft
dnd_no_other_pane = Não há outro painel: divida a janela primeiro

# draft
dnd_not_copied_to_trash = Não é possível copiar arquivos para a Lixeira: mova-os para lá

# draft
dnd_promise_not_written = O que foi solto não foi gravado em { $folder }: { $error }

# draft
dock_fullscreen = Tela cheia

# draft
dock_more = Mais

# draft
dock_mute = Silenciar

# draft
dock_next = Próxima faixa

# draft
dock_play_pause = Reproduzir / pausar

# draft
dock_play_pause_space = Reproduzir / pausar · Espaço

# draft
dock_player_said = Reprodutor fixado: { $track }

# draft
dock_position = { $position } / { $duration }

# draft
dock_previous = Faixa anterior

# draft
dock_reveal = Mostrar esta faixa

# draft
dock_stop = Parar e soltar

# draft
dock_unmute = Reativar o som

# draft
drafts_notice = Esta tradução é um rascunho, ainda não revisada por completo.

# draft
drafts_use_english = Usar inglês

# draft
exclusions_add = Adicionar…

# draft
exclusions_add_answer = Adicionar

# draft
exclusions_add_title = Adicionar uma exclusão

# draft
exclusions_added = Adicionado { $folder } a { $category }

# draft
exclusions_already = Já está na lista, em { $category }: Mostrar, em vez de uma segunda.

# draft
exclusions_asking_title = Permitir que os agentes leiam estes arquivos e pastas?

# draft
exclusions_asking_why = Um agente que conduz o Skwir, um plugin externo ao Skwir e um modelo poderiam então listá-los e ler o que contêm.

# draft
exclusions_badge_absent = Não está neste computador

# draft
exclusions_badge_changed = Alterado

# draft
exclusions_badge_moved = Movido para cá

# draft
exclusions_badge_yours = Adicionado por você

# draft
exclusions_beside_placeholder = Cargo.toml, *.csproj

# draft
exclusions_cancel = Cancelar

# draft
exclusions_category_about = Suas exclusões valem para cada papel que você marcar; seus interruptores desligam todas de uma vez.

# draft
exclusions_category_deleted = Excluída a categoria { $category }: suas exclusões voltaram

# draft
exclusions_category_made = Criada a categoria { $category }

# draft
exclusions_category_name = Nome

# draft
exclusions_category_placeholder = Trabalho, Máquinas virtuais

# draft
exclusions_category_renamed = Renomeada a categoria { $old } para { $new }

# draft
exclusions_category_taken = Já existe uma categoria { $category }

# draft
exclusions_category_unnamed = Uma categoria precisa de um nome

# draft
exclusions_changed_only = Alterado

# draft
exclusions_choose = Escolher

# draft
exclusions_choose_folder = Escolher pasta…

# draft
exclusions_copied = Copiado { $folder }

# draft
exclusions_copied_builtin = Copiado { $folder }: a cópia é sua para editar, a do Skwir fica desmarcada

# draft
exclusions_create = Criar

# draft
exclusions_draft_beside = Diga de qual arquivo ou pasta ela fica ao lado: Cargo.toml, *.csproj

# draft
exclusions_draft_beside_path = Ao lado de um arquivo, dê um nome (target), não um caminho

# draft
exclusions_draft_holding = Diga qual arquivo a pasta contém: .nosearch, CACHEDIR.TAG

# draft
exclusions_draft_pattern = Diga o que ela nomeia: um nome, um caminho a partir de ~ ou /, um glob ou regex:…

# draft
exclusions_edit_title = Editar exclusão

# draft
exclusions_edited = Alterado { $folder }

# draft
exclusions_empty_category = Nada aqui ainda: Adicionar… põe uma exclusão aqui, ou Mover para do menu de uma linha

# draft
exclusions_empty_found = Nenhuma de suas exclusões é mostrada

# draft
exclusions_empty_here = Nada do que ela nomeia está neste computador

# draft
exclusions_excluded_from = Excluído de

# draft
exclusions_exposure_more = Os agentes poderão ler { $first }, { $second } e mais { $more }.

# draft
exclusions_exposure_one = Os agentes poderão ler { $folder }.

# draft
exclusions_exposure_two = Os agentes poderão ler { $first } e { $second }.

# draft
exclusions_field_beside = Só ao lado de

# draft
exclusions_field_category = Categoria

# draft
exclusions_field_holding = Contendo

# draft
exclusions_field_name = Nome

# draft
exclusions_field_pattern = Nome ou caminho

# draft
exclusions_field_what = O que é

# draft
exclusions_filter_label = Filtrar exclusões

# draft
exclusions_filter_placeholder = Filtrar por nome, caminho ou o que é

# draft
exclusions_fold = Recolher

# draft
exclusions_found = { $count ->
        [1] Uma exclusão corresponde a { $query }
       *[other] { $count } exclusões correspondem a { $query }
    }

# draft
exclusions_heading_count = { $kept ->
        [one] { $kept } de { $total } excluída
       *[other] { $kept } de { $total } excluídas
    }

# draft
exclusions_heading_count_found = { $shown ->
        [one] { $shown } encontrada
       *[other] { $shown } encontradas
    } de { $total } · { $kept ->
        [one] { $kept } excluída
       *[other] { $kept } excluídas
    }

# draft
exclusions_heading_count_here = { $shown } aqui de { $total } · { $kept ->
        [one] { $kept } excluída
       *[other] { $kept } excluídas
    }

# draft
exclusions_heading_said = { $name }, { $kept ->
        [one] { $kept } de { $total } { $role ->
            [searches] excluída de pesquisas e etiquetas
            [agents] excluída de agentes
           *[index] excluída do índice
        }
       *[other] { $kept } de { $total } { $role ->
            [searches] excluídas de pesquisas e etiquetas
            [agents] excluídas de agentes
           *[index] excluídas do índice
        }
    }{ $narrowed ->
        [here] , { $shown } aqui
        [found] , { $shown ->
            [one] { $shown } encontrada
           *[other] { $shown } encontradas
        }
       *[all] {""}
    }{ $folded ->
        [yes] , recolhida
       *[no] {""}
    }

# draft
exclusions_hint_add = Enter a adiciona, { $role ->
        [searches] excluída de pesquisas e etiquetas
        [agents] excluída de agentes
       *[index] excluída do índice
    }

# draft
exclusions_hint_save = Enter a salva

# draft
exclusions_hint_show = Enter a mostra na lista

# draft
exclusions_holding = contendo { $file }

# draft
exclusions_holding_placeholder = .nosearch, CACHEDIR.TAG

# draft
exclusions_index = O que as pesquisas deixam de fora, seja o que for que as responda: { $count ->
        [one] { $count } exclusão
       *[other] { $count } exclusões
    }. Seus Segredos ficam fora dos índices que o Skwir consegue informar.

# draft
exclusions_index_open = Exclusões…

# draft
exclusions_keep_private = Manter privado

# draft
exclusions_kind_beside = Nome ao lado de um arquivo

# draft
exclusions_kind_holding = Pastas contendo um arquivo

# draft
exclusions_kind_pattern = Nome ou caminho

# draft
exclusions_kinds_named = O que ela nomeia

# draft
exclusions_let_agents_read = Permitir que os agentes leiam

# draft
exclusions_line_off = { $role ->
        [searches] Não excluída de pesquisas e etiquetas: sua categoria está desligada
        [agents] Não excluída de agentes: sua categoria está desligada
       *[index] Não excluída do índice: sua categoria está desligada
    }

# draft
exclusions_line_off_under = { $off } · { $under }

# draft
exclusions_line_under = { $what } · { $meaning }

# draft
exclusions_list_named = { $role ->
        [searches] Exclusões excluídas de pesquisas e etiquetas
        [agents] Exclusões excluídas de agentes
       *[index] Exclusões excluídas do índice
    }

# draft
exclusions_looking = Procurando estes arquivos e pastas neste computador…

# draft
exclusions_means = Significa { $means }.

# draft
exclusions_means_here = Significa { $means }, neste computador.

# draft
exclusions_means_not_here = Significa { $means }, não neste computador.

# draft
exclusions_menu_add_here = Adicionar uma exclusão aqui…

# draft
exclusions_menu_delete = Excluir

# draft
exclusions_menu_duplicate = Duplicar

# draft
exclusions_menu_edit = Editar…

# draft
exclusions_menu_remove = Remover

# draft
exclusions_menu_rename = Renomear…

# draft
exclusions_menu_reset = Redefinir

# draft
exclusions_more = Mais

# draft
exclusions_more_tooltip = Mais (tecla Menu)

# draft
exclusions_mounted_kernel = os sistemas de arquivos do kernel

# draft
exclusions_move_to = Mover para

# draft
exclusions_moved = Movido { $folder } para { $category }

# draft
exclusions_names_both = Arquivos e pastas

# draft
exclusions_names_files = Arquivos

# draft
exclusions_names_folders = Pastas

# draft
exclusions_names_named = Exclui

# draft
exclusions_never_removed = As exclusões do próprio Skwir são desmarcadas, nunca removidas

# draft
exclusions_new_category = Nova categoria…

# draft
exclusions_new_category_title = Nova categoria

# draft
exclusions_none_changed = Você não alterou nenhuma exclusão do Skwir e ainda não adicionou nenhuma.

# draft
exclusions_none_here = Nenhuma exclusão aqui.

# draft
exclusions_none_match = Nenhuma exclusão corresponde a { $filter }.

# draft
exclusions_only_here = Só neste computador

# draft
exclusions_page = Exclusões

# draft
exclusions_path_and_all = { $path } e tudo o que contém

# draft
exclusions_pattern_placeholder = ~/VMs, node_modules, cmake-build-*, regex:…

# draft
exclusions_privacy = O que agentes, plugins externos ao Skwir e modelos nunca veem: { $count ->
        [one] { $count } exclusão
       *[other] { $count } exclusões
    }, os segredos do Skwir e os seus.

# draft
exclusions_privacy_open = Exclusões…

# draft
exclusions_removed = Removido { $folder }

# draft
exclusions_rename = Renomear

# draft
exclusions_rename_category_title = Renomear categoria

# draft
exclusions_reset = { $folder } voltou ao padrão do Skwir

# draft
exclusions_reset_tooltip = Redefinir: voltar ao padrão do Skwir

# draft
exclusions_role_agents = Agentes

# draft
exclusions_role_index = O índice

# draft
exclusions_role_searches = Pesquisas e etiquetas

# draft
exclusions_save = Salvar

# draft
exclusions_show_it = Mostrar

# draft
exclusions_show_them = Mostrar

# draft
exclusions_switch_named = { $category } { $role ->
        [searches] fora de pesquisas e etiquetas
        [agents] fora dos agentes
       *[index] fora do índice
    }

# draft
exclusions_switched_off = { $category }: não está mais { $role ->
        [searches] fora de pesquisas e etiquetas
        [agents] fora dos agentes
       *[index] fora do índice
    }

# draft
exclusions_switched_on = { $category }: está { $role ->
        [searches] fora de pesquisas e etiquetas
        [agents] fora dos agentes
       *[index] fora do índice
    }

# draft
exclusions_ticked = { $folder } está { $role ->
        [searches] fora de pesquisas e etiquetas
        [agents] fora dos agentes
       *[index] fora do índice
    }

# draft
exclusions_ticked_off = Marcou { $folder }; a categoria está desligada para { $role ->
        [searches] pesquisas e etiquetas
        [agents] agentes
       *[index] o índice
    }

# draft
exclusions_unfold = Expandir

# draft
exclusions_unreadable = { $count ->
        [one] Não aplicada, pois não pode ser lida: { $problems }
       *[other] Não aplicadas, pois não podem ser lidas: { $problems }
    }

# draft
exclusions_unreadable_others = { $count ->
        [one] mais { $count }
       *[other] mais { $count }
    }

# draft
exclusions_unticked = { $folder } não está mais { $role ->
        [searches] fora de pesquisas e etiquetas
        [agents] fora dos agentes
       *[index] fora do índice
    }

# draft
exclusions_unticked_off = Desmarcou { $folder }; a categoria está desligada para { $role ->
        [searches] pesquisas e etiquetas
        [agents] agentes
       *[index] o índice
    }

# draft
exclusions_what_placeholder = Máquinas virtuais

# draft
finishing_about = Finalizando

# draft
finishing_about_asks = Abra o Skwir para responder

# draft
finishing_about_paused = { $what }: em pausa

# draft
finishing_about_stopped = { $title }: interrompida

# draft
finishing_about_waiting = Aguardando a vez

# draft
finishing_about_waits_for_server = Aguardando o servidor

# draft
finishing_actions = { $count ->
        [one] { $count } operação
       *[other] { $count } operações
    }

# draft
finishing_title = Finalizando

# draft
finishing_title_asks = Uma operação precisa de uma resposta

# draft
finishing_title_count = Finalizando { $count ->
        [one] { $count } operação
       *[other] { $count } operações
    }

# draft
finishing_title_stopped = Uma operação foi interrompida

# draft
finishing_title_waits_for_server = Aguardando o servidor

# draft
fonts_system = a fonte do sistema

# draft
form_back = Voltar

# draft
form_cancel = Cancelar

# draft
form_choices = Opções

# draft
form_choose = Escolher…

# draft
form_fewer_options = Menos opções

# draft
form_folders = Pastas

# draft
form_icon_archive = Arquivo

# draft
form_icon_bookmark = Marcador

# draft
form_icon_calendar = Calendário

# draft
form_icon_code = Código

# draft
form_icon_comment = Comentário

# draft
form_icon_copy = Copiar

# draft
form_icon_crop = Cortar

# draft
form_icon_cube = Modelo 3D

# draft
form_icon_cut = Recortar

# draft
form_icon_document = Documento

# draft
form_icon_external = Abrir em outro lugar

# draft
form_icon_eye = Ver

# draft
form_icon_file_plus = Novo arquivo

# draft
form_icon_filter = Filtro

# draft
form_icon_folder = Pasta

# draft
form_icon_folder_plus = Nova pasta

# draft
form_icon_globe = Web

# draft
form_icon_grid = Grade

# draft
form_icon_history = Histórico

# draft
form_icon_home = Início

# draft
form_icon_image = Imagem

# draft
form_icon_info = Informação

# draft
form_icon_keyboard = Teclado

# draft
form_icon_layers = Camadas

# draft
form_icon_link = Link

# draft
form_icon_lock = Cadeado

# draft
form_icon_mail = E-mail

# draft
form_icon_map = Mapa

# draft
form_icon_move = Mover

# draft
form_icon_music = Música

# draft
form_icon_network = Rede

# draft
form_icon_none = Sem ícone

# draft
form_icon_open = Abrir

# draft
form_icon_paste = Colar

# draft
form_icon_pin = Fixar

# draft
form_icon_play = Reproduzir

# draft
form_icon_plugin = Plugin

# draft
form_icon_power = Energia

# draft
form_icon_printer = Impressora

# draft
form_icon_reading = Leitura

# draft
form_icon_refresh = Atualizar

# draft
form_icon_rename = Renomear

# draft
form_icon_search = Pesquisar

# draft
form_icon_settings = Configurações

# draft
form_icon_shelf = Prateleira

# draft
form_icon_shuffle = Aleatório

# draft
form_icon_sliders = Ajustar

# draft
form_icon_sort = Ordenar

# draft
form_icon_star = Estrela

# draft
form_icon_tag = Etiqueta

# draft
form_icon_terminal = Terminal

# draft
form_icon_trash = Lixeira

# draft
form_icon_usage = Uso do disco

# draft
form_icon_video = Vídeo

# draft
form_icon_volume = Som

# draft
form_icon_warning = Aviso

# draft
form_icons = Ícones

# draft
form_icons_filter = Filtrar ícones

# draft
form_icons_filter_label = Filtrar os ícones

# draft
form_icons_own = Do Skwir

# draft
form_icons_theme = Do sistema

# draft
form_keys = Enter para confirmar, Esc para cancelar

# draft
form_more_options = Mais opções ({ $count })

# draft
form_nothing_matches = Nada corresponde

# draft
form_pair_add = Adicionar

# draft
form_pair_name = Nome

# draft
form_pair_name_of = { $field }: nome

# draft
form_pair_remove = Remover

# draft
form_pair_value = Valor

# draft
form_pair_value_of = { $field }: valor

# draft
form_required = { $field } *

# draft
form_rows_shown = { $first }–{ $last } de { $count }: as setas avançam mais

# draft
form_save_in_folder = Salvo na pasta { $folder }, com o nome { $name }

# draft
form_save_named = Com o nome { $name }

# draft
form_save_no_folder = Não existe a pasta { $path }

# draft
form_save_refused = { $name } não pode ser salvo: { $why }

# draft
form_save_there_already = { $name } já está lá: ao salvar, será perguntado se é para substituir

# draft
form_save_whole_path = Digite o caminho completo da pasta, desde a raiz ou desde ~

# draft
form_secret_forget = Esquecer

# draft
form_secret_kept = Guardada: digite outra para substituir

# draft
form_secret_not_set = Não definida

# draft
form_suggestions = Sugestões

# draft
form_type_to_filter = Digite para filtrar

# draft
form_unfold_folders = Pastas

# draft
form_waiting_keys = Esc para cancelar

# draft
format_dimensions = { $width } × { $height }

# draft
format_facts = { $first } · { $then }

# draft
format_left_few_seconds = faltam alguns segundos

# draft
format_left_hours = faltam cerca de { $hours } h

# draft
format_left_hours_minutes = faltam cerca de { $hours } h { $minutes } min

# draft
format_left_minutes = faltam cerca de { $minutes } min

# draft
format_left_more_than_a_day = falta mais de um dia

# draft
format_left_seconds = faltam cerca de { $seconds } s

# draft
format_number = { $count }

# draft
format_speed = { $size }/s

# draft
format_today = Hoje { $time }

# draft
format_took_hours = { $hours } h

# draft
format_took_hours_minutes = { $hours } h { $minutes } min

# draft
format_took_minutes = { $minutes } min

# draft
format_took_minutes_seconds = { $minutes } min { $seconds } s

# draft
format_took_seconds = { $seconds } s

# draft
format_weekday_time = { $weekday } { $time }

# draft
format_yesterday = Ontem { $time }

# draft
fullscreen_controls = Controles

# draft
fullscreen_kept_on = Exibindo um filme ou uma apresentação de slides

# draft
fullscreen_slideshow_ended = A apresentação de slides terminou na última imagem

# draft
fullscreen_slideshow_pictures = Uma apresentação de slides mostra imagens

# draft
glyphs_missing = Nenhuma fonte instalada tem as letras de algum texto aqui, então elas aparecem como caixas. Instale { $font } para lê-las: o guia do Skwir indica o pacote dela em cada sistema.

# draft
glyphs_missing_letter = Nenhuma fonte instalada tem as letras de algum texto aqui (a primeira é { $letter }), então elas aparecem como caixas. Instale uma fonte que as tenha: o guia do Skwir indica os pacotes da Noto em cada sistema.

# draft
grid_caption_accessed_description = Sob cada nome na grade, quando ele foi lido por último, como o sistema registra.

# draft
grid_caption_accessed_title = Último acesso sob os nomes

# draft
grid_caption_created_description = Sob cada nome na grade, quando ele foi criado, onde o sistema registra.

# draft
grid_caption_created_title = Criação sob os nomes

# draft
grid_caption_deleted_description = Sob cada nome na grade, quando ele foi posto na Lixeira, onde os arquivos da Lixeira são listados.

# draft
grid_caption_deleted_title = Exclusão sob os nomes

# draft
grid_caption_dimensions_description = Sob cada nome na grade, o tamanho de uma imagem em pixels, onde um plugin o lê.

# draft
grid_caption_dimensions_title = Dimensões sob os nomes

# draft
grid_caption_duration_description = Sob cada nome na grade, quanto dura um som ou um filme, onde um plugin o lê.

# draft
grid_caption_duration_title = Duração sob os nomes

# draft
grid_caption_folder_description = Sob cada nome na grade, a pasta em que ele está, onde arquivos de muitas pastas são listados: uma pesquisa, uma etiqueta, a Prateleira, Recentes.

# draft
grid_caption_folder_title = Pasta sob os nomes

# draft
grid_caption_kind_description = Sob cada nome na grade, que categoria de arquivo ele é, como Imagem ou Documento.

# draft
grid_caption_kind_title = Categoria sob os nomes

# draft
grid_caption_matched_description = Sob cada nome na grade, numa pesquisa de palavras ou etiquetas, onde o arquivo as tem: a primeira página, slide, capítulo ou arquivo dentro do compactado.

# draft
grid_caption_matched_title = Correspondência sob os nomes

# draft
grid_caption_modified_description = Sob cada nome na grade, quando ele mudou pela última vez.

# draft
grid_caption_modified_title = Modificação sob os nomes

# draft
grid_caption_owner_description = Sob cada nome na grade, quem é o dono dele.

# draft
grid_caption_owner_title = Dono sob os nomes

# draft
grid_caption_rating_description = Sob cada nome na grade, as estrelas que ele recebeu, onde as anotações dele são guardadas.

# draft
grid_caption_rating_title = Avaliação sob os nomes

# draft
grid_caption_size_description = Sob cada nome na grade, o tamanho do arquivo, ou quantos arquivos um local contém.

# draft
grid_caption_size_title = Tamanho sob os nomes

# draft
grid_caption_tags_description = Sob cada nome na grade, uma linha das etiquetas dele, quantas couberem, e então reticências.

# draft
grid_caption_tags_more = A imagem fica então sem nada por cima.

# draft
grid_caption_tags_title = Etiquetas sob os nomes

# draft
grid_caption_taken_description = Sob cada nome na grade, quando uma imagem ou um filme foi capturado, pelo relógio da câmera, onde um plugin o lê.

# draft
grid_caption_taken_title = Data da captura sob os nomes

# draft
grid_caption_type_description = Sob cada nome na grade, o tipo de cada arquivo, como documento PDF.

# draft
grid_caption_type_title = Tipo sob os nomes

# draft
grid_caption_vcs_description = Sob cada nome na grade, o que o Git diz dele em um repositório: modificado, na área de preparação, novo, em conflito ou ignorado.

# draft
grid_caption_vcs_title = Estado no Git sob os nomes

# draft
history_being_put_back = Sendo refeita…

# draft
history_being_undone = Sendo desfeita…

# draft
history_empty = Nada para desfazer ainda

# draft
history_go_to = Ir para { $title }

# draft
history_held_done = Desfaça { $title } primeiro: ela tocou no que esta ação fez

# draft
history_held_for_good = { $title } excluiu para sempre o que esta ação fez

# draft
history_held_running = { $title } está em andamento e toca no que esta ação fez

# draft
history_held_undone = Refazer { $title } primeiro: ela tocou no que esta ação fez

# draft
history_held_waiting = { $title } aguarda a vez e toca no que esta ação fez

# draft
history_name = Histórico de desfazer

# draft
history_never = Não pode ser desfeita

# draft
history_no_longer = Já não está no histórico

# draft
history_nothing_to_undo = Nada para desfazer

# draft
history_once_ended = Desfeita assim que terminar

# draft
history_redo = Refazer

# draft
history_row_heard_state = { $title }, { $state }

# draft
history_row_heard_state_why = { $title }, { $state }, { $why }

# draft
history_row_heard_why = { $title }, { $why }

# draft
history_state_running = em andamento

# draft
history_state_undone = desfeita

# draft
history_state_waiting = aguardando

# draft
history_undo = Desfazer

# draft
history_undo_footer = Desfazer

# draft
history_undo_tip = Desfazer { $title }

# draft
history_undo_tip_once = Desfazer { $title } (assim que terminar)

# draft
history_undo_with = { $count ->
        [1] Desfazer as duas
       *[other] Desfazer com mais { $count } depois dela
    }

# draft
history_undone_already = Já foi desfeita

# draft
history_view_copy_hash = Copiar hash

# draft
history_view_copy_short_hash = Copiar hash curto

# draft
history_view_copy_summary = Copiar resumo

# draft
history_view_ref_current = { $name } (em uso)

# draft
history_view_ref_remote = { $name } (remoto)

# draft
history_view_ref_tag = etiqueta { $name }

# draft
history_view_refs = { $names }

# draft
history_view_the_hash = o hash do commit

# draft
history_view_the_short_hash = o hash curto do commit

# draft
history_view_the_summary = o resumo do commit

# draft
history_with_keys = { $tip } ({ $keys })

# draft
icons_badge_pause = Pausar

# draft
icons_badge_paused_tip = Pausado · clique para reproduzir

# draft
icons_badge_play = Reproduzir

# draft
icons_badge_playing_tip = Reproduzindo · clique para pausar

# draft
icons_plays_paused = pausado

# draft
icons_plays_playing = reproduzindo

# draft
icons_too_large = O ícone excede o limite de { $size } da pré-visualização

# draft
inspector_cell_said = { $column }: { $cell }

# draft
inspector_chapter_refused = Digite um número de capítulo de 1 a { $last }

# draft
inspector_collapse_all = Recolher tudo

# draft
inspector_expand_all = Expandir tudo

# draft
inspector_find = Localizar…

# draft
inspector_find_hex = Texto, ou hexadecimal: 00 ff 7a

# draft
inspector_find_hint = Enter para a próxima ocorrência

# draft
inspector_full_width = Largura total

# draft
inspector_go_to_chapter = Ir para o capítulo

# draft
inspector_hex_row = { $cells }

# draft
inspector_history_heading = { $names } · { $day }

# draft
inspector_history_names = { $names }

# draft
inspector_jump = Ir para o deslocamento de byte

# draft
inspector_lines = { $count ->
        [one] { $count } linha
       *[other] { $count } linhas
    }

# draft
inspector_lines_so_far = { $count ->
        [one] { $count } linha
       *[other] { $count } linhas
    }…

# draft
inspector_next_page = Próxima página · ]

# draft
inspector_next_page_name = Próxima página

# draft
inspector_next_section = Próxima seção · ]

# draft
inspector_next_section_name = Próxima seção

# draft
inspector_no_earlier_match = Nenhuma ocorrência anterior neste capítulo

# draft
inspector_no_label = Nenhum link tem esse rótulo

# draft
inspector_no_link = Nenhum link à vista

# draft
inspector_no_match = Nenhuma ocorrência nesta seção

# draft
inspector_page_printed_refused = Digite um número de página impresso no livro, de { $first } a { $last }

# draft
inspector_previous_page = Página anterior · [

# draft
inspector_previous_page_name = Página anterior

# draft
inspector_previous_section = Seção anterior · [

# draft
inspector_previous_section_name = Seção anterior

# draft
inspector_text_size = Tamanho do texto

# draft
inspector_text_size_default = Como nas Configurações

# draft
inspector_too_deep = Abra o próprio arquivo para olhar mais fundo

# draft
inspector_unit_chapters = Capítulos

# draft
inspector_unpacked = { $size } descompactado

# draft
inspector_wrap_lines = Quebrar linhas

# draft
keep_tabs_asked_setting = Se o Skwir perguntou, na primeira vez que você saiu com várias abas abertas, se deveria reabri-las da próxima vez

# draft
keep_tabs_close = Fechar

# draft
keep_tabs_close_keys = Enter para manter e fechar

# draft
keep_tabs_detail = O Skwir abrirá as janelas e abas que você deixar abertas sempre que iniciar. Você pode mudar isso em Configurações › Geral › Inicialização.

# draft
keep_tabs_keep_and_close = Manter e fechar

# draft
keep_tabs_keep_and_quit = Manter e sair

# draft
keep_tabs_question = { $count ->
        [one] Manter sua aba para a próxima vez?
       *[other] Manter suas { $count } abas para a próxima vez?
    }

# draft
keep_tabs_quit = Sair

# draft
keep_tabs_quit_keys = Enter para manter e sair

# draft
keymap_anywhere = Em qualquer lugar

# draft
keymap_choose = { $title }…

# draft
keymap_conditions = { $conditions }

# draft
keymap_flag_choosing = enquanto a janela responde ao diálogo de outro programa

# draft
keymap_flag_completes = enquanto o que está digitado pode ser completado

# draft
keymap_flag_creates = onde novos locais podem ser criados

# draft
keymap_flag_dir = em uma pasta

# draft
keymap_flag_drops = onde arquivos podem ser soltos

# draft
keymap_flag_empty = nada selecionado

# draft
keymap_flag_file = em um arquivo

# draft
keymap_flag_filtered = filtrado por nome

# draft
keymap_flag_floats = enquanto um painel está aberto sobre os arquivos

# draft
keymap_flag_folder = em uma pasta

# draft
keymap_flag_folders = na árvore de pastas

# draft
keymap_flag_labelling = enquanto os links estão rotulados

# draft
keymap_flag_lists = enquanto sua lista aparece

# draft
keymap_flag_offers = enquanto um campo oferece uma linha para aceitar

# draft
keymap_flag_opens = onde Enter faz algo próprio do local

# draft
keymap_flag_package = em um pacote

# draft
keymap_flag_place = em uma etiqueta ou outro local

# draft
keymap_flag_planning = enquanto um plano é calculado

# draft
keymap_flag_plays = enquanto um vídeo ou áudio entre eles é mostrado

# draft
keymap_flag_reference = em um campo que diz o que aceita

# draft
keymap_flag_refs = onde remover deixa os arquivos onde estão

# draft
keymap_flag_restores = na Lixeira

# draft
keymap_flag_search = em uma pesquisa

# draft
keymap_flag_selection = com uma seleção

# draft
keymap_flag_single = um item selecionado

# draft
keymap_flag_split = visualização dividida

# draft
keymap_flag_sweep = selecionando conforme o cursor se move

# draft
keymap_flag_typing = enquanto um nome é digitado para achar um arquivo

# draft
keymap_flag_unplayed = na espiada ou no visualizador de arquivos antes de reproduzir

# draft
keymap_flag_walks = na espiada ou no visualizador de arquivos

# draft
keymap_go_home = Ir para a sua pasta pessoal

# draft
keymap_go_to = Ir para { $folder }

# draft
keymap_key_alt = Alt

# draft
keymap_key_backspace = Backspace

# draft
keymap_key_ctrl = Ctrl

# draft
keymap_key_delete = Delete

# draft
keymap_key_end = End

# draft
keymap_key_enter = Enter

# draft
keymap_key_escape = Esc

# draft
keymap_key_fn = Fn

# draft
keymap_key_function = F{ $number }

# draft
keymap_key_home = Home

# draft
keymap_key_insert = Insert

# draft
keymap_key_menu = Menu

# draft
keymap_key_page_down = Page Down

# draft
keymap_key_page_up = Page Up

# draft
keymap_key_shift = Shift

# draft
keymap_key_space = Espaço

# draft
keymap_key_super = Super

# draft
keymap_key_tab = Tab

# draft
keymap_not = não { $condition }

# draft
keymap_place_about = Sobre o Skwir

# draft
keymap_place_activity = Atividade

# draft
keymap_place_address = Barra de endereço

# draft
keymap_place_bulk = Renomear vários

# draft
keymap_place_bulk_case = Caixa do Renomear vários

# draft
keymap_place_choose = Escolhendo de uma lista

# draft
keymap_place_chooser = Diálogo de outro programa

# draft
keymap_place_confirm = Diálogos de confirmação

# draft
keymap_place_form = Formulários

# draft
keymap_place_fullscreen = Pré-visualização em tela cheia

# draft
keymap_place_image = Pré-visualização de imagem

# draft
keymap_place_inspector = Pré-visualizações estruturadas

# draft
keymap_place_map = Pré-visualização de mapa

# draft
keymap_place_media = Reprodutor de mídia

# draft
keymap_place_member = Um arquivo mostrado de um arquivo compactado ou de uma mensagem

# draft
keymap_place_members = Arquivos de um arquivo compactado ou de uma mensagem

# draft
keymap_place_menu = Menu de contexto

# draft
keymap_place_modal = Diálogos

# draft
keymap_place_model = Pré-visualização de modelo 3D

# draft
keymap_place_palette = Paleta de comandos

# draft
keymap_place_pane = Lista de arquivos

# draft
keymap_place_peek = Espiada

# draft
keymap_place_player = Reprodutor fixado

# draft
keymap_place_preview = Documentos e pré-visualizações estruturadas

# draft
keymap_place_preview_find = Busca na pré-visualização

# draft
keymap_place_reader = Leitor de documentos

# draft
keymap_place_review = Revisão do plano

# draft
keymap_place_settings = Configurações

# draft
keymap_place_shortcuts = Visão geral dos atalhos

# draft
keymap_place_sidebar = Barra lateral

# draft
keymap_place_slideshow = Imagem em tela cheia

# draft
keymap_place_tag_editor = Editor de etiquetas

# draft
keymap_place_terminal = Terminal

# draft
keymap_place_text = Texto na pré-visualização

# draft
keymap_place_timeline = Linha do tempo

# draft
keymap_place_toolbars = Barras de ferramentas

# draft
keymap_place_view_buttons = Botões de visualização

# draft
keymap_place_viewer = Visualizador de arquivos

# draft
keymap_place_volume = Volume

# draft
keymap_place_with_conditions = { $place } ({ $conditions })

# draft
keymap_places = { $places }

# draft
keymap_view = Visualização de { $view }

# draft
keymap_views = Visualizações

# draft
keys_add_anywhere = Em qualquer lugar da janela

# draft
keys_add_tip = Adicionar teclas

# draft
keys_anywhere = Em qualquer lugar

# draft
keys_arg_is_a_number = { $argument } é um número

# draft
keys_arg_needed = { $argument } é necessário

# draft
keys_arg_unreadable = { $argument }: { $error }

# draft
keys_back_to_list = Voltar à lista

# draft
keys_cancel = Cancelar

# draft
keys_chip_conditions = { $conditions }. { $tip }

# draft
keys_chip_default = Clique para alterar ou remover.

# draft
keys_chip_hidden = Não a executa mais: seu atalho tomou estas teclas. Clique para restaurar.

# draft
keys_chip_yours = Sua. Clique para alterar ou remover.

# draft
keys_choose_first = Escolha primeiro o que as teclas executam

# draft
keys_edit_as_records = Editar como registros

# draft
keys_esc_is_a_key = Esc também é uma tecla aqui: Cancelar está a um clique.

# draft
keys_filter = Filtrar por ação ou teclas

# draft
keys_find = Encontrar por teclas

# draft
keys_find_clear = Limpar

# draft
keys_found_place = Teclado: { $place }

# draft
keys_free = Liberar estas teclas

# draft
keys_heading_add = Novas teclas para { $action } · { $place }

# draft
keys_heading_change = { $keys } para { $action } · { $place }

# draft
keys_heading_find = Encontrar as ações de uma tecla

# draft
keys_heading_reset = De volta às teclas do Skwir para { $action } · { $place }

# draft
keys_heading_restore = { $keys } não executa mais { $action } · { $place }

# draft
keys_inside = Teclas dentro de diálogos e menus ({ $count })

# draft
keys_needs_a_key = { $action } precisa de uma tecla: dê outra primeiro

# draft
keys_needs_a_key_in = { $action } precisa de uma tecla em { $place }: dê outra primeiro

# draft
keys_new_another = Outro comando

# draft
keys_new_arguments = Seus argumentos

# draft
keys_new_cancel = Cancelar

# draft
keys_new_keys = As teclas

# draft
keys_new_optional = opcional

# draft
keys_new_press = Pressione as teclas…

# draft
keys_new_runs = O que as teclas executam

# draft
keys_new_save = Salvar

# draft
keys_new_shortcut = Novo atalho…

# draft
keys_new_where = Onde elas funcionam

# draft
keys_no_action_matches = Nenhuma ação corresponde a { $filter }.

# draft
keys_no_changed_matches = Nenhuma tecla que você alterou corresponde a { $filter }.

# draft
keys_no_shortcut_matches = Nenhum atalho corresponde a { $filter }.

# draft
keys_none_changed = Você ainda não alterou nenhuma tecla.

# draft
keys_none_has_keys = Nenhuma ação tem estas teclas.

# draft
keys_not_kept = Estas teclas não podem ser mantidas

# draft
keys_note_besides = { $keys } ainda executa { $action } em { $place }.

# draft
keys_note_deeper = Em { $place }, { $keys } ainda executa { $action }: as teclas próprias de um lugar vêm primeiro.

# draft
keys_note_deeper_many = { $count ->
       *[other] { $keys } ainda executa o que executa em { $count } lugares que a vinculam por conta própria ({ $some }): as teclas próprias de um lugar vêm primeiro.
    }

# draft
keys_note_deeper_more = { $count ->
        [one] mais { $count }
       *[other] mais { $count }
    }

# draft
keys_note_elsewhere = Em outros lugares, { $keys } ainda executa { $action }.

# draft
keys_note_fields = Em um campo de texto, { $keys } ainda digita: um campo mantém seus caracteres.

# draft
keys_note_has = Já tem { $keys } aqui.

# draft
keys_note_lost = { $keys } também deixa de executar { $action } ({ $place }).

# draft
keys_note_replaces = { $keys } executa { $action } agora ({ $place }): a sua o substitui ali.

# draft
keys_note_typing = Uma letra vinculada na lista de arquivos deixa de digitar um nome ali para saltar até ele; / então encontra um nome.

# draft
keys_note_waiting = Seu { $action } espera em { $keys } pelo seu plugin: quando ele voltar, o mais recente dos dois executa.

# draft
keys_note_waiting_goes = Seu { $action }, esperando em { $keys } pelo seu plugin, vai embora: a sua toma estas teclas ali.

# draft
keys_press_again = Pressione de novo

# draft
keys_press_first = Pressione as teclas primeiro

# draft
keys_press_next = depois a próxima tecla…

# draft
keys_press_prompt = Pressione as teclas…

# draft
keys_press_to_find = Pressione as teclas para encontrar…

# draft
keys_remove = Remover estas teclas

# draft
keys_reset_detail = Suas teclas voltam às do Skwir, e seus atalhos que as tomaram vão embora.

# draft
keys_reset_save = De volta às teclas do Skwir

# draft
keys_reset_tip = De volta às teclas do Skwir

# draft
keys_restore = Restaurar

# draft
keys_restore_freed = Você liberou estas teclas. Restaurar as devolve.

# draft
keys_restore_hider = Seu atalho para { $action } tomou estas teclas. Restaurar o remove.

# draft
keys_save = Salvar

# draft
keys_search_commands = Pesquisar comandos

# draft
keys_show_all = Todas as ações

# draft
keys_show_changed = Alteradas por você

# draft
keys_show_changed_count = Alteradas por você ({ $count })

# draft
keys_show_keyed = Com teclas

# draft
keys_then_another = Depois outra tecla

# draft
keys_type_placeholder = ctrl-shift-n, ou g h para uma tecla após a outra

# draft
keys_type_them = Digitá-las

# draft
keys_waiting = { $count ->
        [1] Um dos seus atalhos espera por um plugin desligado: ele volta com ele.
       *[other] { $count } dos seus atalhos esperam por plugins desligados: eles voltam com eles.
    }

# draft
keys_without_keys = Sem teclas

# draft
layout_close_left = Fechar o painel esquerdo

# draft
layout_close_lower = Fechar o painel inferior

# draft
layout_close_right = Fechar o painel direito

# draft
layout_close_upper = Fechar o painel superior

# draft
layout_not_member = { $value } não é um lugar para a pré-visualização de um arquivo em um arquivo compactado

# draft
layout_not_panes = { $value } não é uma forma de arranjar painéis

# draft
layout_not_preview = { $value } não é um lugar para a pré-visualização

# draft
layout_split_rows = Dividir os painéis um acima do outro

# draft
layout_split_side = Dividir os painéis lado a lado

# draft
leaving_editing_close = Terminar a edição e fechar

# draft
leaving_editing_detail = O Skwir só criptografa o que você salva ali enquanto está em execução. Salve suas alterações e feche o aplicativo primeiro: o que for salvo ali depois se perde.

# draft
leaving_editing_keys = Enter para terminar a edição

# draft
leaving_editing_question = Ainda em edição: { $files }

# draft
leaving_editing_quit = Terminar a edição e sair

# draft
links_inside_folder = { $path } é uma pasta de { $container }

# draft
links_inside_missing = { $container } não contém { $path }

# draft
links_inside_out = Este link leva para fora de { $container }

# draft
links_inside_unlisted = Este link nomeia um arquivo dentro de { $container }, cujos arquivos não estão listados aqui para segui-lo

# draft
links_no_anchor = { $file } não tem { $anchor }

# draft
links_no_file = Esse link não nomeia um arquivo

# draft
links_not_there = { $name } não está lá

# draft
links_nowhere = Este link não vai a lugar algum que possamos abrir

# draft
links_only_addresses = Só links da web e de e-mail abrem daqui

# draft
links_open_failed = Não foi possível abrir o link: { $error }

# draft
links_to_page = Página { $page }

# draft
list_column_accessed_description = Mostrar quando cada item foi lido por último, conforme o sistema guarda.

# draft
list_column_created_description = Mostrar quando cada item foi criado, onde o sistema guarda.

# draft
list_column_deleted_description = Mostrar quando cada arquivo foi posto na Lixeira, onde os arquivos da Lixeira são listados.

# draft
list_column_dimensions_description = Mostrar o tamanho das imagens em pixels, onde um plugin o lê delas.

# draft
list_column_duration_description = Mostrar quanto duram sons e filmes, onde um plugin o lê deles.

# draft
list_column_folder_description = Mostrar a pasta em que cada arquivo está, onde arquivos de muitas pastas são listados: uma pesquisa, uma etiqueta, a Prateleira, Recentes.

# draft
list_column_folder_more = É a última coluna a ceder.

# draft
list_column_kind_description = Mostrar que tipo de arquivo cada um é, como Imagem ou Documento.

# draft
list_column_matched_description = Numa pesquisa de palavras ou etiquetas, mostrar onde cada arquivo as tem: a primeira página, slide, capítulo ou arquivo dentro do compactado, e em quantos outros estão.

# draft
list_column_modified_description = Mostrar quando cada item mudou por último.

# draft
list_column_owner_description = Mostrar quem é o dono de cada item.

# draft
list_column_rating_description = Mostrar as estrelas dadas a cada arquivo, onde suas anotações são guardadas.

# draft
list_column_rating_more = É a primeira coluna a ceder em um painel estreito.

# draft
list_column_size_description = Mostrar o tamanho dos arquivos.

# draft
list_column_taken_description = Mostrar quando fotos e filmes foram capturados, pelo relógio da câmera, onde um plugin o lê deles.

# draft
list_column_type_description = Mostrar o tipo de cada arquivo, como documento PDF.

# draft
list_column_vcs_description = Mostrar o que o Git diz de cada arquivo em um repositório: alterado, preparado, novo, em conflito ou ignorado, e de uma pasta o que ela contém.

# draft
list_header_ascending = { $label } ▲

# draft
list_header_descending = { $label } ▼

# draft
list_type_place = Local

# draft
loading_cancel = Cancelar

# draft
loading_cancel_back = Parar de abrir e voltar

# draft
loading_cancel_home = Parar de abrir e ir para a pasta pessoal

# draft
loading_disconnect = Desconectar

# draft
loading_disconnect_tip = Soltar o servidor, como faz o Ejetar da barra lateral

# draft
loading_go_back = Voltar

# draft
loading_go_back_tip = Voltar

# draft
loading_go_home = Ir para a pasta pessoal

# draft
loading_go_home_tip = Ir para a pasta pessoal

# draft
loading_location = Carregando local…

# draft
loading_location_read = Carregando local… { $count ->
        [one] { $count } item
       *[other] { $count } itens
    }

# draft
loading_not_answering = { $name } não está respondendo…

# draft
loading_opening = Abrindo { FORM($place, case: "definite") }…

# draft
loading_partly_failed = Parte deste local não pôde ser lida: { $error }

# draft
loading_searching = Pesquisando…

# draft
map_background = Plano de fundo do mapa

# draft
map_file_tiles_failed = Não foi possível ler os ladrilhos de mapa deste arquivo: { $error }

# draft
map_holds = { $holds }

# draft
map_holds_areas = { $count ->
        [one] { $count } área
       *[other] { $count } áreas
    }

# draft
map_holds_lines = { $count ->
        [one] { $count } linha
       *[other] { $count } linhas
    }

# draft
map_holds_nothing = Nada com posição

# draft
map_holds_places = { $count ->
        [one] { $count } lugar
       *[other] { $count } lugares
    }

# draft
map_manage_backgrounds = Gerenciar planos de fundo…

# draft
map_manage_backgrounds_tip = Gerenciar planos de fundo

# draft
map_no_streets = As ruas não são desenhadas neste plano de fundo do mapa; outro pode mostrá-las

# draft
map_open_external = Abrir no Maps

# draft
map_open_failed = Nenhum aplicativo abre localizações de mapa: { $error }

# draft
map_point_end = Fim

# draft
map_point_of = { $name }, { $index } de { $count }

# draft
map_point_picture = Foto

# draft
map_point_place = Lugar

# draft
map_point_said = { $point }, { $at }

# draft
map_point_start = Início

# draft
map_point_stop = Parada

# draft
map_point_track = Trilha

# draft
map_said = Mapa: { $name }

# draft
map_said_holds = { $holds }. PageDown e PageUp vão de lugar em lugar, as setas movem o mapa, as teclas de zoom o ampliam, Ctrl+0 o ajusta de novo

# draft
map_tiles_failed = Não foi possível carregar os ladrilhos do mapa: { $error }

# draft
map_tiles_not_a_picture = o ladrilho não é uma imagem

# draft
map_view_area = Esta área

# draft
map_view_area_tip = Pesquisar as fotos e os vídeos desta pasta e de suas subpastas feitos na área mostrada

# draft
map_view_figure = Mapa

# draft
map_view_figure_said = { $said }. PageDown e PageUp vão de lugar em lugar

# draft
map_view_fit = Ajustar o mapa aos seus arquivos · Home

# draft
map_view_gather = Agrupar de novo os arquivos de um lugar em uma contagem

# draft
map_view_nothing = Nada aqui diz onde está

# draft
map_view_nothing_detail = Nenhuma foto ou trilha deste local tem uma posição. As fotos guardam uma quando a câmera sabia onde estava.

# draft
map_view_placed = { $placed ->
        [one] { $placed } arquivo colocado
       *[other] { $placed } arquivos colocados
    }

# draft
map_view_placed_without = { $placed ->
        [one] { $placed } arquivo colocado
       *[other] { $placed } arquivos colocados
    } · { $without } sem posição

# draft
map_view_placing = Colocando… { $placed ->
        [one] { $placed } arquivo colocado
       *[other] { $placed } arquivos colocados
    } · { $looked ->
        [one] { $looked } de { $candidates } examinado
       *[other] { $looked } de { $candidates } examinados
    }

# draft
map_view_search_subfolders = Pesquisar as subpastas

# draft
map_view_spread = Espalhar os arquivos de um lugar ao redor dele, na ordem em que foram capturados

# draft
map_view_subfolders = Subpastas

# draft
map_view_subfolders_tip = Mostrar também as fotos e as trilhas das subpastas

# draft
media_audio_tracks = Áudio

# draft
media_autoplay = Reproduzir ao selecionar

# draft
media_continue_tip = Quando uma faixa termina: { $mode }

# draft
media_continue_title = Quando uma faixa termina

# draft
media_keep_playing = Continuar tocando enquanto você navega

# draft
media_mute = Silenciar

# draft
media_muted = Sem som

# draft
media_next_track = Próxima faixa

# draft
media_play_pause = Reproduzir / pausar

# draft
media_position = Posição

# draft
media_position_of = { $position } de { $duration }

# draft
media_previous_track = Faixa anterior

# draft
media_speed = Velocidade de reprodução

# draft
media_speed_value = { $speed }×

# draft
media_subtitles = Legendas

# draft
media_subtitles_off = Desligadas

# draft
media_unmute = Reativar o som

# draft
media_volume = Volume

# draft
media_volume_level = Volume · { $percent }%

# draft
media_volume_muted = Volume · sem som

# draft
media_volume_percent = { $percent }%

# draft
menu_check_unknown = Ainda desconhecido

# draft
menu_close_tab = Fechar aba

# draft
menu_copied_link = o endereço do link

# draft
menu_copied_path = o caminho

# draft
menu_copy_link = Copiar o endereço do link

# draft
menu_copy_path = Copiar caminho

# draft
menu_field_copy = Copiar

# draft
menu_field_cut = Recortar

# draft
menu_field_delete = Excluir

# draft
menu_field_paste = Colar

# draft
menu_field_redo = Refazer

# draft
menu_field_select_all = Selecionar tudo

# draft
menu_field_undo = Desfazer

# draft
menu_follow_link = Seguir link

# draft
menu_follow_link_tab = Seguir link em uma nova aba

# draft
menu_follow_link_to = Seguir link para { $target }

# draft
menu_group_fold = Recolher

# draft
menu_group_fold_others = Recolher os outros

# draft
menu_group_only = Mostrar somente estes

# draft
menu_group_select = Selecionar estes

# draft
menu_group_unfold = Expandir

# draft
menu_group_unfold_all = Expandir tudo

# draft
menu_hide_properties = Ocultar Propriedades

# draft
menu_name = Menu de contexto

# draft
menu_new_tab = Nova aba

# draft
menu_place_down = Mover para baixo

# draft
menu_place_eject = Ejetar

# draft
menu_place_hide = Ocultar da barra lateral

# draft
menu_place_open = Abrir

# draft
menu_place_open_tab = Abrir em nova aba

# draft
menu_place_open_window = Abrir em nova janela

# draft
menu_place_remove = Remover da barra lateral

# draft
menu_place_rename = Renomear…

# draft
menu_place_up = Mover para cima

# draft
menu_preview_copy = Copiar

# draft
menu_preview_find = Localizar…

# draft
menu_preview_select_all = Selecionar tudo

# draft
menu_properties = Propriedades

# draft
menu_reopen_tab = Reabrir aba fechada

# draft
menu_reset_widths = Redefinir larguras

# draft
menu_restore = Restaurar

# draft
menu_tab_to_window = Mover para nova janela

# draft
menu_tag_add = Adicionar a etiqueta { $tag }

# draft
menu_tag_remove = Remover a etiqueta { $tag }

# draft
menu_terminal_clear = Limpar o histórico

# draft
menu_terminal_copy = Copiar

# draft
menu_terminal_paste = Colar

# draft
menu_terminal_select_all = Selecionar tudo

# draft
model_loading = Carregando…

# draft
model_perspective = Perspectiva

# draft
model_said = Modelo 3D: { $name }

# draft
model_said_holds = { $count ->
        [one] { $count } triângulo
       *[other] { $count } triângulos
    }. As setas o giram, Shift e as setas o movem, as teclas de zoom o ampliam, Ctrl+0 o mostra como abriu

# draft
model_smooth = Sombreamento suave

# draft
model_too_large = Grande demais para esta GPU desenhar

# draft
model_unreadable = Não foi possível ler o modelo

# draft
nav_menu_more = { $count ->
        [one] mais { $count }: abrir
       *[other] mais { $count }: abrir
    }

# draft
nav_menu_nothing_inside = Nada dentro

# draft
nav_menu_unreadable = Não foi possível ler { $name }: { $error }

# draft
note_popover_go = Ir para a nota

# draft
omnibox_as_you_type = Conforme você digita

# draft
omnibox_as_you_type_of = Conforme você digita: { $shown } de { $count ->
        [one] { $count } item
       *[other] { $count } itens
    }

# draft
omnibox_depth_below = Esta pasta e suas subpastas

# draft
omnibox_depth_below_label = E subpastas

# draft
omnibox_depth_chosen = { $depth }, escolhido

# draft
omnibox_depth_here = Somente esta pasta

# draft
omnibox_depth_here_label = Esta pasta

# draft
omnibox_enter_searches = Enter pesquisa

# draft
omnibox_footer_nothing = Um caminho (/ ou ~), um local, ou palavras para filtrar; > para um comando.

# draft
omnibox_footer_nothing_keys = Um caminho (/ ou ~), um local, ou palavras para filtrar; { $keys } pesquisa abaixo; > para um comando.

# draft
omnibox_footer_scope = Enter pesquisa ali.

# draft
omnibox_footer_scoped_below = As palavras pesquisam ali e abaixo; Backspace tira o escopo, @ lista outros; > para um comando.

# draft
omnibox_footer_scoped_depths = As palavras filtram o que é mostrado; Backspace tira o escopo, @ lista outros; > para um comando.

# draft
omnibox_footer_scoped_here = As palavras filtram esta pasta; Backspace tira o escopo, @ lista outros; > para um comando.

# draft
omnibox_footer_scopes = Enter pesquisa ali; Escape mantém o escopo.

# draft
omnibox_footer_waits = { $waits } { $hints }

# draft
omnibox_found = { $count ->
        [one] { $count } encontrado
       *[other] { $count } encontrados
    }

# draft
omnibox_go_to = Ir para { $text }

# draft
omnibox_help_command = Um comando, pelo seu nome, na paleta

# draft
omnibox_help_path = Um caminho; Tab completa seus nomes

# draft
omnibox_help_place = Um local, pelo seu endereço

# draft
omnibox_help_scope = Onde as palavras pesquisam: a pasta acima, a pasta pessoal, uma etiqueta…

# draft
omnibox_help_words = Pesquisar onde o escopo diz; elas filtram a pasta na hora

# draft
omnibox_help_words_label = palavras

# draft
omnibox_hint_completes = { $keys } completa

# draft
omnibox_hint_escape = Escape volta

# draft
omnibox_hint_files = Enter vai para os arquivos

# draft
omnibox_hint_home = { $keys } pesquisa a pasta pessoal

# draft
omnibox_hint_opens = { $keys } abre um arquivo

# draft
omnibox_hint_searches = Enter pesquisa

# draft
omnibox_hint_searches_folder = { $keys } em uma pasta pesquisa nela

# draft
omnibox_hint_writes = Enter escreve isto

# draft
omnibox_hint_writes_or = Enter ou { $keys } escreve isto

# draft
omnibox_hints = { $hints }.

# draft
omnibox_keys_completes = Enter · { $keys }

# draft
omnibox_keys_enter = Enter

# draft
omnibox_keys_forgets = Enter · { $keys } esquece

# draft
omnibox_keys_opens = Enter · { $keys } abre

# draft
omnibox_keys_searches = Enter · { $keys } pesquisa nela

# draft
omnibox_keys_waits = Enter espera

# draft
omnibox_keys_writes = Enter · { $keys } escreve isto

# draft
omnibox_no_folder = { $path } parte da pasta mostrada, e nenhuma pasta é mostrada

# draft
omnibox_no_home = A pasta pessoal não é conhecida

# draft
omnibox_not_there = { $name } não está lá

# draft
omnibox_placeholder_filter = Filtrar { $scope }, ou digitar um caminho

# draft
omnibox_placeholder_filter_any = Um caminho, um local, ou palavras para filtrar

# draft
omnibox_placeholder_search = Pesquisar { $scope } e abaixo, ou digitar um caminho

# draft
omnibox_placeholder_search_any = Um caminho, um local, ou palavras para pesquisar

# draft
omnibox_reading = Lendo { $folder }…

# draft
omnibox_row_named = { $title }, { $detail }

# draft
omnibox_scope_above = A pasta acima

# draft
omnibox_scope_disk = Todas as pastas, pelo índice do sistema onde houver

# draft
omnibox_scope_shown = A pasta mostrada

# draft
omnibox_suggestions = Sugestões

# draft
omnibox_token_filtering = Filtrando { $scope }

# draft
omnibox_token_searching = Pesquisando { $scope } e abaixo

# draft
omnibox_waits = Só uma pesquisa pode dizer { $what }.

# draft
omnibox_waits_keys = Só uma pesquisa pode dizer { $what }: { $keys }.

# draft
omnibox_whole_disk = Disco inteiro

# draft
outline_close = Fechar sumário

# draft
outline_empty = Sem sumário

# draft
outline_pin = Manter o sumário aberto

# draft
palette_about = Sobre o Skwir

# draft
palette_asks = { $command } · { $argument }

# draft
palette_columns_reset = Restaurar as larguras das colunas

# draft
palette_command_palette = Paleta de comandos

# draft
palette_commands = Comandos

# draft
palette_contents_pin = Pré-visualização: manter o sumário aberto

# draft
palette_filter = Filtrar…

# draft
palette_find = Encontrar um nome…

# draft
palette_find_backward = Encontrar um nome antes do cursor…

# draft
palette_find_next = Encontrar o próximo nome

# draft
palette_find_previous = Encontrar o nome anterior

# draft
palette_focus_address = Focar a barra de endereço

# draft
palette_focus_next_part = Focar a próxima parte da janela

# draft
palette_focus_other_pane = Focar o outro painel

# draft
palette_focus_pane = Focar a lista de arquivos

# draft
palette_focus_player = Focar o reprodutor

# draft
palette_focus_preview = Focar a pré-visualização

# draft
palette_focus_sidebar = Focar a barra lateral

# draft
palette_focus_timeline = Focar a linha do tempo

# draft
palette_full_width = Alternar leitura em largura total

# draft
palette_grid_fill = Alternar miniaturas preenchidas

# draft
palette_grid_pack_folders = Alternar grupos de pastas lado a lado

# draft
palette_history_menu = Voltar: histórico…

# draft
palette_history_menu_forward = Avançar: histórico…

# draft
palette_in_submenu = { $submenu } › { $item }

# draft
palette_inspect_auto = Pré-visualização: apresentação padrão

# draft
palette_inspect_hex = Pré-visualização: hexadecimal

# draft
palette_inspect_links = Pré-visualização: seguir um link…

# draft
palette_inspect_source = Pré-visualização: fonte / renderizado

# draft
palette_inspect_turn = Pré-visualização: 3D / imagem

# draft
palette_inspect_whole = Pré-visualização: pré-visualização completa

# draft
palette_jump = Ir para…

# draft
palette_label = Comando

# draft
palette_layout_member_auto = Arquivo em um arquivo compactado: posicionar automaticamente

# draft
palette_layout_member_bottom = Arquivo em um arquivo compactado: embaixo

# draft
palette_layout_member_right = Arquivo em um arquivo compactado: à direita

# draft
palette_layout_panes_auto = Painéis: arranjar automaticamente

# draft
palette_layout_panes_column = Painéis: um acima do outro

# draft
palette_layout_panes_row = Painéis: lado a lado

# draft
palette_layout_preview_auto = Pré-visualização: posicionar automaticamente

# draft
palette_layout_preview_bottom = Pré-visualização: embaixo

# draft
palette_layout_preview_right = Pré-visualização: à direita

# draft
palette_map_open = Mapa: abrir no Maps

# draft
palette_map_view_fit = Mapa: ajustar aos seus arquivos

# draft
palette_map_view_search_area = Mapa: pesquisar as fotos e os vídeos desta área

# draft
palette_map_view_spread = Mapa: espalhar os arquivos de um lugar, ou agrupá-los

# draft
palette_media_autoplay = Reprodutor: reproduzir ao selecionar

# draft
palette_media_continue_next = Reprodutor: tocar a próxima faixa quando uma termina

# draft
palette_media_continue_off = Reprodutor: parar quando uma faixa termina

# draft
palette_media_continue_shuffle = Reprodutor: aleatório

# draft
palette_media_keep_playing = Reprodutor: continuar tocando enquanto você navega

# draft
palette_media_next = Reprodutor: próxima faixa

# draft
palette_media_pin = Reprodutor: fixar ou soltar esta faixa

# draft
palette_media_play = Reprodutor: reproduzir a seleção

# draft
palette_media_previous = Reprodutor: faixa anterior

# draft
palette_mkdir_prompt = Nova pasta…

# draft
palette_model_perspective = Modelo: perspectiva

# draft
palette_model_smooth = Modelo: sombreamento suave

# draft
palette_name = Paleta de comandos

# draft
palette_new_file_prompt = Novo arquivo…

# draft
palette_none = Nenhum comando correspondente

# draft
palette_peek = Espiar

# draft
palette_placeholder = Digite um comando

# draft
palette_player_play_pause = Reprodutor: reproduzir ou pausar

# draft
palette_player_stop = Reprodutor: parar e soltar

# draft
palette_preview_close = Pré-visualização: fechar

# draft
palette_preview_contents = Pré-visualização: sumário

# draft
palette_preview_copy = Pré-visualização: copiar

# draft
palette_preview_copy_path = Pré-visualização: copiar caminho

# draft
palette_preview_find = Pré-visualização: localizar texto

# draft
palette_preview_fullscreen = Pré-visualização: tela cheia

# draft
palette_preview_goto = Pré-visualização: ir para página ou capítulo…

# draft
palette_preview_match_next = Pré-visualização: próxima ocorrência

# draft
palette_preview_match_previous = Pré-visualização: ocorrência anterior

# draft
palette_preview_open_external = Pré-visualização: abrir externamente

# draft
palette_preview_page_next = Pré-visualização: próxima página

# draft
palette_preview_page_previous = Pré-visualização: página anterior

# draft
palette_preview_seek_back = Pré-visualização: voltar cinco segundos

# draft
palette_preview_seek_forward = Pré-visualização: avançar cinco segundos

# draft
palette_preview_select_all = Pré-visualização: selecionar tudo

# draft
palette_preview_zoom_actual = Pré-visualização: tamanho real (100%)

# draft
palette_preview_zoom_in = Pré-visualização: ampliar

# draft
palette_preview_zoom_out = Pré-visualização: reduzir

# draft
palette_preview_zoom_reset = Pré-visualização: ajustar

# draft
palette_preview_zoom_width = Pré-visualização: ajustar à largura

# draft
palette_properties = Alternar propriedades

# draft
palette_quick_filters = Alternar Filtros rápidos

# draft
palette_quit = Sair

# draft
palette_reader_continuous = Documento: alternar rolagem contínua

# draft
palette_reader_drag = Documento: alternar arrastar para mover a página

# draft
palette_rename_bulk_prompt = Renomear vários…

# draft
palette_rename_prompt = Renomear…

# draft
palette_restart = Reiniciar o Skwir

# draft
palette_search = Pesquisar…

# draft
palette_setting = Configurações: { $page } › { $setting }

# draft
palette_setting_in_section = Configurações: { $page } › { $section } › { $setting }

# draft
palette_settings = Configurações…

# draft
palette_settings_keyboard = Configurações: Atalhos de teclado

# draft
palette_settings_plugins = Configurações: Plugins

# draft
palette_sidebar_section_reset = Barra lateral: mostrar cada grupo em seu lugar

# draft
palette_slideshow = Pré-visualização: apresentação

# draft
palette_split = Dividir painel

# draft
palette_split_other = Dividir painel no outro sentido

# draft
palette_tags_prompt = Etiquetas…

# draft
palette_terminal = Alternar terminal

# draft
palette_terminal_clear = Terminal: limpar o histórico

# draft
palette_terminal_copy = Terminal: copiar

# draft
palette_terminal_links = Terminal: seguir um link…

# draft
palette_terminal_paste = Terminal: colar

# draft
palette_terminal_paths = Terminal: digitar os caminhos da seleção

# draft
palette_terminal_select_all = Terminal: selecionar tudo

# draft
palette_text_continuous = Pré-visualização: alternar rolagem contínua de texto

# draft
palette_text_size_files_in = Texto dos arquivos: maior

# draft
palette_text_size_files_out = Texto dos arquivos: menor

# draft
palette_text_size_files_reset = Texto dos arquivos: 100%

# draft
palette_timeline = Linha do tempo

# draft
palette_toggle_folders = Alternar árvore de pastas

# draft
palette_toggle_preview = Alternar pré-visualização

# draft
palette_toggle_sidebar = Alternar barra lateral

# draft
palette_up_button = Alternar o botão Acima

# draft
palette_usage_mode_age = Uso: colorir por idade

# draft
palette_usage_mode_files = Uso: blocos por arquivos

# draft
palette_usage_mode_size = Uso: blocos por tamanho

# draft
palette_usage_mode_types = Uso: colorir por categoria

# draft
palette_view_buttons_shown = Alternar botões de visualização

# draft
palette_wrap_lines = Pré-visualização: quebrar linhas

# draft
palette_zoom_in = Ampliar

# draft
palette_zoom_out = Reduzir

# draft
palette_zoom_reset = Redefinir zoom

# draft
palettes_black = Preto

# draft
palettes_paper = Papel

# draft
palettes_skwir = Skwir

# draft
palettes_slate = Ardósia

# draft
pane_cursor_cannot_go = ui.cursor não pode ir para { $to }

# draft
pane_no_match = Nenhuma correspondência

# draft
pane_typed_no_match = { $sought }: Nenhuma correspondência

# draft
placeholder_companions = Só arquivos companheiros aqui

# draft
placeholder_companions_detail = Eles guardam as anotações de outros arquivos: a pasta .ts do TagSpaces, os arquivos ._ de um Mac, sidecars XMP. Mostrá-los liga Mostrar arquivos companheiros nas Configurações (Etiquetas e anotações), para todas as pastas.

# draft
placeholder_denied = Você não tem permissão para abrir esta pasta

# draft
placeholder_drop = Solte arquivos aqui.

# draft
placeholder_drop_or_make = Solte arquivos aqui, ou pressione { $keys } para uma nova pasta.

# draft
placeholder_empty = Esta pasta está vazia

# draft
placeholder_failed = Não foi possível abrir este local

# draft
placeholder_filter_empty = Nada aqui é { $filter }. Pressione Enter no campo de endereço para pesquisar também as pastas dentro.

# draft
placeholder_filtered = Oculto pelos filtros

# draft
placeholder_go_home = Ir para a pasta pessoal

# draft
placeholder_gone = Esta pasta não existe mais

# draft
placeholder_hidden = Só arquivos ocultos aqui

# draft
placeholder_hidden_show = Mostre os arquivos ocultos para vê-los.

# draft
placeholder_hidden_show_keys = Mostre os arquivos ocultos para vê-los ({ $keys }).

# draft
placeholder_left = Esta pasta não está mais disponível

# draft
placeholder_lens_empty = Nada aqui é { $filter }. Os filtros permanecem ao ir para outras pastas e pesquisas, até você tirá-los no endereço.

# draft
placeholder_looking = Procurando nas pastas aqui…

# draft
placeholder_looking_detail = As pastas que levam a { $filter } aparecem conforme são encontradas.

# draft
placeholder_name_empty = Nenhum nome aqui contém { $filter }. Pressione Enter no campo de endereço para pesquisar também as pastas dentro.

# draft
placeholder_nothing = Nada aqui

# draft
placeholder_program_filtered = Nenhum arquivo para { $filter } aqui

# draft
placeholder_program_filtered_all_detail = O programa pede { $filter }. Escolha { $all } na barra para ver todos os arquivos.

# draft
placeholder_program_filtered_detail = O programa pede { $filter }. Escolha Todos os arquivos na barra para ver todos os arquivos.

# draft
placeholder_reading = Lendo os detalhes dos arquivos…

# draft
placeholder_reading_detail = Os arquivos que { $filter } mantém aparecem conforme são lidos.

# draft
placeholder_reading_files = Lendo os detalhes de { $count ->
        [one] um arquivo
       *[other] { $count } arquivos
    }…

# draft
placeholder_reopen_detail = Esta pasta está nele, e aparece aqui de novo quando ele voltar.

# draft
placeholder_retry = Tentar de novo

# draft
placeholder_show_all_files = Mostrar todos os arquivos

# draft
placeholder_show_companions = Mostrar arquivos ocultos e companheiros

# draft
placeholder_show_everything = Mostrar tudo

# draft
placeholder_show_hidden = Mostrar arquivos ocultos

# draft
placeholder_up = Ir para a pasta acima

# draft
planning_cancel = Cancelar

# draft
planning_working_out = { $command }: calculando as alterações…

# draft
player_cannot_play = Esta faixa não pode ser reproduzida aqui

# draft
player_continue_next = Tocar a próxima

# draft
player_continue_shuffle = Aleatório

# draft
player_continue_stop = Parar

# draft
player_no_file = { $path } não é um arquivo para reproduzir

# draft
player_nothing_selected = Nada selecionado toca

# draft
player_playlists_empty = Estas listas de reprodução não listam nenhuma faixa para tocar aqui

# draft
player_stop = Parar e soltar

# draft
player_title_artist = { $title } · { $artist }

# draft
preview_back_five = Voltar cinco segundos

# draft
preview_broken_link = Não há nada no destino do link

# draft
preview_close = Fechar pré-visualização

# draft
preview_close_find = Fechar a busca

# draft
preview_close_member = Fechar

# draft
preview_contents = Sumário

# draft
preview_continuous = Rolagem contínua

# draft
preview_converted_gone = O arquivo convertido sumiu

# draft
preview_copied_path = Caminho copiado

# draft
preview_copy_path = Copiar caminho

# draft
preview_count_by = Contar por

# draft
preview_drag_moves = Arrastar para mover a página

# draft
preview_each_picture_for = Cada imagem por

# draft
preview_facts = { $type_name } · { $size } · { $date }

# draft
preview_facts_size_date = { $size } · { $date }

# draft
preview_facts_type_date = { $type_name } · { $date }

# draft
preview_facts_type_size = { $type_name } · { $size }

# draft
preview_find = Localizar

# draft
preview_fit = Ajustar

# draft
preview_fit_width = Ajustar à largura

# draft
preview_forward_five = Avançar cinco segundos

# draft
preview_fullscreen = Tela cheia

# draft
preview_go_to_page = Ir para a página

# draft
preview_hex = Ver como hexadecimal

# draft
preview_hide_header = Esconder cabeçalho

# draft
preview_invalid_image = Imagem de pré-visualização inválida

# draft
preview_invalid_picture = imagem inválida

# draft
preview_large_file = Arquivo grande

# draft
preview_larger_text = Texto maior

# draft
preview_loading = Carregando…

# draft
preview_loading_content = Carregando…

# draft
preview_member_missing = O membro extraído sumiu

# draft
preview_member_outside = Um membro foi escrito fora do seu diretório

# draft
preview_more = Mais

# draft
preview_next_match = Próxima ocorrência

# draft
preview_next_picture = Próxima imagem

# draft
preview_none = Sem pré-visualização

# draft
preview_nothing_shown = Nada é mostrado

# draft
preview_nothing_shows = Nada mostra este arquivo

# draft
preview_nothing_to_peek = nada para espiar

# draft
preview_number = { $number }

# draft
preview_of_total = / { $total }

# draft
preview_open_external = Abrir externamente

# draft
preview_page_field = Página

# draft
preview_panel = Pré-visualização

# draft
preview_panel_said = { $name }, { $facts }

# draft
preview_peek_fullscreen_keys = Espaço ou Escape para fechar · setas para mover · F tela cheia

# draft
preview_peek_keys = Espaço ou Escape para fechar · setas para mover

# draft
preview_peek_player_keys = Espaço reproduzir/pausar · setas avançar · M silenciar · F tela cheia · Escape sair

# draft
preview_peek_player_seek_keys = Espaço reproduzir/pausar · Esquerda e Direita avançar ou voltar · Para cima e Para baixo mudar de arquivo · M silenciar · F tela cheia · Escape sair

# draft
preview_peek_player_walk_keys = Espaço reproduzir/pausar · setas mudar de arquivo · M silenciar · F tela cheia · Escape sair

# draft
preview_peek_said = { $facts }. { $hint }

# draft
preview_picture_reader_failed = o leitor da imagem falhou

# draft
preview_pixels_said = { $width } × { $height } pixels

# draft
preview_player_said = Reprodutor: { $name }

# draft
preview_previous_match = Ocorrência anterior

# draft
preview_previous_picture = Imagem anterior

# draft
preview_printed_pages = Páginas impressas

# draft
preview_properties = Propriedades

# draft
preview_results = { $count ->
        [one] { $count } resultado
       *[other] { $count } resultados
    }

# draft
preview_shown_as_written = Mostrado como escrito: { $error }

# draft
preview_slideshow = Apresentação

# draft
preview_slideshow_pace = { $seconds } s

# draft
preview_slideshow_pause = Pausar a apresentação

# draft
preview_slideshow_play = Iniciar a apresentação

# draft
preview_smaller_text = Texto menor

# draft
preview_source = Fonte

# draft
preview_source_tip = O próprio texto do arquivo, como escrito

# draft
preview_stand_in_every = { $name } encontraria todos os arquivos: dê parte do seu nome

# draft
preview_stand_in_gone = O arquivo que representa a pasta sumiu

# draft
preview_stand_in_path = { $name } é um caminho: liste um nome de arquivo

# draft
preview_stand_in_twice = { $name } está listado duas vezes

# draft
preview_stand_ins = Arquivos mostrados para pastas…

# draft
preview_too_many_pixels = Grande demais para pré-visualizar ({ $width } × { $height } pixels, mais que { $megapixels ->
        [one] { $megapixels } megapixel
       *[other] { $megapixels } megapixels
    })

# draft
preview_turn = 3D

# draft
preview_turn_tip = O modelo girado em 3D, ou a sua imagem

# draft
preview_unavailable = Pré-visualização indisponível

# draft
preview_video_at = { $seconds } s

# draft
preview_video_at_of = { $seconds } s / { $total } s

# draft
preview_video_still = Imagem do vídeo · { $width } × { $height }

# draft
preview_viewer_reveal = Mostrar no Skwir

# draft
preview_volume_device = Dispositivo

# draft
preview_volume_filesystem = Sistema de arquivos

# draft
preview_volume_free = Livre

# draft
preview_volume_free_gist = { $free } livres

# draft
preview_volume_free_of = { $free } de { $total }

# draft
preview_volume_mounted_at = Montado em

# draft
preview_volume_name = Volume

# draft
preview_volume_read_only = Somente leitura

# draft
preview_volume_read_only_value = Nada nele pode mudar

# draft
preview_whole = Pré-visualização completa

# draft
preview_whole_tip = Todo este arquivo, além do tamanho que uma pré-visualização mantém

# draft
preview_zoom = Zoom e ajuste

# draft
preview_zoom_fit = Ajustar

# draft
preview_zoom_in = Ampliar

# draft
preview_zoom_out = Reduzir

# draft
preview_zoom_percent = { $percent }%

# draft
preview_zoom_width = Largura

# draft
profile_distance_kilometres = { $kilometres } km

# draft
profile_distance_metres = { $metres } m

# draft
profile_length_planned = Planejado: { $length }

# draft
profile_metres = { $metres } m

# draft
profile_readout = { $along } · { $altitude }

# draft
profile_readout_ground = { $along } · { $altitude } acima do solo

# draft
profile_readout_takeoff = { $along } · { $altitude } acima da decolagem

# draft
prompt_ask_needs = ui.ask precisa de um comando e de um campo

# draft
prompt_cancel = Cancelar

# draft
prompt_confirm_keys = Enter para confirmar, Escape para cancelar

# draft
prompt_delete = Excluir

# draft
prompt_describe_acts = o describe de ui.ask roda conforme o texto é digitado, antes de ser respondido: { $command } faz mais que responder

# draft
prompt_describe_no_command = o describe de ui.ask não nomeia nenhum comando

# draft
prompt_describe_unknown = o describe de ui.ask nomeia um comando desconhecido: { $command }

# draft
prompt_find = Encontrar

# draft
prompt_find_placeholder = Parte de um nome (maiúsculas: caixa exata)

# draft
prompt_finish_in_background = Terminar em segundo plano

# draft
prompt_go = Ir

# draft
prompt_keep_window = Manter a janela

# draft
prompt_offset_placeholder = Deslocamento (decimal ou 0x hexadecimal)

# draft
prompt_ok = OK

# draft
prompt_password_placeholder = Senha

# draft
prompt_quit_keys = Enter para terminar em segundo plano

# draft
prompt_remember = Lembrar no chaveiro

# draft
prompt_replace = Substituir

# draft
prompt_stop_and_quit = Interromper e sair

# draft
prompt_working_out = Calculando o que isto faz…

# draft
properties_access = Acesso

# draft
properties_access_change = Alterar

# draft
properties_access_of = Acesso de { $what }

# draft
properties_access_placeholder = Como o chmod aceita: 644, u+x, go-w, a=rX

# draft
properties_accessed = Último acesso

# draft
properties_accessed_folder_tip = Quando foi listada por último, até onde o sistema anota: a maioria anota raramente ou nunca, para poupar a unidade.

# draft
properties_accessed_tip = Quando foi lido por último, até onde o sistema anota: a maioria anota raramente ou nunca, para poupar a unidade.

# draft
properties_add = Adicionar…

# draft
properties_agree = Fazer com que concordem

# draft
properties_album = Álbum

# draft
properties_allow_running = Permitir execução

# draft
properties_also_inside = Também tudo dentro

# draft
properties_append_only = Somente anexar

# draft
properties_append_only_value = Só pode crescer

# draft
properties_artist = Artista

# draft
properties_at_least = Pelo menos { $size }

# draft
properties_at_least_stopped = Pelo menos { $size }, interrompido

# draft
properties_audio_tracks = Faixas de áudio

# draft
properties_beside = Ao lado de

# draft
properties_beside_it = Ao lado dele

# draft
properties_by_the_drive = Pela unidade

# draft
properties_can_run = Pode executar

# draft
properties_change = Alterar…

# draft
properties_changed = Alterado

# draft
properties_changed_tip = Quando algo sobre ele mudou por último: seu conteúdo, ou o que se diz dele (seu nome, permissões, dono, etiquetas).

# draft
properties_changes = Altera

# draft
properties_comment = Comentário

# draft
properties_comment_placeholder = Um comentário sobre este item (vazio o remove)

# draft
properties_comment_save = Salvar

# draft
properties_companion_of = { $name }

# draft
properties_companion_of_gone = { $name }, que sumiu

# draft
properties_compressed = Comprimido

# draft
properties_contains = Contém

# draft
properties_contains_nothing = Nada

# draft
properties_copied = Copiado { $what }

# draft
properties_copy_link = Copiar

# draft
properties_count = Contar

# draft
properties_count_again = Contar de novo

# draft
properties_count_stop = Parar

# draft
properties_created = Criado

# draft
properties_created_tip = Quando foi criado nesta unidade: o de uma cópia é quando ela foi copiada, o que pode ser depois de Modificado.

# draft
properties_deleted = Excluído

# draft
properties_deleted_from = Excluído de

# draft
properties_deleted_tip = Quando foi posto na Lixeira, como a Lixeira anotou.

# draft
properties_detail_gist = { $label }: { $value }

# draft
properties_differs_in = Difere em

# draft
properties_dimensions = Dimensões

# draft
properties_dimensions_value = { $width } × { $height } px

# draft
properties_downloaded_from = Baixado de

# draft
properties_downloaded_from_what = baixado de

# draft
properties_drive_read_only = A unidade é somente leitura

# draft
properties_drives_inside = { $count ->
        [one] { $count } unidade montada dentro
       *[other] { $count } unidades montadas dentro
    }

# draft
properties_drives_read_only = Uma unidade em que estão é somente leitura

# draft
properties_duration = Duração

# draft
properties_edit = Editar…

# draft
properties_encrypted = Criptografado

# draft
properties_exact_size = { $size } ({ $bytes ->
       *[other] { $bytes } bytes
    })

# draft
properties_files_and_folders = { $files ->
        [one] { $files } arquivo
       *[other] { $files } arquivos
    }, { $folders ->
        [one] { $folders } pasta
       *[other] { $folders } pastas
    }

# draft
properties_folder = Pasta

# draft
properties_folders_and_files = { $folders ->
        [one] { $folders } pasta
       *[other] { $folders } pastas
    }, { $files ->
        [one] { $files } arquivo
       *[other] { $files } arquivos
    }

# draft
properties_found_on = Encontrado em

# draft
properties_found_on_what = encontrado em

# draft
properties_from_plugin = de { $plugin }

# draft
properties_give_to_group = Dar { $what } ao grupo

# draft
properties_group = Grupo

# draft
properties_group_can = O grupo pode

# draft
properties_group_may = O que o grupo dele pode fazer com { $what }

# draft
properties_hard_links = Links físicos

# draft
properties_immutable = Imutável

# draft
properties_immutable_value = Ninguém pode alterá-lo, renomeá-lo ou excluí-lo

# draft
properties_in_all = Ao todo

# draft
properties_kept_in = Guardado em

# draft
properties_lead_comment = Comentário: { $gist }

# draft
properties_lead_deleted_from = Excluído de { $gist }

# draft
properties_lead_downloaded_from = Baixado de { $gist }

# draft
properties_lead_field = { $field }: { $gist }

# draft
properties_lead_found_on = Encontrado em { $gist }

# draft
properties_lead_lasts = Dura { $gist }

# draft
properties_lead_modified = Modificado { $gist }

# draft
properties_lead_on = Em { $gist }

# draft
properties_lead_owned_by = Dono: { $gist }

# draft
properties_level_create = Criar e excluir itens

# draft
properties_level_list = Apenas listar itens

# draft
properties_level_none = Nada

# draft
properties_level_open = Abrir itens

# draft
properties_level_read = Ler

# draft
properties_level_read_write = Ler e escrever

# draft
properties_level_write_only = Somente escrever

# draft
properties_links_to = Aponta para

# draft
properties_mixed = Vários

# draft
properties_modified = Modificado

# draft
properties_modified_folder_tip = Quando um nome nela foi adicionado, removido ou renomeado por último; não quando um arquivo nela mudou.

# draft
properties_modified_tip = Quando seu conteúdo mudou por último. Uma cópia, ou um arquivo descompactado, pode manter a data do original.

# draft
properties_name = Nome

# draft
properties_named_id = { $name } ({ $id })

# draft
properties_no = Não

# draft
properties_not_counted = Não contabilizado

# draft
properties_now = Agora

# draft
properties_of_which = Dos quais

# draft
properties_on_disk = No disco

# draft
properties_open_link = Abrir

# draft
properties_others_can = Outros podem

# draft
properties_others_may = O que outros podem fazer com { $what }

# draft
properties_owner = Proprietário

# draft
properties_owner_can = O proprietário pode

# draft
properties_owner_changes = Somente o proprietário pode mudar quem pode usá-lo

# draft
properties_owner_changes_them = Somente o proprietário deles pode mudar quem pode usá-los

# draft
properties_owner_may = O que o proprietário pode fazer com { $what }

# draft
properties_pages = Páginas

# draft
properties_pages_gist = { $count ->
        [one] { $count } página
       *[other] { $count } páginas
    }

# draft
properties_path = Caminho

# draft
properties_path_not_text = O caminho não é texto que a área de transferência possa guardar

# draft
properties_rating = Avaliação

# draft
properties_read_only = Somente leitura

# draft
properties_read_only_value = Não pode ser alterado

# draft
properties_restore_to_change = Restaure-o para mudar quem pode usá-lo

# draft
properties_runs_everyone = Todos

# draft
properties_runs_group = Seu grupo

# draft
properties_runs_group_others = Seu grupo e outros

# draft
properties_runs_no_one = Ninguém

# draft
properties_runs_others = Outros

# draft
properties_runs_owner = Seu proprietário

# draft
properties_runs_owner_group = Seu proprietário e grupo

# draft
properties_runs_owner_others = Seu proprietário e outros

# draft
properties_selected = Selecionados

# draft
properties_set_by_you = definido por você

# draft
properties_setgid = Executa como seu grupo

# draft
properties_setgid_folder = Novos itens assumem o grupo da pasta

# draft
properties_setuid = Executa como seu proprietário, quem quer que o inicie

# draft
properties_setuid_folder = Set-user-ID

# draft
properties_show_folder = Mostrar

# draft
properties_size = Tamanho

# draft
properties_so_far = { $size } até agora…

# draft
properties_special = Especial

# draft
properties_sticky = Somente o proprietário de um item pode renomeá-lo ou excluí-lo

# draft
properties_stop_running = Parar execução

# draft
properties_subtitles = Legendas

# draft
properties_suggested_by = sugerido por { $model } · { $confidence }%

# draft
properties_tags = Etiquetas

# draft
properties_target_items = { $count ->
        [one] { $count } item
       *[other] { $count } itens
    }

# draft
properties_target_named = { $name }

# draft
properties_total_size = Tamanho total

# draft
properties_track_title = Título

# draft
properties_type = Tipo

# draft
properties_unknown = Desconhecido

# draft
properties_unlisted = { $count ->
        [one] { $count } pasta não pôde ser listada
       *[other] { $count } pastas não puderam ser listadas
    }

# draft
properties_unread = { $count ->
        [one] { $count } item não pôde ser lido
       *[other] { $count } itens não puderam ser lidos
    }

# draft
properties_unreadable = Ilegível

# draft
properties_value_list = { $items }

# draft
properties_yes = Sim

# draft
quick_filters_alike = { $count ->
       *[other] todos os { $count } arquivos são iguais
    }

# draft
quick_filters_alike_kind = { $count ->
       *[other] todos os { $count } arquivos são { $kind }
    }

# draft
quick_filters_alike_kind_year = { $count ->
       *[other] todos os { $count } arquivos são { $kind } de { $year }
    }

# draft
quick_filters_alike_one = um arquivo

# draft
quick_filters_alike_one_kind = um arquivo ({ $kind })

# draft
quick_filters_alike_one_kind_year = um arquivo ({ $kind }, { $year })

# draft
quick_filters_alike_one_year = um arquivo ({ $year })

# draft
quick_filters_alike_year = { $count ->
       *[other] todos os { $count } arquivos são de { $year }
    }

# draft
quick_filters_all_archive = arquivos compactados

# draft
quick_filters_all_audio = músicas e áudio

# draft
quick_filters_all_document = documentos

# draft
quick_filters_all_folder = pastas

# draft
quick_filters_all_font = fontes

# draft
quick_filters_all_hidden = Todos os arquivos aqui estão ocultos pelos filtros

# draft
quick_filters_all_image = imagens

# draft
quick_filters_all_presentation = apresentações

# draft
quick_filters_all_program = programas

# draft
quick_filters_all_spreadsheet = planilhas

# draft
quick_filters_all_text = texto e código

# draft
quick_filters_all_video = vídeos

# draft
quick_filters_counting = Contando os arquivos…

# draft
quick_filters_in_tag = Em { $tag }

# draft
quick_filters_kind = Categoria

# draft
quick_filters_modified = Modificado

# draft
quick_filters_modified_in = Modificado em { $year }

# draft
quick_filters_no_files = Nenhum arquivo aqui

# draft
quick_filters_nothing = Nada para filtrar

# draft
quick_filters_nothing_alike = Nada para filtrar: { $alike }

# draft
quick_filters_one_archive = arquivo compactado

# draft
quick_filters_one_audio = áudio

# draft
quick_filters_one_document = documento

# draft
quick_filters_one_folder = pasta

# draft
quick_filters_one_font = fonte

# draft
quick_filters_one_image = imagem

# draft
quick_filters_one_presentation = apresentação

# draft
quick_filters_one_program = programa

# draft
quick_filters_one_spreadsheet = planilha

# draft
quick_filters_one_text = texto

# draft
quick_filters_one_video = vídeo

# draft
quick_filters_only_folders = Nenhum arquivo aqui, só pastas

# draft
quick_filters_reading = Lendo os detalhes de { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    }…

# draft
quick_filters_tag_tip = { $tag } · Alt+clique: nenhum marcado assim

# draft
quick_filters_with = Com

# draft
reader_find_field = Localizar no documento…

# draft
reader_invalid_bitmap = bitmap de documento inválido

# draft
reader_match_of = { $at } / { $count }

# draft
reader_match_of_most = { $at } / { $count }+

# draft
reader_next_page = Próxima página

# draft
reader_no_match = Nenhuma ocorrência

# draft
reader_page_printed_refused = Digite um número de página impresso no documento, de { $first } a { $last }

# draft
reader_page_refused = Digite um número de página de 1 a { $last }

# draft
reader_page_waits = Página { $number }…

# draft
reader_previous_page = Página anterior

# draft
reader_said_page = Página { $page } de { $pages }

# draft
reader_searching = Procurando…

# draft
reader_unit_pages = Páginas

# draft
records_add_accept = Adicionar

# draft
records_choice_rows = ({ $first }, { $second }, …)

# draft
records_choice_rows_one = ({ $first }, …)

# draft
records_count = { $count }

# draft
records_edit = Editar

# draft
records_edit_title = Editar { $record }

# draft
records_file_not_text = { $file } não foi adicionado: as configurações não podem guardar seu nome, que não é texto

# draft
records_filter = Filtrar

# draft
records_filter_label = Filtrar a lista

# draft
records_found_of = { $found } de { $count }

# draft
records_group_count = { $count }

# draft
records_keyring_failed = O chaveiro não o guardou: { $error }

# draft
records_keyring_kept = O chaveiro guardou um segredo do registro removido: { $error }

# draft
records_keyring_label = skwir: { $record } ({ $setting })

# draft
records_keyring_not_forgotten = O chaveiro não esqueceu o segredo: { $error }

# draft
records_keyring_not_given_back = O chaveiro guardou um segredo de um registro não salvo: { $error }

# draft
records_none_found = Nenhum encontrado

# draft
records_none_match = Nada corresponde a { $filter }

# draft
records_none_yet = Nenhum ainda

# draft
records_not_saved_closed = { $record } não foi salvo em { $setting }: { $error }

# draft
records_remove = Remover

# draft
records_remove_confirm = Clique de novo para remover

# draft
records_save = Salvar

# draft
records_show_all = Mostrar todos os { $count }

# draft
records_show_fewer = Mostrar menos

# draft
reference_item = { $written }, { $says }

# draft
reference_item_gives = { $written }, { $says }, { $gives }

# draft
reference_tip = O que ele aceita

# draft
reference_tip_keys = O que ele aceita · { $keys }

# draft
renamebulk_cancel = Cancelar

# draft
renamebulk_case = Caixa

# draft
renamebulk_case_lower = minúsculas

# draft
renamebulk_case_sentence = Caixa de frase

# draft
renamebulk_case_title = Caixa de título

# draft
renamebulk_case_unchanged = Inalterada

# draft
renamebulk_case_upper = MAIÚSCULAS

# draft
renamebulk_dialog = Renomear em lote

# draft
renamebulk_keys = Tab alterna campos · Enter renomeia (desfazível) · Esc cancela

# draft
renamebulk_keys_case = Tab alterna campos · { $case } muda a caixa · Enter renomeia (desfazível) · Esc cancela

# draft
renamebulk_keys_case_reference = Tab alterna campos · { $case } muda a caixa · { $reference } diz o que um campo aceita · Enter renomeia (desfazível) · Esc cancela

# draft
renamebulk_keys_reference = Tab alterna campos · { $reference } diz o que um campo aceita · Enter renomeia (desfazível) · Esc cancela

# draft
renamebulk_more = { $count ->
        [one] … mais { $count }
       *[other] … mais { $count }
    }

# draft
renamebulk_no_changes = Nenhuma mudança de nome

# draft
renamebulk_regex = Expressão regular

# draft
renamebulk_regex_placeholder = Opcional: um padrão sobre o nome inteiro

# draft
renamebulk_rename = Renomear

# draft
renamebulk_replacement = Substituição

# draft
renamebulk_replacement_placeholder = Opcional: o que cada ocorrência se torna, $1 para seu primeiro grupo

# draft
renamebulk_selection_changed = A seleção mudou desde que isto abriu: abra de novo

# draft
renamebulk_start = Início

# draft
renamebulk_template = Modelo

# draft
renamebulk_title = { $count ->
        [one] Renomear 1 item
       *[other] Renomear { $count } itens
    }

# draft
restart_dialog = O Skwir não pode reiniciar enquanto outro programa espera a resposta da sua caixa de diálogo Abrir ou Salvar: responda-a primeiro

# draft
restart_editing = O Skwir não pode reiniciar enquanto um arquivo criptografado está sendo editado: termine a edição primeiro

# draft
restart_no_program = O Skwir não sabe onde está o seu programa: saia e inicie-o você mesmo

# draft
restart_not_kept = O Skwir não pode guardar as suas janelas para uma reinicialização: { $error }

# draft
restart_under_way = O Skwir não pode reiniciar enquanto houver operações em andamento: reinicie-o quando terminarem

# draft
restart_viewer = O Skwir não pode reiniciar enquanto uma janela do visualizador estiver aberta: feche-a primeiro

# draft
review_agent_asks = Age sem um plano para revisar: permita desta vez, ou recuse e o agente será avisado.

# draft
review_agent_hint = Enter permite uma vez, Esc recusa

# draft
review_agent_stopped_waiting = O agente parou de esperar: nada foi executado

# draft
review_all_left_out = Todas as etapas estão de fora, pois aquilo em que atuam mudou desde que o plano foi feito: descarte o plano

# draft
review_all_left_out_hint = Todas as etapas estão de fora, pois aquilo em que atuam mudou: Esc descarta

# draft
review_allow = Permitir

# draft
review_apply = Aplicar

# draft
review_apply_hint = Enter aplica (desfazível), Esc descarta

# draft
review_cancel = Cancelar

# draft
review_cannot_apply = Não é possível aplicar: resolva os conflitos primeiro

# draft
review_checking = Verificando…

# draft
review_checking_steps = Verificando cada etapa…

# draft
review_clashes_cancelled_copy = Cancelado: nada foi copiado

# draft
review_clashes_cancelled_link = Cancelado: nenhum link foi criado

# draft
review_clashes_cancelled_move = Cancelado: nada foi movido

# draft
review_clashes_stopped_waiting = Parou de esperar: nada foi feito

# draft
review_connect = Conectar

# draft
review_connection_asks = Nada é enviado ao servidor até você responder.

# draft
review_connection_cancelled = Cancelado: nada foi conectado

# draft
review_connection_hint = Enter conecta, Esc cancela

# draft
review_connection_stopped_waiting = Parou de esperar: nada foi conectado

# draft
review_copy_anyway = Copiar mesmo assim

# draft
review_copy_stopped_waiting = A cópia parou de esperar: nada foi copiado

# draft
review_discard = Descartar

# draft
review_discarded = Proposta descartada: { $title }

# draft
review_has_conflicts = Esta proposta tem conflitos; descarte-a ou corrija-os

# draft
review_keep_unsure = Manter as incertas

# draft
review_kept = { $count ->
        [one] { $kept } de { $count } etapa mantida
       *[other] { $kept } de { $count } etapas mantidas
    }

# draft
review_kept_and_waiting = { $count ->
        [one] { $kept } de { $count } etapa mantida
       *[other] { $kept } de { $count } etapas mantidas
    } · { $waiting } mais esperando

# draft
review_leave_out_unsure = Deixar de fora as incertas

# draft
review_mark_percent = { $percent }%

# draft
review_marked_hint = Espaço mantém ou deixa de fora uma etapa, Enter aplica o que está mantido (desfazível), Esc descarta

# draft
review_names_taken = { $count ->
        [one] { $count } nome já ocupado: você escolhe o que acontece com ele conforme é aplicado (aqui mostrados como ambos mantidos, pastas mescladas).
       *[other] { $count } nomes já ocupados: você escolhe o que acontece com eles conforme é aplicado (aqui mostrados como ambos mantidos, pastas mescladas).
    }

# draft
review_none_unsure = Nenhuma etapa que você pode manter ou deixar de fora é incerta

# draft
review_note_then_names_taken = { $said } { $asked }

# draft
review_nothing_kept = Todas as etapas estão de fora: marque uma para aplicar, ou descarte o plano

# draft
review_nothing_kept_hint = Nada mantido para aplicar: Espaço mantém uma etapa, Esc descarta

# draft
review_nothing_kept_unsure_hint = Nada mantido para aplicar: { $keys } mantém as incertas, Espaço mantém uma etapa, Esc descarta

# draft
review_proposed = Proposta: { $title }

# draft
review_proposes = { $who } propõe: { $title }

# draft
review_refuse = Recusar

# draft
review_refused = Recusado: o agente foi avisado

# draft
review_room_asks = Nada é copiado até você responder.

# draft
review_room_cancelled = Cancelado: nada foi copiado

# draft
review_room_hint = Enter copia mesmo assim, Escape cancela

# draft
review_step_already_done = já feito

# draft
review_step_conflict = { $change } — { $reason }

# draft
review_step_conflicts = conflito

# draft
review_step_left_out = deixada de fora

# draft
review_step_left_out_line = { $change } — { $reason }

# draft
review_step_mark_said = { $reason } ({ $percent }% de certeza)

# draft
review_step_pending = pendente

# draft
review_step_pending_for_good = pendente, sem desfazer

# draft
review_step_said = { $step }, { $status }

# draft
review_steps = { $count ->
        [one] { $count } etapa
       *[other] { $count } etapas
    }

# draft
review_steps_and_waiting = { $count ->
        [one] { $count } etapa
       *[other] { $count } etapas
    } · { $waiting } mais esperando

# draft
review_steps_group = { $count ->
        [one] Etapas, { $kept } de { $count } mantida
       *[other] Etapas, { $kept } de { $count } mantidas
    }

# draft
review_waiting = { $waiting } mais esperando

# draft
review_within = Em { $folder }

# draft
search_bar_advanced_tip = A parte da pesquisa que nenhum chip contém

# draft
search_bar_all_of = Tudo de { $category }

# draft
search_bar_chip = { $facet }: { $value }

# draft
search_bar_depth_below = A pesquisa olha também as subpastas · somente esta pasta

# draft
search_bar_depth_below_keys = A pesquisa olha também as subpastas · somente esta pasta ({ $keys })

# draft
search_bar_depth_folder = As palavras filtram somente esta pasta · suas subpastas também são pesquisadas

# draft
search_bar_depth_folder_keys = As palavras filtram somente esta pasta · suas subpastas também são pesquisadas ({ $keys })

# draft
search_bar_depth_here = A pesquisa olha somente esta pasta · suas subpastas também

# draft
search_bar_depth_here_keys = A pesquisa olha somente esta pasta · suas subpastas também ({ $keys })

# draft
search_bar_depth_listed = { $pill } · pesquisado como lista

# draft
search_bar_edit = Editar…

# draft
search_bar_edit_address = Editar o endereço como texto

# draft
search_bar_edit_search = Editar a pesquisa como texto

# draft
search_bar_facets_folder = Filtrar esta pasta por nome, tipo, data, tamanho ou etiqueta

# draft
search_bar_facets_search = Restringir a pesquisa por nome, tipo, data, tamanho, etiqueta ou conteúdo

# draft
search_bar_filter = Filtrar

# draft
search_bar_folder_tip = { $pill } · somente esta pasta, não é uma pesquisa

# draft
search_bar_lens_tip = { $pill } · mantido ao ir para outras pastas e pesquisas, até ser retirado

# draft
search_bar_not_tagged = Sem etiqueta

# draft
search_bar_remove = Remover

# draft
search_bar_remove_pill = Remover { $pill }

# draft
search_bar_tag = Etiqueta

# draft
search_bar_typed = { $text }

# draft
sequence_nothing_follows = Nada segue estas teclas aqui

# draft
sequence_then = depois

# draft
session_chooser_setting = A visualização, a pré-visualização e o tamanho das janelas que respondem aos diálogos Abrir e Salvar de outros programas, e a visualização das que pedem imagens ou filmes

# draft
session_place_names_setting = Os nomes dados na barra lateral aos locais que ela oferece, que toda janela diz

# draft
session_setting = A visualização, a divisão, a pré-visualização e a linha do tempo da última janela

# draft
settings_activity_opens = Abrir a Atividade sozinha

# draft
settings_activity_opens_description = A Atividade abre acima do rodapé, sobre os arquivos, com o progresso de uma operação, sua velocidade e seus botões, quando uma operação pedida na janela dura.

# draft
settings_activity_opens_description_more = Sua seta a recolhe no rodapé até o que roda terminar; a próxima operação longa a abre de novo. Desligada, ela só abre pela faixa do rodapé, ou por Ctrl+Shift+J.

# draft
settings_activity_unfold = Abrir a Atividade depois de

# draft
settings_activity_unfold_description = Quanto tempo uma operação pedida por você roda antes de a Atividade abrir.

# draft
settings_activity_unfold_description_more = Até lá, e para qualquer coisa mais rápida, a faixa do rodapé diz como vai.

# draft
settings_add_folder_choose = Adicionar

# draft
settings_after_restart = Aplica-se após reiniciar

# draft
settings_all_default = Toda configuração já tem seu valor padrão.

# draft
settings_automatic = Automático

# draft
settings_browse = Procurar…

# draft
settings_browse_choose = Escolher

# draft
settings_buttons_for_views = Mostrar botões de visualização

# draft
settings_buttons_for_views_data = As visualizações com um botão ao lado do endereço (true) ou cujo botão foi removido (false), por id; qualquer outra tem um botão se mostra os arquivos como estão listados (list, grid, columns)

# draft
settings_buttons_for_views_description = Mostrar um botão para cada visualização ao lado do endereço: lista, grade, colunas, e qualquer outra visualização com botão no menu dos botões.

# draft
settings_buttons_for_views_description_more = Desligado, um botão representa todas: ele mostra a visualização exibida e abre o menu Visualizar, como em um painel estreito demais para elas; um clique com o botão direito nele ainda escolhe os botões.

# draft
settings_cards = Cartões

# draft
settings_cards_description = Desenhar os painéis, as partes da pré-visualização e o terminal como cartões sobre a moldura da janela, separados por um vão em vez de linhas.

# draft
settings_cards_description_more = A barra lateral, as abas e os botões da janela ficam na moldura. Com a janela dividida, a linha superior do painel ativo fica sublinhada e o outro painel um tom mais escuro. O vão entre dois cartões é a borda para arrastar. Desligado, as áreas da janela são separadas por linhas, como nas versões anteriores.

# draft
settings_choice_now_said = { $choice }, agora { $now }

# draft
settings_choices = Opções

# draft
settings_choices_none = Nenhuma opção corresponde ao que está digitado

# draft
settings_chooser_folders_kept_state = As pastas em que cada programa escolheu por último, pela janela que responde ao seu diálogo Abrir ou Salvar, pelo id do programa ("" para um sem id): as dez últimas, mais novas primeiro (folders), e quando escolheu por último (used, segundos desde 1970)

# draft
settings_close = Fechar

# draft
settings_code_appearance = Claro ou escuro

# draft
settings_code_appearance_description = Desenhar arquivos-fonte e código em documentos em claro ou escuro.

# draft
settings_code_appearance_description_more = Automático segue o tema do Skwir; Claro ou Escuro mantém o código no tema escolhido abaixo para essa aparência, com sua margem, seleção e fundo, seja qual for a aparência do Skwir.

# draft
settings_code_dark_theme = Tema escuro

# draft
settings_code_dark_theme_description = As cores de arquivos-fonte e de código em documentos quando o código é desenhado escuro: enquanto o Skwir parece escuro, ou sempre que Claro ou escuro acima estiver definido como Escuro.

# draft
settings_code_dark_theme_description_more = Padrão é o tema de código da paleta que Cores de escolhe, quando ela tem um para essa aparência, senão o do próprio Skwir, em seu fundo escuro; um tema traz seu próprio fundo, negrito e itálico. Os temas que você adicionou ao bat, em sua pasta de temas, seguem os do próprio bat.

# draft
settings_code_engine = Automático usa

# draft
settings_code_engine_description = Qual gramática colore uma linguagem deixada em Automático abaixo quando tanto o bat quanto uma gramática tree-sitter a conhecem.

# draft
settings_code_engine_description_more = Com bat primeiro, a gramática do bat a colore, ou uma que você adicionou ao bat ou ao Sublime Text; com Tree-sitter primeiro, a gramática tree-sitter. Uma linguagem que só um deles conhece é colorida por esse. O Tree-sitter colore o que a pré-visualização mantém inteiro; um arquivo maior é colorido pelo bat, senão mostrado sem cores.

# draft
settings_code_font = Fonte do código

# draft
settings_code_font_description = A fonte de arquivos-fonte e de texto, de código em documentos, da visão de bytes e do terminal, em que cada letra ocupa a mesma largura.

# draft
settings_code_font_description_more = Automático é a fonte monoespaçada do seu ambiente, como Fontes de a lê, senão a do próprio Skwir.

# draft
settings_code_light_theme = Tema claro

# draft
settings_code_light_theme_description = As cores de arquivos-fonte e de código em documentos quando o código é desenhado claro: enquanto o Skwir parece claro, ou sempre que Claro ou escuro acima estiver definido como Claro.

# draft
settings_code_light_theme_description_more = Padrão é o tema de código da paleta que Cores de escolhe, quando ela tem um para essa aparência, senão o do próprio Skwir, em seu fundo claro; um tema traz seu próprio fundo, negrito e itálico. Os temas que você adicionou ao bat, em sua pasta de temas, seguem os do próprio bat.

# draft
settings_code_text_size = Tamanho do texto do código

# draft
settings_code_text_size_description = O tamanho de arquivos-fonte e de texto, da visão de bytes e do terminal; 100% é o tamanho da fonte monoespaçada do seu ambiente onde ele informa um.

# draft
settings_code_text_size_now = O tamanho de arquivos-fonte e de texto, da visão de bytes e do terminal; 100% é o tamanho da fonte monoespaçada do seu ambiente onde ele informa um, agora { $points } pt.

# draft
settings_code_theme_more = os temas que você adicionou ao bat

# draft
settings_colors_from = Cores de

# draft
settings_colors_from_description = De onde o Skwir tira suas cores: do seu ambiente, ou de uma das paletas do Skwir.

# draft
settings_colors_from_description_more = Automático lê as cores que seu ambiente escreve para seus aplicativos (as do Mandara), senão as do seu ambiente (o esquema de cores do Plasma, a paleta do LXQt, o tema do Omarchy, o tema GTK que GNOME, MATE, Cinnamon ou Xfce informam), senão as cores do GTK (seu tema, com sua própria folha de estilo GTK por cima, onde um shell de ambiente como Noctalia, Caelestia ou Dux Shell escreve suas cores), senão o esquema de cores do qt6ct, qt5ct, qtengine ou hyprqt6engine; GTK ou Qt lê só as desse kit. Uma paleta mantém seu próprio destaque e traz suas cores de código e de terminal, cada uma em uma aparência clara e uma escura. Mais contraste, quando seu ambiente pede, é seguido seja o que for escolhido.

# draft
settings_colors_from_macos = De onde o Skwir tira suas cores: do macOS, ou de uma das paletas do Skwir.

# draft
settings_colors_from_macos_more = Automático veste as cores com que o macOS desenha suas próprias janelas, com o destaque que você escolheu e seu Aumentar contraste. Uma paleta mantém seu próprio destaque e traz suas cores de código e de terminal, cada uma em uma aparência clara e uma escura. Aumentar contraste é seguido seja o que for escolhido.

# draft
settings_colors_from_windows = De onde o Skwir tira suas cores: o destaque do Windows, ou uma das paletas do Skwir.

# draft
settings_colors_from_windows_more = Automático veste as cores do Skwir com o destaque que você escolheu nas configurações do Windows, ou as cores de um tema de contraste enquanto um estiver ativo. Uma paleta mantém seu próprio destaque e traz suas cores de código e de terminal, cada uma em uma aparência clara e uma escura. A necessidade de mais contraste de um tema de contraste é seguida seja o que for escolhido.

# draft
settings_contents_pinned = Manter o sumário aberto

# draft
settings_contents_pinned_description = Manter o sumário de um documento ou de um livro aberto ao lado enquanto você lê, com o texto ou as páginas estreitados para abrir espaço.

# draft
settings_contents_pinned_description_more = Desligado, eles abrem sobre o que você lê e se fecham quando você escolhe uma parte. O alfinete no topo do sumário também o altera.

# draft
settings_dark = Escuro

# draft
settings_dates = Datas

# draft
settings_dates_description = Datas amigáveis leem-se como Hoje 14:02, Terça-feira 09:30 ou 12 mar, com a hora exata em uma dica.

# draft
settings_dates_description_more = ISO mostra 2026-03-12 14:02 em todo lugar.

# draft
settings_dates_friendly = Amigáveis

# draft
settings_dates_iso = ISO 8601

# draft
settings_diagram_colors = Cores dos diagramas

# draft
settings_diagram_colors_description = Desenhar os diagramas Mermaid de um documento nas cores do Mermaid ou nas do Skwir.

# draft
settings_diagram_colors_description_more = As do Mermaid são seu tema claro, como o GitHub o mostra, ou seu tema escuro quando o Skwir está escuro. As cores que um diagrama dá a si mesmo são mantidas em qualquer caso.

# draft
settings_diagram_colors_mermaid = As do Mermaid

# draft
settings_diagram_colors_skwir = As do Skwir

# draft
settings_dialog = Configurações

# draft
settings_dialog_follows = Os diálogos seguem suas janelas

# draft
settings_dialog_follows_description = Quando você volta a um diálogo Abrir ou Salvar a partir de uma janela do Skwir, o diálogo vai para a pasta dessa janela, a menos que você tenha ido a outra pasta, selecionado arquivos ou digitado um filtro nele.

# draft
settings_dialog_follows_description_more = Voltar vai para onde o diálogo estava. Ctrl+G vai até lá estando isto ligado ou desligado.

# draft
settings_differ = { $count ->
        [one] { $count } configuração difere do padrão. Os plugins continuam ativados ou desativados como estão.
       *[other] { $count } configurações diferem dos padrões. Os plugins continuam ativados ou desativados como estão.
    }

# draft
settings_does_nothing = Não faz nada aqui. { $why }.

# draft
settings_drafts_told_state = Os idiomas cuja tradução foi dita ser um rascunho

# draft
settings_drag_image = Arquivos arrastados

# draft
settings_drag_image_description = Como vários arquivos aparecem enquanto você os arrasta.

# draft
settings_drag_image_description_more = Leque mantém o que você pegou na frente de mais dois inclinados atrás; Pilha põe mais dois sob ele, cada um um pouco mais baixo; Mosaico dispõe até quatro lado a lado, o último quadrado dizendo quantos mais; Único mostra só o que você pegou. Um selo os conta, exceto no mosaico. Um arquivo é sempre sua própria imagem.

# draft
settings_drag_image_fan = Leque

# draft
settings_drag_image_mosaic = Mosaico

# draft
settings_drag_image_pile = Pilha

# draft
settings_drag_image_single = Único

# draft
settings_edit_as_text = Editar como texto

# draft
settings_fewer_settings = Menos configurações

# draft
settings_file = Arquivo de configurações

# draft
settings_file_at = { $path }. Ele lista só o que difere dos padrões.

# draft
settings_file_chooser = Diálogos Abrir e Salvar

# draft
settings_file_chooser_already = Os diálogos Abrir e Salvar de outros programas já são { $chooser }

# draft
settings_file_chooser_already_desktop = O ambiente já escolhe o que responde aos diálogos Abrir e Salvar de outros programas

# draft
settings_file_chooser_applies = Aplica-se quando o portal do ambiente iniciar de novo, no próximo login

# draft
settings_file_chooser_chosen = Diálogos Abrir e Salvar de outros programas: { $chooser }, a partir do próximo início do portal do ambiente

# draft
settings_file_chooser_chosen_desktop = O ambiente escolhe o que responde aos diálogos Abrir e Salvar de outros programas, a partir do próximo início do portal do ambiente

# draft
settings_file_chooser_description = O que responde aos diálogos Abrir e Salvar de outros programas, os que pedem um ao ambiente: as janelas do Skwir, ou os diálogos de outro programa.

# draft
settings_file_chooser_description_more = O portal do ambiente lê isto ao iniciar: uma mudança se aplica no próximo login. Programas que desenham seus próprios diálogos os mantêm.

# draft
settings_file_chooser_failed = O que responde aos diálogos Abrir e Salvar não mudou: { $error }

# draft
settings_file_chooser_linked = Mantido por outro programa: sua configuração do portal é um link para { $target }, que o Skwir deixa como está. Escolha lá

# draft
settings_file_chooser_not_installed = O Skwir não pode ser escolhido aqui: seu arquivo de portal não está instalado

# draft
settings_file_chooser_pending = Alterado desde que o portal do ambiente iniciou: isto se aplica no próximo início dele, no próximo login

# draft
settings_file_chooser_put_back = O que respondia aos diálogos Abrir e Salvar de outros programas voltou, a partir do próximo início do portal do ambiente

# draft
settings_file_chooser_put_back_gone = Essa escolha de o que responde aos diálogos Abrir e Salvar já foi desfeita

# draft
settings_file_chooser_reading = Lendo a configuração do portal do ambiente…

# draft
settings_file_chooser_refused = Nenhum: o portal do ambiente não mostra diálogo

# draft
settings_file_chooser_unnamed = Como o ambiente escolhe

# draft
settings_files_opacity = Opacidade do fundo dos arquivos

# draft
settings_files_opacity_description = Quanto os arquivos e o terminal escondem o que está atrás da janela; em 100% eles escondem.

# draft
settings_files_text_size = Tamanho do texto dos arquivos

# draft
settings_files_text_size_description = O quão grandes nomes e detalhes são escritos na lista, na grade, nas colunas e no quadro; 100% é o tamanho da interface.

# draft
settings_files_text_size_more = As linhas e os rótulos crescem com o texto, enquanto ícones e imagens mantêm o tamanho do zoom.

# draft
settings_files_text_size_now = O quão grandes nomes e detalhes são escritos na lista, na grade, nas colunas e no quadro; 100% é o tamanho da interface, agora { $points } pt.

# draft
settings_folder_preview_add_name = Adicionar nome

# draft
settings_folder_preview_file = Mostrar um README ou uma capa

# draft
settings_folder_preview_file_description = Na pré-visualização, mostrar uma pasta por um arquivo nela que diz o que ela contém: seu README, ou a capa de um álbum ou de uma pasta de fotos.

# draft
settings_folder_preview_file_description_more = O arquivo mostrado é o primeiro dos nomes abaixo que a pasta contém. O cartão, a contagem e as Propriedades continuam sendo da pasta; o × deixa o arquivo e mostra a contagem da pasta. Desligado, a pré-visualização de uma pasta diz quantos itens ela contém.

# draft
settings_folder_preview_name = Nome

# draft
settings_folder_preview_name_description = O nome de um arquivo, ou um padrão onde * representa quaisquer caracteres

# draft
settings_folder_preview_names = Nomes

# draft
settings_folder_preview_names_description = Os arquivos procurados, o primeiro primeiro: um nome, ou um padrão onde * representa quaisquer caracteres (cover.* encontra cover.jpg e cover.png).

# draft
settings_folder_preview_names_description_more = Maiúsculas e minúsculas são ignoradas. Uma pasta é mostrada pelo arquivo do primeiro nome que ela contém que o Skwir consegue pré-visualizar; um arquivo que ele não consegue pré-visualizar é pulado para o próximo encontrado.

# draft
settings_folders = Árvore de pastas

# draft
settings_folders_description = Onde a barra lateral desenrola uma árvore de pastas.

# draft
settings_folders_description_more = Sob cada local, cada local que é uma pasta se desenrola onde está: Início, Documentos, uma unidade, um servidor. Em sua própria seção, uma seção Pastas contém Início, as unidades e os servidores, cada um se desenrolando.

# draft
settings_folders_everywhere = Reabrir pastas em outras unidades e servidores

# draft
settings_folders_everywhere_description = Na inicialização, também reabrir as pastas deixadas desenroladas na barra lateral em outras unidades e em servidores já conectados.

# draft
settings_folders_everywhere_description_more = Lê-las pode acordar unidades adormecidas. Desligado, elas voltam recolhidas e se reabrem como foram deixadas assim que sua unidade ou servidor é aberto.

# draft
settings_folders_follow = Expandir até a pasta mostrada

# draft
settings_folders_follow_description = Com a árvore sob cada local, desenrolar o local que contém a pasta que os arquivos mostram, até essa pasta, mesmo com o local recolhido.

# draft
settings_folders_follow_description_more = Desligado, as pastas seguem os arquivos só sob um local que você desenrolou.

# draft
settings_folders_off = Desligado

# draft
settings_folders_places = Sob cada local

# draft
settings_folders_section = Em sua própria seção

# draft
settings_font = Fonte

# draft
settings_font_description = A fonte dos menus, listas, barras e diálogos do Skwir.

# draft
settings_font_description_more = Automático é a do seu ambiente, como Fontes de a lê, senão a do próprio Skwir, Inter.

# draft
settings_font_more = as fontes instaladas

# draft
settings_font_not_drawn = Esta fonte não pode ser desenhada

# draft
settings_fonts_from = Fontes de

# draft
settings_fonts_from_description = De onde o Skwir lê as fontes em que o Automático de uma configuração de fonte escreve, e seus tamanhos.

# draft
settings_fonts_from_now_read = Agora { $font } a { $points } pt, tamanhos lidos de { $from }.

# draft
settings_fonts_from_now_usual = Agora { $font } a { $points } pt, o tamanho usual do sistema, já que nenhum ambiente informa um.

# draft
settings_fonts_from_system = Automático é a fonte do sistema, no tamanho em que seus aplicativos escrevem; a do próprio Skwir usa as fontes que vêm com o Skwir, Inter e JetBrains Mono, no mesmo tamanho.

# draft
settings_fonts_from_system_now = Automático é a fonte do sistema, no tamanho em que seus aplicativos escrevem; a do próprio Skwir usa as fontes que vêm com o Skwir, Inter e JetBrains Mono, no mesmo tamanho. { $now }

# draft
settings_fonts_from_toolkits = Automático lê as configurações do seu ambiente, senão as do GTK, senão as do Qt. A do próprio Skwir usa as fontes que vêm com o Skwir, Inter e JetBrains Mono, nos tamanhos que o Automático lê. GTK ou Qt lê só as configurações desse kit, para quando os dois informam fontes diferentes.

# draft
settings_fonts_from_toolkits_now = Automático lê as configurações do seu ambiente, senão as do GTK, senão as do Qt. A do próprio Skwir usa as fontes que vêm com o Skwir, Inter e JetBrains Mono, nos tamanhos que o Automático lê. GTK ou Qt lê só as configurações desse kit, para quando os dois informam fontes diferentes. { $now }

# draft
settings_fonts_from_windows = Automático é a fonte da interface do Windows, no tamanho em que seus novos aplicativos escrevem, vezes o Tamanho do texto das suas configurações de Acessibilidade; a do próprio Skwir usa as fontes que vêm com o Skwir, Inter e JetBrains Mono, no mesmo tamanho.

# draft
settings_fonts_from_windows_now = Automático é a fonte da interface do Windows, no tamanho em que seus novos aplicativos escrevem, vezes o Tamanho do texto das suas configurações de Acessibilidade; a do próprio Skwir usa as fontes que vêm com o Skwir, Inter e JetBrains Mono, no mesmo tamanho. { $now }

# draft
settings_found_on = { $page } › { $section }

# draft
settings_full_path = Mostrar o caminho completo

# draft
settings_full_path_description = Mostrar o caminho inteiro de uma pasta acima de seus arquivos, desde a raiz, cada pasta sob seu próprio nome: / › home › alguém › Documentos › 2026.

# draft
settings_full_path_description_more = Desligado, começa na pasta mais profunda da barra lateral que a contém, sob o nome da barra lateral: Documentos › 2026, o nome de uma unidade para uma pasta em uma unidade.

# draft
settings_grammar_added = { $program }: { $grammar }

# draft
settings_grammar_added_problem = { $detail } · { $grammar } do { $program }: { $problem }

# draft
settings_grammar_automatic = Automático ({ $now })

# draft
settings_grammar_being_checked = { $grammar }, em verificação

# draft
settings_grammar_checking = Verificando…

# draft
settings_grammar_colors_folder = suas cores de { $folder }

# draft
settings_grammar_colors_queries = suas cores de { $source ->
        [skwir] consultas do Skwir
        [tree-sitter] consultas da CLI do tree-sitter
        [zed] consultas do Zed
        [helix] consultas do Helix
        [neovim] consultas do Neovim
        [emacs] consultas do Emacs
       *[system] consultas do sistema
    }

# draft
settings_grammar_combined = { $queries }, com { $library ->
        [skwir] uma biblioteca na pasta do Skwir
        [tree-sitter] a biblioteca da CLI do tree-sitter
        [zed] a biblioteca do Zed
        [helix] a biblioteca do Helix
        [neovim] a biblioteca do Neovim
        [emacs] a biblioteca do Emacs
       *[system] a biblioteca do sistema
    }

# draft
settings_grammar_folder_add = Adicionar pasta

# draft
settings_grammar_folder_held = O que continha

# draft
settings_grammar_folder_name = Pasta

# draft
settings_grammar_folders = Onde as gramáticas foram procuradas

# draft
settings_grammar_folders_description = Cada pasta que o Skwir leu em busca de gramáticas tree-sitter, e as linguagens que ela continha.

# draft
settings_grammar_folders_description_more = O que quase foi encontrado vem primeiro, cada um dizendo o que fazer: um repositório em uma pasta funda demais, uma biblioteca sem consultas com que colorir, uma pasta que a configuração da CLI do tree-sitter nomeia e que não está lá.

# draft
settings_grammar_folders_nearly = Onde as gramáticas foram procuradas: { $count ->
        [one] { $count } quase encontrada
       *[other] { $count } quase encontradas
    }

# draft
settings_grammar_for_data = O que colore cada linguagem escolhida na página Leitura: o nome de uma linguagem, em minúsculas, para bat, plain, ou onde sua gramática tree-sitter foi encontrada (skwir, tree-sitter, zed, helix, neovim, system, emacs)

# draft
settings_grammar_gone_bat = { $detail } · a gramática do bat escolhida não está aqui: Automático

# draft
settings_grammar_gone_plain = { $detail } · Texto sem formatação escolhido não está aqui: Automático

# draft
settings_grammar_gone_tree = { $detail } · a gramática de { $source } escolhida não está aqui: Automático

# draft
settings_grammar_held_languages = { $source }: { $languages }

# draft
settings_grammar_held_more = { $source }: { $count ->
        [one] { $count } linguagem
       *[other] { $count } linguagens
    }: { $languages }

# draft
settings_grammar_held_nothing = { $source }: nada

# draft
settings_grammar_held_others = { $count ->
        [one] mais { $count }
       *[other] mais { $count }
    }

# draft
settings_grammar_nearly = { $source }: { $said }

# draft
settings_grammar_no_language = Nenhuma linguagem foi nomeada

# draft
settings_grammar_none_there = nenhuma de suas pastas está lá: { $folders }

# draft
settings_grammar_not_checked = Não verificada ({ $why }): verificada de novo quando as configurações abrirem

# draft
settings_grammar_not_saved = A gramática escolhida não foi salva: { $error }

# draft
settings_grammar_plain = Texto sem formatação

# draft
settings_grammar_tree = { $source } (tree-sitter)

# draft
settings_grammar_unknown = { $grammar } não é uma gramática para escolher

# draft
settings_grid_fill = Preencher miniaturas

# draft
settings_grid_fill_description = Recortar cada miniatura na grade em um quadrado, para que uma pasta de imagens se leia como uma galeria.

# draft
settings_grid_fill_description_more = Desligado mostra cada imagem inteira.

# draft
settings_grid_pack_folders = Mostrar lado a lado os grupos pequenos de pastas

# draft
settings_grid_pack_folders_description = Ao agrupar a grade por pasta, colocar numa mesma linha os grupos vizinhos que couberem.

# draft
settings_grid_pack_folders_more = Desligado, cada pasta começa numa nova linha.

# draft
settings_hidden_look = Aparência dos arquivos ocultos

# draft
settings_hidden_look_description = Como os arquivos e pastas ocultos são desenhados quando são mostrados.

# draft
settings_hidden_look_description_more = Esmaecidos desenha o ícone ou a miniatura deles mais claro, mas não o nome, para que se distingam de um arquivo recortado, que esmaece por inteiro; um que o sistema oculta, cujo nome não começa com um ponto, também tem um olho riscado. Marcados põe um olho riscado em cada um, em vez disso. Como os outros arquivos o põe só naqueles cujo nome não começa com um ponto.

# draft
settings_hidden_look_dimmed = Esmaecidos

# draft
settings_hidden_look_marked = Marcados

# draft
settings_hidden_look_plain = Como os outros arquivos

# draft
settings_hints_state = Comandos cuja dica de atalho já foi mostrada

# draft
settings_icon_theme = Tema de ícones

# draft
settings_icon_theme_description = Os ícones com que o Skwir desenha arquivos, pastas e locais.

# draft
settings_icon_theme_description_more = Automático segue a escolha do seu ambiente.

# draft
settings_icon_theme_more = os temas de ícones instalados

# draft
settings_in_memory = As configurações são mantidas na memória nesta sessão.

# draft
settings_intro_ai = Os modelos que alguns plugins usam: o que cada um faz, quanto espaço ocupa e onde está. Um modelo só é baixado quando você pede, e é executado neste computador: o que ele lê fica aqui.

# draft
settings_intro_appearance = Como o Skwir parece.

# draft
settings_intro_changed = Toda configuração que difere do padrão e todo plugin ligado ou desligado em relação a como o Skwir vem, cada um com seu caminho de volta.

# draft
settings_intro_custom_actions = Seus próprios programas, executados sobre o que é escolhido no seu menu, na paleta ou em uma tecla, e as ações que outros gerenciadores de arquivos guardam para você. Abrir com › Adicionar ação personalizada… inicia uma para o que está selecionado.

# draft
settings_intro_exclusions = Os arquivos e pastas que o Skwir deixa de fora: das pesquisas, das contagens de etiquetas e da linha do tempo abaixo da pasta em que procuram, e do que agentes, plugins de fora do Skwir e modelos veem. Os do próprio Skwir vêm em categorias, cada uma com seu interruptor; marque ou desmarque cada uma, ou adicione as suas. Os índices que o Skwir pode informar também mantêm seus Segredos de fora (Índice).

# draft
settings_intro_exclusions_no_index = Os arquivos e pastas que o Skwir deixa de fora: das pesquisas, das contagens de etiquetas e da linha do tempo abaixo da pasta em que procuram, e do que agentes, plugins de fora do Skwir e modelos veem. Os do próprio Skwir vêm em categorias, cada uma com seu interruptor; marque ou desmarque cada uma, ou adicione as suas.

# draft
settings_intro_general = O idioma que o Skwir fala, o que ele faz na inicialização e com pastas que outros programas abrem, com abas, a divisão e o endereço, com o que você arrasta e solta ou exclui, e enquanto uma operação roda. As mudanças se aplicam conforme você as faz.

# draft
settings_intro_index_contents = O que torna as pesquisas rápidas: um índice de nomes, que responde quais arquivos têm um nome, e um índice de conteúdos, que responde quais arquivos contêm uma palavra, cada um onde prova estar atualizado. Onde nenhum índice responde, uma pesquisa olha por todas as pastas.

# draft
settings_intro_keyboard = Toda ação e suas teclas, agrupadas por onde funcionam. Clique em uma tecla para alterá-la, ou em + para adicionar uma: as suas substituem as do Skwir nas mesmas teclas ali.

# draft
settings_intro_media = Como as imagens seguem umas às outras, como áudio e vídeo tocam, como modelos 3D são desenhados e sobre o que os mapas são desenhados.

# draft
settings_intro_network = Os servidores da seção Rede da barra lateral, adicionados, editados e removidos aqui como em seus menus, e onde os adicionados pelo endereço são guardados; depois as ferramentas que abrem um endereço.

# draft
settings_intro_notes = Etiquetas, avaliações e comentários: como as etiquetas são oferecidas, e os lugares em que são guardadas, para que o ambiente, um Mac e outros aplicativos também as vejam. Todo lugar é lido, e o que eles contêm é mesclado. Cada um é escrito como você escolher: nunca; onde o arquivo já tem anotações ali; ali, e também onde o volume do arquivo não guarda atributos (então um lugar é iniciado, primeiro o que sua pasta já usa); ou para cada arquivo editado.

# draft
settings_intro_plugins = Tudo além do núcleo é um plugin. Desativar um remove seus comandos, visualizações e configurações até ser ativado de novo.

# draft
settings_intro_privacy = O que sai desta máquina. Um agente que conduz o Skwir, e um plugin de fora do Skwir, nunca veem uma pasta privada: nem seus nomes, nem o que seus arquivos contêm. O que cada plugin pode fazer é dito em sua linha da página Plugins.

# draft
settings_intro_reading = Como documentos, livros, quadrinhos, Markdown, texto e código são lidos na pré-visualização, e qual motor lê cada um.

# draft
settings_intro_terminal = O painel do terminal, e o shell que roda um comando sobre a seleção.

# draft
settings_intro_views = Como uma pasta mostra seus arquivos: sua ordem, onde ficam os arquivos ocultos e sua aparência, como seus tamanhos são contados, a grade, as colunas da lista, as miniaturas desenhadas para eles, o que sua pré-visualização mostra, e o que o Git diz deles.

# draft
settings_keep_awake = Manter o computador acordado enquanto uma operação roda

# draft
settings_keep_awake_description = Enquanto uma cópia, uma movimentação ou outra operação roda, e não está pausada, o computador não dorme sozinho.

# draft
settings_keep_awake_description_more = Fechar a tampa de um notebook ainda o faz dormir.

# draft
settings_language_add = Adicionar linguagem

# draft
settings_language_files = Arquivos

# draft
settings_language_name = Linguagem

# draft
settings_languages = Linguagens

# draft
settings_languages_description = Cada linguagem para a qual uma gramática foi encontrada ou adicionada, com os arquivos em que é escrita e a gramática que os colore.

# draft
settings_languages_description_at = Automático segue a escolha acima. O bat colore com sua própria gramática, ou com uma que você adicionou ao bat ou ao Sublime Text. Cada gramática tree-sitter é nomeada por onde foi encontrada, e uma que não pode ser usada fica acinzentada, com o motivo. Texto sem formatação mostra os arquivos sem cores. Gramáticas tree-sitter são procuradas na pasta de gramáticas do Skwir ({ $folder }) e onde a CLI do tree-sitter, o Zed, o Helix, o Neovim, o Emacs e o sistema as guardam. O repositório de uma gramática posto na pasta de gramáticas do Skwir colore com suas próprias consultas, compilado ou não: não compilado, suas consultas colorem a gramática da mesma linguagem encontrada em outro lugar (o Emacs não guarda consultas com suas gramáticas). Ali, languages.toml diz quais arquivos uma linguagem colore.

# draft
settings_languages_description_more = Automático segue a escolha acima. O bat colore com sua própria gramática, ou com uma que você adicionou ao bat ou ao Sublime Text. Cada gramática tree-sitter é nomeada por onde foi encontrada, e uma que não pode ser usada fica acinzentada, com o motivo. Texto sem formatação mostra os arquivos sem cores. Gramáticas tree-sitter são procuradas na pasta de gramáticas do Skwir e onde a CLI do tree-sitter, o Zed, o Helix, o Neovim, o Emacs e o sistema as guardam. O repositório de uma gramática posto na pasta de gramáticas do Skwir colore com suas próprias consultas, compilado ou não: não compilado, suas consultas colorem a gramática da mesma linguagem encontrada em outro lugar (o Emacs não guarda consultas com suas gramáticas). Ali, languages.toml diz quais arquivos uma linguagem colore.

# draft
settings_launch_opens = Abrir pastas de outros programas em

# draft
settings_launch_opens_description = Onde uma pasta abre quando outro programa a abre em um Skwir em execução: o Mostrar na pasta de um navegador, um lançador, ou `skwir` e uma pasta digitada em um terminal.

# draft
settings_launch_opens_description_more = Com Uma nova janela, a pasta abre em uma janela própria; com Uma aba, ela abre em uma aba da janela usada por último, e o Skwir iniciado de novo sem pasta traz essa janela para a frente.

# draft
settings_launch_opens_tab = Uma aba

# draft
settings_launch_opens_window = Uma nova janela

# draft
settings_less = Menos

# draft
settings_light = Claro

# draft
settings_model_perspective = Perspectiva

# draft
settings_model_perspective_description = Desenhar modelos 3D em perspectiva, as partes mais próximas maiores, como uma câmera os vê.

# draft
settings_model_perspective_description_more = Desligado, cada parte mantém seu tamanho a qualquer profundidade, como na imagem do modelo e em um desenho.

# draft
settings_model_smooth = Sombreamento suave

# draft
settings_model_smooth_description = Sombrear modelos 3D suavemente por suas faces, como uma superfície escaneada ou esculpida se lê melhor.

# draft
settings_model_smooth_description_more = Desligado, cada face é sombreada plana, para que as facetas e arestas de uma peça impressa apareçam.

# draft
settings_models = Modelos não usados

# draft
settings_models_description = Encontrados neste computador, não usados por nenhum plugin ativado.

# draft
settings_models_detail = Onde está

# draft
settings_models_kept = Este modelo está em uso, e o plugin que o usa não o remove

# draft
settings_models_name = Modelo

# draft
settings_models_remove_asks = Remover { $model } libera { $size } na sua pasta de dados: ele precisará ser baixado de novo para ser usado.

# draft
settings_models_shared = Mais de um plugin ativado usa este modelo: desative todos menos um para removê-lo

# draft
settings_models_unknown = Nenhum modelo { $id } está neste computador

# draft
settings_more = Mais

# draft
settings_more_settings = Mais configurações ({ $count })

# draft
settings_narrow_choices = Digite para restringir

# draft
settings_no_file = Ainda não há arquivo de configurações: toda configuração tem seu valor padrão

# draft
settings_no_plugin = Nenhum plugin corresponde a { $typed }.

# draft
settings_not_installed = { $name } (não instalado)

# draft
settings_nothing_changed = Toda configuração tem seu valor padrão, e todo plugin está como o Skwir vem.

# draft
settings_nothing_found = Nada corresponde a { $typed }.

# draft
settings_notify_desktop = Avisar o ambiente quando uma operação longa terminar

# draft
settings_notify_desktop_description = O ambiente mostra uma notificação quando uma operação que rodou 5 segundos ou mais termina, ou espera pelo seu servidor, enquanto a janela do Skwir está em segundo plano.

# draft
settings_notify_desktop_description_more = Com a janela fechada, toda operação que termina é avisada. Um clique nela traz a janela de volta com a Atividade aberta. As notificações são retiradas quando você volta à janela.

# draft
settings_opacity = Opacidade do fundo

# draft
settings_opacity_below = Abaixo disso, o que está atrás da janela aparece, desfocado onde seu ambiente desfoca; texto, ícones, imagens, menus e diálogos permanecem inteiros. Sobre um fundo movimentado ou contrastante, o texto pode ficar menos legível. Enquanto seu ambiente pede mais contraste, a janela permanece inteira.

# draft
settings_opacity_description = Quanto as barras, as abas, a barra lateral e as barras da pré-visualização escondem o que está atrás da janela; em 100% elas escondem.

# draft
settings_open_file = Abrir

# draft
settings_page_empty = Nada para ajustar aqui agora.

# draft
settings_page_modified = { $count }

# draft
settings_page_named = Página

# draft
settings_pages = Páginas

# draft
settings_path_not_set = Não definido

# draft
settings_peek_header = Cabeçalho na espiada e no visualizador

# draft
settings_peek_header_description = Na espiada e no visualizador (skw), mostrar o mesmo cabeçalho acima do arquivo, com os botões que ele tem.

# draft
settings_peek_header_description_more = Desligado, eles mostram só o arquivo, e os botões do cabeçalho vão junto: Propriedades, o botão de fechar da espiada e os botões da janela do visualizador onde o cabeçalho é a barra de título. Esc fecha qualquer um dos dois.

# draft
settings_plugin_absent = Este plugin não faz parte desta compilação.

# draft
settings_plugin_enabled = Ativado

# draft
settings_plugin_from = De { $origin }

# draft
settings_plugin_may = Pode: { $what }

# draft
settings_plugin_off = Ative o plugin para alterar suas configurações.

# draft
settings_plugin_pages = Configurações de plugins

# draft
settings_plugin_requirement_found = { $program } encontrado

# draft
settings_plugin_requirement_missing = { $program } não encontrado — { $purpose }

# draft
settings_plugin_requirement_missing_nix = { $program } não encontrado — { $purpose }: ative { $flag } no pacote Nix do Skwir

# draft
settings_plugin_requirement_missing_package = { $program } não encontrado — { $purpose }: { $package } o instala

# draft
settings_plugin_settings = Configurações

# draft
settings_plugin_with_group = Vem com seu grupo

# draft
settings_plugins_caption = Plugins

# draft
settings_plugins_filter = Filtrar por nome ou pelo que faz

# draft
settings_plugins_filter_label = Filtrar plugins

# draft
settings_plugins_group_count = { $on } de { $of } ativados

# draft
settings_plugins_group_lacks = { $program } não encontrado — { $purposes }

# draft
settings_plugins_group_lacks_nix = { $program } não encontrado — { $purposes }: ative { $flag } no pacote Nix do Skwir

# draft
settings_plugins_group_lacks_one_of = { $programs } não encontrados — { $purposes }: instale um deles

# draft
settings_plugins_group_lacks_one_of_nix = { $programs } não encontrados — { $purposes }: ative { $flags } no pacote Nix do Skwir

# draft
settings_plugins_group_lacks_one_of_packages = { $programs } não encontrados — { $purposes }: instale { $packages }

# draft
settings_plugins_group_lacks_package = { $program } não encontrado — { $purposes }: { $package } o instala

# draft
settings_plugins_new = Novo

# draft
settings_plugins_outside = De fora do Skwir

# draft
settings_preview_header = Cabeçalho acima da pré-visualização

# draft
settings_preview_header_description = No painel de pré-visualização, mostrar o ícone, o nome, o tipo, o tamanho, a data, a avaliação e as etiquetas do arquivo acima do que ele mostra.

# draft
settings_preview_header_description_more = Desligado, a pré-visualização começa pelo próprio arquivo, e Propriedades, enquanto aparece, também diz o nome e o tipo. Um clique direito no cabeçalho também o esconde.

# draft
settings_preview_opacity = Opacidade do fundo da pré-visualização

# draft
settings_preview_opacity_description = Quanto uma pré-visualização esconde o que está atrás da janela, seja o que for que mostre.

# draft
settings_preview_opacity_description_more = Isso é texto, uma tabela, música, o espaço ao redor de uma imagem, uma página ou um filme, e as Propriedades ao lado; em 100% ela esconde. Abaixo disso, o que está atrás da janela aparece, desfocado onde seu ambiente desfoca; texto, ícones, imagens, menus e diálogos permanecem inteiros. Sobre um fundo movimentado ou contrastante, o texto pode ficar menos legível. Enquanto seu ambiente pede mais contraste, a janela permanece inteira.

# draft
settings_printed_pages = Números de página impressos

# draft
settings_printed_pages_description = Contar onde você está pelos números de página que a edição impressa de um livro lista, ou com que as páginas de um PDF são impressas.

# draft
settings_printed_pages_description_more = Isso é página 47 de 312 em vez de capítulo 3 de 12; um livro sem eles conta capítulos.

# draft
settings_read_ahead = Ler adiante

# draft
settings_read_ahead_description = Enquanto você percorre imagens, no painel de pré-visualização, na espiada ou na tela inteira, decodificar a próxima antes de você chegar a ela, para que apareça na hora.

# draft
settings_read_ahead_description_more = A pré-visualização lê adiante no painel depois que dois passos foram no mesmo sentido, e mantém mais uma imagem na memória enquanto isso. Desligado, cada imagem é decodificada quando você chega a ela.

# draft
settings_read_only = Seu arquivo de configurações é somente leitura (o Home Manager o vincula, digamos): uma mudança aqui não é mantida. Altere-as onde são declaradas.

# draft
settings_reader_continuous = Rolagem contínua

# draft
settings_reader_continuous_description = Ler um documento, um livro disposto em páginas ou um quadrinho como uma coluna rolável.

# draft
settings_reader_continuous_description_more = Desligado mostra uma página por vez. O botão do próprio leitor também a altera.

# draft
settings_reader_drag = Arrastar para mover a página

# draft
settings_reader_drag_description = Arrastar sobre o texto de uma página move a página, como faria uma mão, em vez de selecionar o texto.

# draft
settings_reader_drag_description_more = Onde um arrasto não tem texto para selecionar (as margens e imagens de uma página, uma página sem texto, ao redor e entre páginas, uma imagem ampliada), ele move o que é mostrado de qualquer forma, e o mesmo faz um arrasto com o botão do meio. O botão do próprio leitor também o altera.

# draft
settings_reading_font = Fonte de leitura

# draft
settings_reading_font_description = A fonte em que livros, arquivos Markdown e HTML, documentos e e-mails são lidos.

# draft
settings_reading_font_description_more = Automático é a fonte de documentos do seu ambiente, como Fontes de a lê, senão a da interface.

# draft
settings_reading_text_size = Tamanho do texto de leitura

# draft
settings_reading_text_size_description = O tamanho em que livros, arquivos Markdown e HTML, documentos e e-mails abrem; 100% é o tamanho em que os navegadores escrevem o texto de uma página.

# draft
settings_reading_text_size_now = O tamanho em que livros, arquivos Markdown e HTML, documentos e e-mails abrem; 100% é o tamanho em que os navegadores escrevem o texto de uma página, agora { $points } pt.

# draft
settings_reading_width = Largura de leitura

# draft
settings_reading_width_comfortable = Confortável

# draft
settings_reading_width_description = O quanto as linhas de um livro, de um arquivo Markdown ou HTML podem crescer antes de o texto parar de alargar e se assentar no meio da pré-visualização.

# draft
settings_reading_width_description_more = Estreita tem cerca de 65 caracteres, Confortável 85, Larga 110; Largura total usa o painel inteiro, com margens pequenas.

# draft
settings_reading_width_full = Largura total

# draft
settings_reading_width_narrow = Estreita

# draft
settings_reading_width_wide = Larga

# draft
settings_requirement_missing = { $name } não encontrado: { $purpose }

# draft
settings_restore_all = Restaurar tudo…

# draft
settings_restore_confirm = Clique de novo para restaurar

# draft
settings_restore_default = Restaurar o padrão: { $default }

# draft
settings_restore_defaults = Restaurar padrões

# draft
settings_restore_unset = Restaurar o padrão (não definido)

# draft
settings_revert = Reverter

# draft
settings_saved = Salvo

# draft
settings_saving = Salvando…

# draft
settings_search = Pesquisar configurações

# draft
settings_search_results = Resultados da pesquisa

# draft
settings_single_tab = Mostrar uma aba só

# draft
settings_single_tab_description = Mostrar as abas mesmo quando a janela tem uma, nomeada como o local que ela mostra.

# draft
settings_single_tab_description_more = Desligado dá às listas a linha da faixa; Nova aba permanece no menu Mais e em Ctrl+T.

# draft
settings_size_step_points = { $step } ({ $points } pt)

# draft
settings_slideshow = Apresentação

# draft
settings_slideshow_description = Quanto tempo uma apresentação mostra cada imagem.

# draft
settings_slideshow_description_more = Uma apresentação exibe as imagens da pasta ou pesquisa na tela inteira, na ordem em que são listadas, da mostrada à última.

# draft
settings_slideshow_pace = { $count ->
        [one] { $count } segundo
       *[other] { $count } segundos
    }

# draft
settings_specimen = Um pequeno jabuti xereta viu dez cegonhas felizes. 0123456789

# draft
settings_table_cell = { $section }: { $setting }

# draft
settings_tabs_at = Mostrar abas

# draft
settings_tabs_at_description = Onde as abas são listadas.

# draft
settings_tabs_at_description_more = Acima dos arquivos, uma faixa sobre os painéis as contém, lado a lado. Na barra lateral, elas são seu primeiro grupo, uma linha cada, e os painéis começam no topo da janela; enquanto a barra lateral está oculta, ou a janela estreita demais para ela, elas voltam para acima dos arquivos.

# draft
settings_tabs_at_sidebar = Na barra lateral

# draft
settings_tabs_at_strip = Acima dos arquivos

# draft
settings_text_continuous = Rolagem contínua de texto

# draft
settings_text_continuous_description = Ler um livro, um documento, uma página no modo de leitura ou uma mensagem como uma coluna rolável.

# draft
settings_text_continuous_description_more = Desligado mostra uma tela por vez, terminando em uma linha inteira: a roda, as setas e Page Down a viram, e depois da última página de um capítulo vem o próximo capítulo. O botão ao lado do tamanho do texto também a altera.

# draft
settings_text_size = Tamanho do texto

# draft
settings_text_size_description = O quão grandes o Skwir escreve seus menus, barras, a barra lateral, diálogos e visualizações de arquivos; 100% é { $desktop ->
        [system] o tamanho de texto do seu sistema
        [desktop] o tamanho de fonte do seu ambiente
       *[usual] o tamanho usual, já que nenhum ambiente informa um
    }.

# draft
settings_text_size_more = Barras, linhas e menus crescem com o texto; os ícones mantêm seu tamanho.

# draft
settings_text_size_now = O quão grandes o Skwir escreve seus menus, barras, a barra lateral, diálogos e visualizações de arquivos; 100% é { $desktop ->
        [system] o tamanho de texto do seu sistema
        [desktop] o tamanho de fonte do seu ambiente
       *[usual] o tamanho usual, já que nenhum ambiente informa um
    }, agora { $points } pt.

# draft
settings_text_size_preview_buttons = Os botões de tamanho da própria pré-visualização ainda alteram só o arquivo mostrado.

# draft
settings_theme = Tema

# draft
settings_theme_description = Seguir a preferência de claro ou escuro do ambiente, ou usar sempre uma.

# draft
settings_title_ai = IA

# draft
settings_title_appearance = Aparência

# draft
settings_title_bar = Barra de título

# draft
settings_title_bar_description = Onde o título da janela e seus botões estão.

# draft
settings_title_bar_description_here = Sistema: a barra de título do sistema, ou uma do Skwir parecida onde o sistema não desenha nenhuma (GNOME). Compacta: uma barra fina do Skwir sobre sua moldura, seu título no meio. Na linha superior: os botões nas pontas da linha superior do Skwir, cujas partes vazias movem a janela, como têm os aplicativos do GNOME. Automático é a barra de título do sistema onde ele desenha uma, a linha superior onde não. { $here }

# draft
settings_title_bar_description_more = Sistema: a barra de título do sistema, ou uma do Skwir parecida onde o sistema não desenha nenhuma (GNOME). Compacta: uma barra fina do Skwir sobre sua moldura, seu título no meio. Na linha superior: os botões nas pontas da linha superior do Skwir, cujas partes vazias movem a janela, como têm os aplicativos do GNOME. Automático é a barra de título do sistema onde ele desenha uma, a linha superior onde não.

# draft
settings_title_changed = Alteradas por você

# draft
settings_title_custom_actions = Ações personalizadas

# draft
settings_title_exclusions = Exclusões

# draft
settings_title_general = Geral

# draft
settings_title_index = Índice

# draft
settings_title_keyboard = Teclado

# draft
settings_title_media = Imagens e mídia

# draft
settings_title_network = Rede

# draft
settings_title_notes = Etiquetas e anotações

# draft
settings_title_plugins = Plugins

# draft
settings_title_privacy = Privacidade

# draft
settings_title_reading = Leitura

# draft
settings_title_terminal = Terminal

# draft
settings_title_views = Pastas e visualizações

# draft
settings_unfolded_state = As páginas de configurações desenroladas para mostrar todas as suas configurações

# draft
settings_up_button = Mostrar um botão Acima

# draft
settings_up_button_description = Mostrar Acima depois de Voltar e Avançar: ele vai para a pasta que contém a mostrada, ou para o local antes dela em sua trilha, como Alt+Up faz.

# draft
settings_up_button_description_more = Desligado, o segmento da trilha antes do último vai até lá.

# draft
settings_wrap_lines = Quebrar linhas

# draft
settings_wrap_lines_description = Quebrar as linhas longas de um arquivo de texto no painel, o número de uma linha em sua primeira fileira.

# draft
settings_wrap_lines_description_more = Desligado, elas seguem para o lado e o painel rola com elas.

# draft
shell_address = Endereço

# draft
shell_address_placeholder = Caminho, consulta:… ou local

# draft
shell_cannot_rename = Isto não pode ser renomeado

# draft
shell_compared_differs = O { $what } difere do copiado

# draft
shell_compared_differs_text = O texto difere do copiado

# draft
shell_compared_nothing = Nenhum { $what } está copiado para comparar

# draft
shell_compared_nothing_text = Nenhum texto está copiado para comparar

# draft
shell_compared_same = O { $what } é o copiado

# draft
shell_compared_same_text = O texto é o copiado

# draft
shell_copied_text = Texto copiado

# draft
shell_copied_what = { $what } copiado

# draft
shell_find = Encontrar

# draft
shell_find_before = Encontrar antes

# draft
shell_find_none = Nenhum nome contém { $pattern }

# draft
shell_find_nothing = Nada para encontrar de novo: pressione / primeiro

# draft
shell_hidden_shown = Arquivos ocultos são mostrados, { $name } entre eles

# draft
shell_new_file_accept = Criar

# draft
shell_new_file_placeholder = Nome de arquivo, ou um nome de pasta terminando em /

# draft
shell_new_file_title = Novo arquivo

# draft
shell_new_folder_accept = Criar

# draft
shell_new_folder_placeholder = Nome da pasta

# draft
shell_new_folder_title = Nova pasta

# draft
shell_no_other_pane = Não há outro painel: divida a janela primeiro

# draft
shell_no_player = Nada está tocando nem pronto para tocar

# draft
shell_no_such_part = Nenhuma parte da janela se chama { $part }

# draft
shell_no_view = nenhuma visualização registrada

# draft
shell_not_carried_out = ui.{ $command } não é executado aqui

# draft
shell_nothing_new = Nada novo pode ser criado aqui

# draft
shell_nothing_selected = Selecione um arquivo ou uma pasta primeiro

# draft
shell_placeholder_said = { $title }. { $detail }

# draft
shell_preview_takes_no_keys = O que a pré-visualização mostra não usa teclas

# draft
shell_quit_one_waits_for_server = Uma operação espera que seu servidor responda de novo, para continuar sozinha. O Skwir pode esperar por ela sem sua janela, e então sair. Ou parar agora: ela não continua, e o que terminou permanece.

# draft
shell_quit_waits_for_server = { $action }: esta operação espera que seu servidor responda de novo, para continuar sozinha. O Skwir pode esperar por ela sem sua janela, e então sair. Ou parar agora: ela não continua, e o que terminou permanece.

# draft
shell_rename_accept = Renomear

# draft
shell_rename_one = selecione exatamente um item para renomear

# draft
shell_rename_placeholder = Novo nome

# draft
shell_rename_title = Renomear

# draft
shell_renamed_both = { $unhid }. { $left }

# draft
shell_renamed_filtered = { $count ->
        [1] { $name } foi renomeado, mas o filtro o deixa de fora
       *[other] { $count } itens renomeados são deixados de fora pelo filtro
    }

# draft
shell_renamed_not_shown = { $count ->
        [1] { $name } foi renomeado, mas não é mostrado aqui
       *[other] { $count } itens renomeados não são mostrados aqui
    }

# draft
shell_reveal_gone = { $name } não está lá

# draft
shell_reveal_not_here = O Skwir não segue nenhum link para outra máquina ou uma unidade ainda não montada

# draft
shell_text_size = { $part }: { $size }

# draft
shell_unknown_view = visualização desconhecida `{ $view }`

# draft
shortcuts_all = Todos os atalhos…

# draft
shortcuts_close = Fechar

# draft
shortcuts_continued = { $heading }, continuação

# draft
shortcuts_elsewhere = Em outro lugar

# draft
shortcuts_filter = Filtrar por ação ou teclas

# draft
shortcuts_none = Nenhum atalho corresponde a { $query }.

# draft
shortcuts_tip = Dica: pressione { $keys } para { $action }. F1 lista as teclas do lugar onde você está.

# draft
shortcuts_title = Atalhos aqui

# draft
sidebar_eject = Ejetar { FORM($place, case: "definite") }

# draft
sidebar_fold = Recolher

# draft
sidebar_folders_fold_all = Recolher tudo

# draft
sidebar_folders_follow = Expandir até a pasta mostrada

# draft
sidebar_folders_in_section = Em sua própria seção

# draft
sidebar_folders_not_shown = Desligado

# draft
sidebar_folders_under_places = Sob cada local

# draft
sidebar_folders_way = Árvore de pastas

# draft
sidebar_hid = Você ocultou { FORM($place, case: "definite") } da barra lateral

# draft
sidebar_hid_undo = Desfazer

# draft
sidebar_kept_by_owner = O local { $place } é mantido na barra lateral pelo dono: o menu dele o organiza

# draft
sidebar_move_down = Mover para baixo

# draft
sidebar_move_up = Mover para cima

# draft
sidebar_name = Barra lateral

# draft
sidebar_place_gone = Esse local não está mais na barra lateral

# draft
sidebar_rename_accept = Renomear

# draft
sidebar_rename_placeholder = Nome (vazio: { $own })

# draft
sidebar_rename_title = Renomear { FORM($place, case: "definite") } na barra lateral

# draft
sidebar_reset_section = Restaurar { $section }

# draft
sidebar_reset_sections = Restaurar seções

# draft
sidebar_root_home = Início
    .gender = masculine
    .definite = o Início
    .de = do Início
    .em = no Início

# draft
sidebar_show_folders = Árvore de pastas

# draft
sidebar_space = { $free } livres de { $total }

# draft
sidebar_tag_tip = { $tag } · Shift+clique: só o que também a tem · Alt+clique: nesta pasta

# draft
sidebar_unfold = Desdobrar

# draft
sizes_code = Texto do código

# draft
sizes_files = Texto dos arquivos

# draft
sizes_interface = Tamanho do texto

# draft
sizes_reading = Texto de leitura

# draft
sizes_step = { $step }%

# draft
status_and = { $said }, { $fact }

# draft
status_as_of = índice de { $when }

# draft
status_as_of_index = de { $index }

# draft
status_as_of_index_tip = Encontrado em { $index }, cuja última atualização não pode ser informada: o que foi criado, renomeado ou removido desde então não está nesta resposta.

# draft
status_as_of_tip = Encontrado em { $index }, atualizado por último em { $when }: o que foi criado, renomeado ou removido desde então não está nesta resposta.

# draft
status_checked = índice verificado em { $when }

# draft
status_checked_tip = Encontrado em { $index }, que comparou o que sabia com as pastas em { $when }.

# draft
status_copied = { $count ->
        [one] { $count } item copiado
       *[other] { $count } itens copiados
    }

# draft
status_cut = { $count ->
        [one] { $count } item recortado
       *[other] { $count } itens recortados
    }

# draft
status_excluded = { $count ->
        [one] { $count } excluído
       *[other] { $count } excluídos
    }

# draft
status_excluded_tip = Arquivos e pastas que suas exclusões deixam de fora (Configurações › Exclusões) foram pulados: excluded:yes os pesquisa também

# draft
status_folded = { $count ->
        [one] { $count } recolhido
       *[other] { $count } recolhidos
    }

# draft
status_folded_tip = Arquivos em grupos recolhidos: a seta de um cabeçalho, ou Right nele, abre seu grupo de novo

# draft
status_items = { $count ->
        [one] { $count } item
       *[other] { $count } itens
    }

# draft
status_items_weigh = { $items } · { $size }

# draft
status_left_out_of_index = excluída de { $index }

# draft
status_left_out_of_index_tip = Encontrado em { $index }, que deixa esta pasta de fora: o que ele não leu não está nesta resposta.

# draft
status_live = índice atualizado

# draft
status_live_tip = Encontrado em { $index }, que segue toda mudança: esta resposta são os arquivos como estão agora.

# draft
status_loading = Carregando…

# draft
status_loading_items = Carregando… { $count ->
        [one] { $count } item
       *[other] { $count } itens
    }

# draft
status_looking = { $items } · Procurando nas pastas…

# draft
status_more_may_match = outros podem corresponder

# draft
status_more_may_match_gone_tip = { $count ->
        [one] Só { $count } arquivo, o mais próximo pelo significado, foi examinado antes de { $index } parar de responder, e arquivos além dele também podem corresponder ao resto da pesquisa.
       *[other] Só os { $count } arquivos mais próximos pelo significado foram examinados antes de { $index } parar de responder, e arquivos além deles também podem corresponder ao resto da pesquisa.
    }

# draft
status_more_may_match_tip = { $count ->
        [one] Só { $count } arquivo, o mais próximo pelo significado, foi examinado, e arquivos além dele também podem corresponder ao resto da pesquisa: pesquise em uma pasta menor, ou descreva o que procura com outras palavras, para encontrá-los.
       *[other] Só os { $count } arquivos mais próximos pelo significado foram examinados, e arquivos além deles também podem corresponder ao resto da pesquisa: pesquise em uma pasta menor, ou descreva o que procura com outras palavras, para encontrá-los.
    }

# draft
status_no_index = sem índice

# draft
status_not_covered = lida em parte por { $index }

# draft
status_not_covered_tip = Encontrado em { $index }, que não leu toda esta pasta: o que ele não leu não está nesta resposta.

# draft
status_not_read_yet = ainda não lida por { $index }

# draft
status_not_read_yet_tip = Encontrado em { $index }, que ainda não leu esta pasta: o que ele não leu não está nesta resposta.

# draft
status_nothing_to_paste = Nada para colar

# draft
status_open_setting = Abrir configuração

# draft
status_pending_keys_tip = Cole com { $keys }. Clique para esquecer.

# draft
status_pending_tip = Clique para esquecer.

# draft
status_proposals = { $plans ->
        [one] { $plans } proposta para revisar
       *[other] { $plans } propostas para revisar
    }

# draft
status_proposals_questions = { $plans ->
        [one] { $plans } proposta
       *[other] { $plans } propostas
    } para revisar · { $questions ->
        [one] { $questions } pergunta
       *[other] { $questions } perguntas
    }

# draft
status_questions = { $questions ->
        [one] { $questions } pergunta
       *[other] { $questions } perguntas
    }

# draft
status_reading = { $items } · Lendo…

# draft
status_reading_files = { $items } · Lendo { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    }…

# draft
status_reading_order = { $items } · Lendo… { $read } de { $asked }

# draft
status_results = { $count ->
        [one] { $count } resultado
       *[other] { $count } resultados
    }

# draft
status_searching = Pesquisando… { $count ->
        [one] { $count } resultado
       *[other] { $count } resultados
    }

# draft
status_selected = { $count ->
        [one] { $count } selecionado
       *[other] { $count } selecionados
    }

# draft
status_selected_weigh = { $count ->
        [one] { $count } selecionado
       *[other] { $count } selecionados
    } · { $size }

# draft
status_shown_of = { $count ->
        [one] { $count }
       *[other] { $count }
    } de { $total ->
        [one] { $total } item
       *[other] { $total } itens
    }

# draft
status_sweep_deselecting = Desselecionando conforme o cursor se move

# draft
status_sweep_deselecting_keys = Desselecionando conforme o cursor se move · { $keys } para parar

# draft
status_sweep_selecting = Selecionando conforme o cursor se move

# draft
status_sweep_selecting_keys = Selecionando conforme o cursor se move · { $keys } para parar

# draft
status_tally = { $what }: { $count }

# draft
status_unread = { $count ->
        [one] { $count } arquivo não lido
       *[other] { $count } arquivos não lidos
    }

# draft
status_unread_tip = Arquivos daqui que o índice de conteúdos não conseguiu ler, maiores que o maior arquivo lido (Configurações › Índice) ou cuja leitura falhou: esta pesquisa não olhou dentro deles. Quando o índice está cheio, os arquivos para os quais ele não tem espaço também não são lidos.

# draft
style_own = Do próprio Skwir

# draft
suggestions_place_filtered = { $location } · { $filter }

# draft
suggestions_switch_tab = Mudar para a aba

# draft
tabs_close = Fechar aba

# draft
tabs_new = Nova aba

# draft
tabs_split = { $first } e { $second }

# draft
tabs_split_many = { $places }

# draft
tabs_strip = Abas

# draft
tag_editor_add = Adicionar { $tag }

# draft
tag_editor_add_named = Adicionar { $tags }

# draft
tag_editor_add_several = Adicionar { $tags }

# draft
tag_editor_added = adicionada

# draft
tag_editor_apply = Aplicar

# draft
tag_editor_apply_tip = Aplicar ({ $keys })

# draft
tag_editor_cancel = Cancelar

# draft
tag_editor_color_automatic = Automática

# draft
tag_editor_enter_applies = Enter em um campo vazio aplica

# draft
tag_editor_list = Etiquetas

# draft
tag_editor_more = +{ $count }

# draft
tag_editor_name = Editor de etiquetas

# draft
tag_editor_no_tags = sem etiquetas

# draft
tag_editor_none_yet = Nenhuma etiqueta ainda: digite uma e pressione Enter

# draft
tag_editor_on_some = { $count ->
        [one] em { $count } de { $items }
       *[other] em { $count } de { $items }
    }

# draft
tag_editor_placeholder = Filtrar, ou digitar uma nova etiqueta

# draft
tag_editor_removed = removida

# draft
tag_editor_said_tagged = etiquetado { $tags }

# draft
tag_editor_said_tagged_rated = etiquetado { $tags }; { $stars }

# draft
tag_editor_stars = { $halves ->
        [1] ½ estrela
        [3] 1½ estrelas
        [5] 2½ estrelas
        [7] 3½ estrelas
        [9] 4½ estrelas
       *[other] { $stars ->
            [one] { $stars } estrela
           *[other] { $stars } estrelas
        }
    }

# draft
tag_editor_tags_off = as etiquetas estão desligadas: ative o plugin Etiquetas nas Configurações

# draft
tag_editor_title = { $count ->
        [1] Etiquetas de { $name }
       *[other] Etiquetas de { $count } itens
    }

# draft
tag_editor_unreadable = etiquetas ilegíveis

# draft
tags_strip_more_named = { $tags }

# draft
terminal_did_not_start = O terminal não iniciou: { $error }

# draft
terminal_name = Terminal

# draft
terminal_no_link = Nenhum link na tela do terminal

# draft
terminal_no_such_label = Nenhum link tem esse rótulo

# draft
terminal_nothing_selected = Nada está selecionado

# draft
terminal_open_first = Abra o terminal primeiro

# draft
terminal_open_first_keys = Abra o terminal primeiro ({ $keys })

# draft
terminal_open_plugins = Abrir plugins

# draft
terminal_plugin_off = O terminal é um plugin, e está desligado

# draft
text_copied_first = Copiado o primeiro { $size }

# draft
text_no_line = O arquivo não tem a linha { $line }

# draft
text_no_match = Nenhuma ocorrência no arquivo

# draft
text_no_match_yet = Nenhuma ocorrência no que foi contado até agora

# draft
timeline_bucket = { $bucket ->
        [day] dia
        [week] semana
        [month] mês
       *[year] ano
    }

# draft
timeline_bucket_tip = Uma barra para cada { $bucket ->
        [day] dia
        [week] semana
        [month] mês
       *[year] ano
    }

# draft
timeline_bucket_tip_windowed = Uma barra para cada { $bucket ->
        [day] dia
        [week] semana
        [month] mês
       *[year] ano
    }: demais para a faixa, mostradas uma parte por vez que a roda e as setas movem

# draft
timeline_by_files = arquivos

# draft
timeline_by_files_tip = Barras tão altas quanto seu número de arquivos

# draft
timeline_by_size = tamanho

# draft
timeline_by_size_tip = Barras tão altas quanto o tamanho de seus arquivos

# draft
timeline_counting = contando…

# draft
timeline_date_accessed = acessado

# draft
timeline_date_created = criado

# draft
timeline_date_modified = modificado

# draft
timeline_date_taken = capturado

# draft
timeline_date_tip = Qual data as barras contam

# draft
timeline_dated = { $count ->
        [one] { $count } com data
       *[other] { $count } com data
    }

# draft
timeline_days = { $first } → { $last }

# draft
timeline_earlier_files = { $count ->
        [one] { $count } arquivo anterior
       *[other] { $count } arquivos anteriores
    }

# draft
timeline_far_outside = { $count ->
        [one] { $count } muito fora
       *[other] { $count } muito fora
    }

# draft
timeline_holds = { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    }, { $size }

# draft
timeline_holds_selected = { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    }, { $size }, { $selected ->
        [one] { $selected } selecionado
       *[other] { $selected } selecionados
    }

# draft
timeline_how = clique ou arraste sobre as barras para listar seus arquivos

# draft
timeline_later_files = { $count ->
        [one] { $count } arquivo posterior
       *[other] { $count } arquivos posteriores
    }

# draft
timeline_no_data = sem dados

# draft
timeline_pan_earlier = Anterior { $bucket ->
        [day] dias
        [week] semanas
        [month] meses
       *[year] anos
    }

# draft
timeline_pan_later = Posterior { $bucket ->
        [day] dias
        [week] semanas
        [month] meses
       *[year] anos
    }

# draft
timeline_said = { $date } por { $bucket ->
        [day] dia
        [week] semana
        [month] mês
       *[year] ano
    }, { $info }. Left e Right vão de barra em barra, Shift estende, Enter lista os arquivos

# draft
timeline_selected = { $count ->
        [one] { $count } selecionado
       *[other] { $count } selecionados
    }

# draft
timeline_short_count = { $power ->
        [3] { $n } mil
        [6] { $n } mi
        [9] { $n } bi
        [12] { $n } tri
       *[other] { $n }×10^{ $power }
    }

# draft
timeline_subtree = subárvore

# draft
timeline_subtree_tip = Contar também os arquivos das pastas dentro

# draft
timeline_title = Linha do tempo

# draft
timeline_undated = { $count ->
        [one] { $count } sem data
       *[other] { $count } sem data
    }

# draft
timeline_week_of = Semana de { $date }

# draft
timeline_when_created = Quando criado

# draft
timeline_when_modified = Quando modificado

# draft
timeline_when_opened = Quando aberto por último

# draft
timeline_when_taken = Quando capturado (fotos e vídeos)

# draft
title_bar_automatic = Automático

# draft
title_bar_close = Fechar janela

# draft
title_bar_compact = Compacta

# draft
title_bar_maximize = Maximizar janela

# draft
title_bar_minimize = Minimizar janela

# draft
title_bar_refused = Aqui o ambiente mantém sua própria moldura ao redor das janelas, seja o que o Skwir pedir: Compacta e Na linha superior desenham a barra do Skwir dentro dela, seus cantos, sombra e bordas os do ambiente. Se o ambiente também desenhar uma barra de título, escolha Automático.

# draft
title_bar_restore = Restaurar janela

# draft
title_bar_system = Sistema

# draft
title_bar_top_row = Na linha superior

# draft
title_bar_unsupported = O gerenciador de janelas mantém sua própria barra de título: nenhum compositor roda, ou ele não pode deixar a moldura para o Skwir

# draft
title_bar_window_title = { $place } — skwir

# draft
toast_already_as_asked = { $name } já estava como pedido

# draft
toast_already_done = { $title }: já feito

# draft
toast_already_gone = { $count ->
        [1] { $name } já tinha sumido
       *[other] { $count } itens já tinham sumido
    }

# draft
toast_already_in = { $count ->
        [1] { $name } já estava em { $folder }
       *[other] { $count } itens já estavam em { $folder }
    }

# draft
toast_already_named = { $count ->
        [1] { $name } já se chamava { $to }
       *[other] { $count } itens já tinham seus nomes
    }

# draft
toast_already_restored = { $count ->
        [1] { $name } já tinha sido restaurado
       *[other] { $count } itens já tinham sido restaurados
    }

# draft
toast_already_swapped = { $first } e { $second } já estavam trocados

# draft
toast_already_there = { $name } já estava lá

# draft
toast_already_undone = Já desfeito: { $title }

# draft
toast_also_as_asked = { $name } já estava como pedido

# draft
toast_also_done = { $count ->
        [one] { $count } já estava feito
       *[other] { $count } já estavam feitos
    }

# draft
toast_also_gone = { $count ->
        [1] { $name } já tinha sumido
       *[other] { $count } já tinham sumido
    }

# draft
toast_also_link_there = { $count ->
        [1] um link para { $name } já estava lá
       *[other] { $count } já estavam lá
    }

# draft
toast_also_made_there = { $name } já estava lá

# draft
toast_also_named = { $count ->
        [1] { $name } já se chamava { $to }
       *[other] { $count } já tinham seus nomes
    }

# draft
toast_also_restored = { $count ->
        [1] { $name } já tinha sido restaurado
       *[other] { $count } já tinham sido restaurados
    }

# draft
toast_also_swapped = { $first } e { $second } já estavam trocados

# draft
toast_also_there = { $count ->
        [1] { $name } já estava lá
       *[other] { $count } já estavam lá
    }

# draft
toast_also_undone = parte disto já tinha sido desfeita

# draft
toast_bar_bytes = { $done } de { $whole }

# draft
toast_bar_items = { $finished ->
        [one] { $finished } de { $count ->
            [one] { $count } item
           *[other] { $count } itens
        }
       *[other] { $finished } de { $count ->
            [one] { $count } item
           *[other] { $count } itens
        }
    }

# draft
toast_bar_items_bytes = { $finished ->
        [one] { $finished } de { $count ->
            [one] { $count } item
           *[other] { $count } itens
        }
       *[other] { $finished } de { $count ->
            [one] { $count } item
           *[other] { $count } itens
        }
    } · { $done } de { $whole }

# draft
toast_bar_items_moved = { $finished ->
        [one] { $finished } de { $count ->
            [one] { $count } item
           *[other] { $count } itens
        }
       *[other] { $finished } de { $count ->
            [one] { $count } item
           *[other] { $count } itens
        }
    } · { $done }

# draft
toast_cancelled_after = Cancelado. { $done }

# draft
toast_cancelled_before = { $title }: cancelado antes de qualquer coisa ser feita

# draft
toast_close = Fechar

# draft
toast_copied = { $count ->
        [1] Copiado { $name } para { $folder }
       *[other] Copiados { $count } itens para { $folder }
    }

# draft
toast_copy_failed = Não foi possível copiar { $name } para { $folder }: { $why }

# draft
toast_could_not = Não foi possível { $what }: { $why }

# draft
toast_create_failed = Não foi possível criar { $name }: { $why }

# draft
toast_create_folder_failed = Não foi possível criar a pasta { $name }: { $why }

# draft
toast_created = Criado { $name }

# draft
toast_created_folder = Criada a pasta { $name }

# draft
toast_delete_failed = Não foi possível excluir { $name }: { $why }

# draft
toast_deleted = { $count ->
        [1] Excluído { $name } permanentemente
       *[other] Excluídos { $count } itens permanentemente
    }

# draft
toast_deleted_kept = { $count ->
        [1] { $name } excluído ({ $trash } o guarda)
       *[other] { $count } itens excluídos ({ $trash } os guarda)
    }

# draft
toast_done_and_found = { $done }; { $found }

# draft
toast_done_items = { $title } ({ $count ->
        [one] { $count } item
       *[other] { $count } itens
    })

# draft
toast_done_then_said = { $done }. { $said }

# draft
toast_failed = { $title }: { $error }

# draft
toast_folder_already_there = A pasta { $name } já estava lá

# draft
toast_goes_on = { $said }. Continua sozinho quando o servidor responder de novo

# draft
toast_joined = { $said }. { $then }

# draft
toast_link_already_in = { $count ->
        [1] Um link para { $name } já estava em { $folder }
       *[other] { $count } links já estavam em { $folder }
    }

# draft
toast_link_failed = Não foi possível criar um link para { $name } em { $folder }: { $why }

# draft
toast_linked = { $count ->
        [1] Criado um link para { $name } em { $folder }
       *[other] Criados { $count } links em { $folder }
    }

# draft
toast_move_failed = Não foi possível mover { $name } para { $folder }: { $why }

# draft
toast_move_not_ended = Não foi possível concluir a movimentação de { $name }: { $why }

# draft
toast_moved = { $count ->
        [1] Movido { $name } para { $folder }
       *[other] Movidos { $count } itens para { $folder }
    }

# draft
toast_moved_in = { $done } ({ $size } em { $took })

# draft
toast_moved_where_pasted = { $count ->
        [1] { $name } foi movido para onde foi colado
       *[other] { $count } itens foram movidos para onde foram colados
    }

# draft
toast_nothing_to_do = { $title }: nada a fazer

# draft
toast_pace = { $speed } · { $left }

# draft
toast_pace_then_sent = { $speed } · depois enviado ao servidor

# draft
toast_quit = { $what } { $how }

# draft
toast_quit_about_to_begin = Uma mudança está para começar.

# draft
toast_quit_how = { $running ->
        [1] { $waiting ->
            [0] O Skwir pode terminá-la sem sua janela, e então sair. Ou parar agora: o que terminou permanece, o que estava no meio é desfeito.
            [one] O Skwir pode terminá-la, e a { $waiting } operação esperando depois dela, sem sua janela, e então sair. Ou parar agora: o que terminou permanece, o que estava no meio é desfeito.
           *[other] O Skwir pode terminá-la, e as { $waiting } operações esperando depois dela, sem sua janela, e então sair. Ou parar agora: o que terminou permanece, o que estava no meio é desfeito.
        }
       *[other] { $waiting ->
            [0] O Skwir pode terminá-las sem sua janela, e então sair. Ou parar agora: o que terminaram permanece, o que estavam fazendo é desfeito.
            [one] O Skwir pode terminá-las, e a { $waiting } operação esperando depois delas, sem sua janela, e então sair. Ou parar agora: o que terminaram permanece, o que estavam fazendo é desfeito.
           *[other] O Skwir pode terminá-las, e as { $waiting } operações esperando depois delas, sem sua janela, e então sair. Ou parar agora: o que terminaram permanece, o que estavam fazendo é desfeito.
        }
    }

# draft
toast_quit_paused = { $title } está pausada.

# draft
toast_quit_paused_beside = { $title } está pausada, e { $count ->
        [one] { $count } outra operação
       *[other] { $count } outras operações
    } ao lado dela.

# draft
toast_quit_running = { $title } ainda está rodando.

# draft
toast_quit_running_beside = { $title } ainda está rodando, e { $count ->
        [one] { $count } outra operação
       *[other] { $count } outras operações
    } ao lado dela.

# draft
toast_redo = Refazer

# draft
toast_rename_failed = Não foi possível renomear { $name } para { $to }: { $why }

# draft
toast_renamed = { $count ->
        [1] Renomeado { $name } para { $to }
       *[other] Renomeados { $count } itens
    }

# draft
toast_restore_failed = Não foi possível restaurar { $name }: { $why }

# draft
toast_restored = { $count ->
        [1] Restaurado { $name }
       *[other] Restaurados { $count } itens
    }

# draft
toast_retry = Tentar de novo

# draft
toast_said_then = { $said }. { $then }

# draft
toast_sending = { $count ->
        [0] enviando ao servidor
        [one] enviando { $count } arquivo ao servidor
       *[other] enviando { $count } arquivos ao servidor
    }

# draft
toast_sending_opening = { $count ->
        [0] Enviando ao servidor
        [one] Enviando { $count } arquivo ao servidor
       *[other] Enviando { $count } arquivos ao servidor
    }

# draft
toast_show = Mostrar

# draft
toast_starts = Começa

# draft
toast_starts_after = começa

# draft
toast_then_sent = depois enviado ao servidor

# draft
toast_then_stopped = { $done }, depois parou: { $error }

# draft
toast_trash_failed = Não foi possível mover { $name } para a Lixeira: { $why }

# draft
toast_trashed = { $count ->
        [1] Movido { $name } para a Lixeira
       *[other] Movidos { $count } itens para a Lixeira
    }

# draft
toast_undid = Desfeito: { $title }

# draft
toast_undo = Desfazer

# draft
toast_waits_for = Espera por { $action }

# draft
toast_waits_for_after = espera por { $action }

# draft
toast_waits_for_disk = Espera pelo disco

# draft
toast_waits_for_disk_after = espera pelo disco

# draft
toast_waits_for_everything = Espera pelo que foi pedido antes dele

# draft
toast_waits_for_everything_after = espera pelo que foi pedido antes dele

# draft
toast_waits_for_room = { $count ->
        [one] Espera a { $count } rodando terminar
       *[other] Espera uma das { $count } rodando terminar
    }

# draft
toast_waits_for_room_after = { $count ->
        [one] espera a { $count } rodando terminar
       *[other] espera uma das { $count } rodando terminar
    }

# draft
toast_waits_for_server = Espera pelo servidor

# draft
toast_waits_for_server_after = espera pelo servidor

# draft
toolbar_title_keys = { $title } · { $keys }

# draft
toolbar_title_value = { $title }: { $value }

# draft
typenames_block_device = Dispositivo de bloco

# draft
typenames_broken_link = Link quebrado

# draft
typenames_char_device = Dispositivo de caractere

# draft
typenames_folder = Pasta

# draft
typenames_kind_archive = Arquivo compactado

# draft
typenames_kind_audio = Áudio

# draft
typenames_kind_document = Documento

# draft
typenames_kind_folder = Pasta

# draft
typenames_kind_font = Fonte

# draft
typenames_kind_image = Imagem

# draft
typenames_kind_other = Outro

# draft
typenames_kind_presentation = Apresentação

# draft
typenames_kind_program = Programa

# draft
typenames_kind_spreadsheet = Planilha

# draft
typenames_kind_text = Texto

# draft
typenames_kind_video = Vídeo

# draft
typenames_pipe = Pipe

# draft
typenames_socket = Socket

# draft
ui_menu_bar_edit = Editar

# draft
ui_menu_bar_file = Arquivo

# draft
ui_menu_bar_go = Ir

# draft
ui_menu_bar_help = Ajuda

# draft
ui_menu_bar_services = Serviços

# draft
ui_menu_bar_view = Visualizar

# draft
ui_menu_bar_window = Janela

# draft
usage_age_day = um dia

# draft
usage_age_longer = mais tempo

# draft
usage_age_month = um mês

# draft
usage_age_week = uma semana

# draft
usage_age_year = um ano

# draft
usage_at_least = ≥ { $said }

# draft
usage_calculating = Calculando tamanhos…

# draft
usage_changed = alterado { $when }

# draft
usage_changed_within = Alterado em

# draft
usage_clean_up_none = Nada para limpar aqui

# draft
usage_clean_up_tip = Encontrar sob o bloco selecionado, ou a pasta medida, o que pode ir para a lixeira: você revisa antes de qualquer coisa se mover

# draft
usage_counted_so_far = contado até agora: { $said }

# draft
usage_counting = contando…

# draft
usage_default_levels = Níveis padrão

# draft
usage_default_levels_tip = Níveis padrão

# draft
usage_delete_keys = { $keys } exclui em definitivo

# draft
usage_detail = { $said }

# draft
usage_detail_cache = { $said } · cache

# draft
usage_detail_trash = { $said } · lixeira

# draft
usage_fewer_levels = Menos níveis

# draft
usage_fewer_levels_tip = Menos níveis (ou Ctrl e a roda)

# draft
usage_freed = { $size } liberados se excluído

# draft
usage_go_there = clique duplo para ir até lá

# draft
usage_hidden_items = { $count ->
        [one] { $count } item oculto
       *[other] { $count } itens ocultos
    }

# draft
usage_how = Clique para selecionar · clique duplo para abrir · Ctrl e a roda para mais ou menos níveis

# draft
usage_in_cache = em um cache, que seu programa faz de novo quando precisa

# draft
usage_in_trash = na Lixeira: esvaziá-la libera isto

# draft
usage_incomplete = incompleto

# draft
usage_is_cache = um cache, que seu programa faz de novo quando precisa

# draft
usage_kind_share = { $kind } { $share }

# draft
usage_legend_kind = { $kind } { $size }

# draft
usage_levels = { $count ->
        [one] { $count } nível
       *[other] { $count } níveis
    }

# draft
usage_mode_age = Idade

# draft
usage_mode_age_tip = Blocos coloridos por quando mudaram por último

# draft
usage_mode_files = Arquivos

# draft
usage_mode_files_tip = Blocos tão grandes quanto os arquivos que contêm

# draft
usage_mode_size = Tamanho

# draft
usage_mode_size_tip = Blocos tão grandes quanto o espaço que ocupam

# draft
usage_mode_types = Tipos

# draft
usage_mode_types_tip = Blocos coloridos pelo tipo de arquivos que os enchem

# draft
usage_more_levels = Mais níveis

# draft
usage_more_levels_tip = Mais níveis (ou Ctrl e a roda)

# draft
usage_one_of_names = { $count ->
       *[other] um de { $count } nomes de seu arquivo
    }

# draft
usage_other_files = Outros arquivos

# draft
usage_other_items = { $count ->
        [one] { $count } outro item
       *[other] { $count } outros itens
    }

# draft
usage_recalculate = Recalcular tamanhos

# draft
usage_reclaimable = { $size } disto em caches e na Lixeira

# draft
usage_scanning = Examinando…

# draft
usage_scanning_read = Examinando… { $count ->
        [one] { $count } pasta lida
       *[other] { $count } pastas lidas
    }

# draft
usage_see_all = clique duplo para ver todos os itens na Lista

# draft
usage_share = { $percent }%

# draft
usage_share_below = <{ $percent }%

# draft
usage_share_of = { $share } de { $folder }

# draft
usage_share_of_files = { $share } dos arquivos em { $folder }

# draft
usage_show_hidden = clique duplo para mostrar arquivos ocultos

# draft
usage_sizes = { $size } · { $alloc } no disco

# draft
usage_smaller_items = { $count ->
        [one] { $count } item menor
       *[other] { $count } itens menores
    }

# draft
usage_striped = Blocos listrados ainda estão sendo contados · as proporções mudarão conforme os tamanhos chegam

# draft
usage_summary_counted = Contado até agora: { $size }

# draft
usage_summary_reclaimable = { $size } em caches e na Lixeira

# draft
usage_trash_frees_nothing = Mover para a Lixeira não libera espaço até ela ser esvaziada

# draft
usage_trash_keys_frees_nothing = { $keys } move para a Lixeira, que não libera espaço até ser esvaziada

# draft
usage_unavailable = O Uso está disponível para pastas do sistema de arquivos

# draft
usage_updating = atualizando…

# draft
usage_within = { $what } em { $trail }

# draft
viewer_reveal_failed = O Skwir não iniciou: { $error }

# draft
viewer_size_setting = O tamanho da última janela que viu um arquivo (skwir view)

# draft
views_arriving_copying = copiando

# draft
views_arriving_from = De { $folder }

# draft
views_arriving_paused = pausado

# draft
views_arriving_said_at = chegando, { $percent }

# draft
views_arriving_said_copying = chegando, copiando

# draft
views_arriving_said_paused = chegando, pausado em { $percent }

# draft
views_arriving_said_starting = chegando, começando

# draft
views_arriving_said_waiting = chegando, esperando

# draft
views_arriving_starting = começando

# draft
views_arriving_tip_copying = copiando com os outros

# draft
views_arriving_tip_landed = no lugar

# draft
views_arriving_tip_paused = pausado

# draft
views_arriving_tip_starting = preparando

# draft
views_arriving_tip_waits = espera sua vez

# draft
views_arriving_waiting = esperando

# draft
views_board = Quadro

# draft
views_board_more_groups = { $count ->
        [one] mais { $count } grupo
       *[other] mais { $count } grupos
    }

# draft
views_columns = Colunas

# draft
views_entry_cut = recortado

# draft
views_entry_described = { $group }; { $said }

# draft
views_entry_hidden = oculto

# draft
views_entry_marks = { $marks }

# draft
views_entry_only_leads = leva ao que o filtro mantém

# draft
views_entry_read = lido até a página { $page } de { $pages }

# draft
views_entry_untaken = não pode ser escolhido aqui

# draft
views_entry_vcs_changed = alterado

# draft
views_entry_vcs_conflict = em conflito

# draft
views_entry_vcs_holds_changes = contém alterações

# draft
views_entry_vcs_holds_conflict = contém um conflito

# draft
views_entry_vcs_holds_new = contém arquivos novos

# draft
views_entry_vcs_holds_staged = contém alterações preparadas

# draft
views_entry_vcs_new = novo

# draft
views_entry_vcs_staged = preparado

# draft
views_entry_writing = sendo escrito

# draft
views_grid = Grade

# draft
views_group_arriving = chegando

# draft
views_group_said = { $group }, { $count ->
        [one] { $count } item
       *[other] { $count } itens
    }

# draft
views_group_said_arriving = { $group }, chegando

# draft
views_group_unknown = Desconhecido

# draft
views_list = Lista

# draft
views_tree = Árvore

# draft
views_writing = escrevendo

# draft
window_tag_chooser = Seletor de arquivos

# draft
window_tag_main = Janela principal

# draft
window_tag_viewer = Visualizador de arquivos

# draft
work_told_asks = O Skwir precisa de uma resposta

# draft
work_told_asks_body = Uma operação espera sua resposta: abra o Skwir para dá-la.

# draft
work_told_finished = { $count ->
        [1] Concluído
       *[other] { $count } operações concluídas
    }

# draft
work_told_finished_stopped = { $finished ->
        [one] { $finished } operação concluída
       *[other] { $finished } operações concluídas
    }, { $stopped ->
        [one] { $stopped } interrompida
       *[other] { $stopped } interrompidas
    }

# draft
work_told_stopped = { $count ->
        [1] Interrompido
       *[other] { $count } operações interrompidas
    }

# draft
work_told_waits_for_server = Esperando pelo servidor

# draft
work_why_actions = { $count ->
        [one] { $count } operação em andamento
       *[other] { $count } operações em andamento
    }

# draft
work_why_under_way = Operações em andamento

# draft
inspector_picture_copy = Copiar imagem

# draft
inspector_picture_copy_source = Copiar código-fonte

# draft
inspector_picture_open = Abrir sozinho

# draft
inspector_picture_save_png = Salvar como PNG

# draft
inspector_picture_save_svg = Salvar como SVG

# draft
inspector_picture_show_diagram = Mostrar diagrama

# draft
inspector_picture_show_source = Mostrar código-fonte

# draft
inspector_the_source = o código-fonte do diagrama

# draft
preview_copied_diagram = Diagrama copiado como imagem

# draft
preview_diagram_name = Diagrama { $number }

# draft
preview_save_diagram = Salvar o diagrama

# draft
preview_diagram_said = Diagrama

# draft
inspector_no_menu = Nada visível tem um menu

# draft
inspector_choose_commit = Escolha um commit para abrir seu menu

# draft
inspector_no_menu_label = Nada tem esse rótulo

# draft
commands_key_inspect_menus = Abrir um menu do que é mostrado

# draft
palette_inspect_menus = Pré-visualização: abrir um menu…

# draft
commands_forget_remembered = Esquecer uma senha lembrada

# draft
commands_forget_remembered_description = O botão Esquecer da lista de senhas lembradas, clicado duas vezes: remover do chaveiro a senha do registro `id`. Só o usuário pode usá-lo.

# draft
commands_remembered = Senhas lembradas

# draft
commands_remembered_description = As senhas que o Skwir guarda no chaveiro porque o usuário pediu que as lembrasse, pelos nomes que o chaveiro lhes dá, agrupadas pelo que abrem; nunca uma senha. Um agente recebe os identificadores e os grupos delas, não os nomes

# draft
commands_unlock_keyring = Desbloquear o chaveiro

# draft
commands_unlock_keyring_description = Desbloquear o chaveiro do ambiente de trabalho na janela dele, para listar as senhas que o Skwir guarda nele. Só o usuário pode usá-lo.

# draft
records_forget = Esquecer

# draft
records_forget_confirm = Clique de novo para esquecer

# draft
remembered_column_detail = Observação

# draft
remembered_column_name = Nome

# draft
remembered_description = As senhas que o Skwir guarda no seu chaveiro porque você pediu que as lembrasse: de discos e imagens de disco criptografados, cofres e servidores.

# draft
remembered_description_more = Esquecer remove uma do chaveiro, e o Skwir não pode recuperá-la: ela será pedida na próxima vez que for necessária. Quem puder abrir o seu chaveiro pode ler o que ele guarda.

# draft
remembered_keyring = Chaveiro

# draft
remembered_locked = O seu chaveiro está bloqueado: desbloqueie-o para ver as senhas que o Skwir guarda nele.

# draft
remembered_not_forgotten = A senha não foi esquecida: { $error }

# draft
remembered_not_in_keyring = Não está mais no seu chaveiro

# draft
remembered_not_unlocked = O chaveiro não foi desbloqueado: { $error }

# draft
remembered_note = Agentes podem pedir para esquecer uma: você responde a cada pedido na janela. Uma senha que outro programa guarda (uma que o Nautilus lembrou) não é listada, e o Skwir nunca a esquece.

# draft
remembered_reading = Lendo o seu chaveiro…

# draft
remembered_title = Senhas lembradas

# draft
remembered_unlock = Desbloquear o chaveiro

# draft
remembered_unnamed = Sem nome

# draft
remembered_unread = O seu chaveiro não respondeu: { $error }

# draft
review_forget = Esquecer

# draft
review_forget_asks = Nada é esquecido até você responder.

# draft
review_forget_cancelled = Cancelado: nada foi esquecido

# draft
review_forget_hint = Enter a esquece, Esc cancela

# draft
review_forget_stopped_waiting = Parou de esperar: nada foi esquecido

# draft
games_view_all = Todos os jogos

# draft
games_view_all_launchers = Todos

# draft
games_view_history = Jogado pela última vez: { $when } · Tempo de jogo: { $time }

# draft
games_view_history_time = Tempo de jogo: { $time }

# draft
games_view_history_when = Jogado pela última vez: { $when }

# draft
games_view_launcher_tip = Escolher de quem mostrar os jogos

# draft
games_view_not_played = Ainda não jogado

# draft
games_view_play = Jogar

# draft
games_view_play_name = Jogar { $name }

# draft
games_view_recent = Jogados recentemente

# draft
games_view_said = { $launcher }. { $history }

# draft
games_view_size = { $size }

# draft
games_view_sort = Ordenar os jogos

# draft
games_view_when = { $when }

# draft
properties_last_played = Jogado pela última vez

# draft
properties_launcher = Iniciador

# draft
properties_play_time = Tempo de jogo

# draft
review_apply_for_good_hint = Enter aplica, e Desfazer não reverte tudo; Esc descarta

# draft
review_step_said_more = { $step }. { $more }

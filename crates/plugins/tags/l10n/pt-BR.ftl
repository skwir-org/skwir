# Catálogo de português (Brasil) de tags, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
tags_add = Adicionar etiquetas

# draft
tags_add_description = Adicionar etiquetas aos itens dados, ou à seleção (plano)

# draft
tags_add_plan = adicionar { $count ->
        [1] etiqueta
       *[other] etiquetas
    } { $tags }

# draft
tags_add_remove_plan = adicionar { $added ->
        [1] etiqueta
       *[other] etiquetas
    } { $add } e remover { $removed ->
        [1] etiqueta
       *[other] etiquetas
    } { $remove }

# draft
tags_add_tag_plan = adicionar etiqueta { $tag }

# draft
tags_all_tags = Todas as etiquetas

# draft
tags_already_called = a etiqueta já se chama { $to }

# draft
tags_aside_no_name = ele não tem um nome pelo qual um arquivo ao lado seja nomeado

# draft
tags_aside_other_layout = { $name } ao lado dele tem outro formato do que um Mac escreve, e o Skwir não reescreve outro

# draft
tags_aside_too_large = { $name } ao lado dele é maior do que o Skwir reescreve

# draft
tags_aside_unreadable = { $name } ao lado dele não pode ser lido: { $error }

# draft
tags_aside_unwritable = seus atributos de Mac são guardados num formato que o Skwir não escreve

# draft
tags_aspect_close = Voltar para a pasta

# draft
tags_aspect_open = Etiquetas desta pasta

# draft
tags_browse = Etiquetas de uma pasta

# draft
tags_browse_description = Mostrar cada etiqueta dos arquivos sob uma pasta (`in`, um caminho absoluto) como locais para navegar, cada uma uma pasta de seus arquivos: a pasta que o painel mostra quando omitido, ou aquela de um local de etiqueta ou de uma pesquisa lá; com `toggle` e nenhuma pasta, um local de etiqueta volta para sua pasta

# draft
tags_browse_here = Navegar pelas etiquetas aqui

# draft
tags_browse_toggle = Etiquetas desta pasta, ou voltar para ela

# draft
tags_category_no_comma = o nome de uma categoria não tem vírgula

# draft
tags_change_plan = mudar etiquetas

# draft
tags_color = Cor da etiqueta

# draft
tags_color_blue = Azul

# draft
tags_color_choice = Cor

# draft
tags_color_description = Escolher a cor que uma etiqueta usa em todo lugar, ou devolver a que seu nome lhe dá

# draft
tags_color_from_name = Do próprio nome

# draft
tags_color_gray = Cinza

# draft
tags_color_green = Verde

# draft
tags_color_not_saved = A cor da etiqueta não foi salva: { $error }

# draft
tags_color_one_of = a cor de uma etiqueta é uma de { $colors }

# draft
tags_color_orange = Laranja

# draft
tags_color_pink = Rosa

# draft
tags_color_purple = Roxo

# draft
tags_color_red = Vermelho

# draft
tags_color_teal = Verde-azulado

# draft
tags_color_yellow = Amarelo

# draft
tags_colors_data = As cores que o usuário escolheu para as etiquetas, por etiqueta em minúsculas: {"{"} etiqueta = cor {"}"}

# draft
tags_comment_accept = Salvar

# draft
tags_comment_item = Comentar…

# draft
tags_comment_menu = Menu de comentário

# draft
tags_comment_menu_description = O Comentar… do menu de contexto, com o comentário do item selecionado

# draft
tags_comment_placeholder = Um comentário sobre a seleção (vazio o remove)

# draft
tags_comment_title = Comentar

# draft
tags_counted = Etiquetas contadas

# draft
tags_counted_description = `{"{"} root, counting, counted, partial {"}"}`: se as etiquetas dos arquivos sob `root` (a pasta pessoal quando omitido) estão sendo contadas para seus locais de etiqueta, a partir de quando uma contagem os cobre (`counted`, em segundos desde a época), e se algumas ficam de fora por falta de espaço (`partial`). Responde da memória

# draft
tags_delete = Remover etiqueta em todo lugar

# draft
tags_delete_description = Tirar uma etiqueta (ou `tags`) de todo arquivo sob a pasta pessoal (ou `root`) que a tenha: os arquivos são pesquisados em um worker e o plano proposto para revisão

# draft
tags_depth_below = Com subetiquetas

# draft
tags_depth_here = Esta etiqueta

# draft
tags_depth_top_below = Todo arquivo etiquetado

# draft
tags_depth_top_here = Estas etiquetas

# draft
tags_drop = Soltar em uma etiqueta

# draft
tags_drop_description = Dar aos arquivos soltos ou colados em um local de etiqueta (`location`) a etiqueta dele: a seleção de um painel (`pane`) ou `entries`; com `move`, fora do local de etiqueta de onde vêm (o do painel, ou `from`). Etiquetas soltas entram nele, um plano para revisão

# draft
tags_drop_on_one = os arquivos recebem uma etiqueta: solte-os nela

# draft
tags_edit = Editar etiquetas

# draft
tags_edit_description = Adicionar algumas etiquetas aos itens dados, ou à seleção, e remover outras, como um plano só: cada item mantém suas outras etiquetas

# draft
tags_edit_item = Editar etiquetas…

# draft
tags_empty_tag = Nenhum arquivo aqui tem esta etiqueta

# draft
tags_empty_tag_detail = Solte arquivos aqui para dar a etiqueta a eles.

# draft
tags_empty_top = Nenhum arquivo aqui tem etiqueta

# draft
tags_empty_top_detail = Dê etiquetas aos arquivos com Etiquetas… no menu deles, ou solte-os em uma etiqueta na barra lateral.

# draft
tags_exclusive = Uma etiqueta de uma categoria por vez

# draft
tags_exclusive_data = As categorias das quais um arquivo tem uma etiqueta por vez: campos, cujos valores são as etiquetas dentro deles

# draft
tags_exclusive_description = Fazer uma categoria (`tag`) guardar uma etiqueta por arquivo por vez, um campo cujos valores são suas etiquetas (`on`), ou várias de novo

# draft
tags_exclusive_not_changed = { $tag } não foi mudada: { $error }

# draft
tags_exclusive_off = Um arquivo pode ter várias etiquetas de { $tag } de novo

# draft
tags_exclusive_on = Um arquivo agora tem uma etiqueta de { $tag } por vez

# draft
tags_export = Copiar uma etiqueta para uma pasta

# draft
tags_export_description = Fazer em `dest` uma pasta dos arquivos que um local de etiqueta (`location`) lista, nomeada como sua etiqueta, com uma pasta dentro para cada etiqueta dentro dela: um plano proposto para revisão. O que uma etiqueta solta ou colada em uma pasta faz

# draft
tags_export_one = copia-se uma etiqueta, não todas

# draft
tags_export_plan = copiar os arquivos etiquetados { $tag } para { $folder }

# draft
tags_files_menu = Etiquetas do menu da seleção

# draft
tags_files_menu_description = A fileira das etiquetas prontas do menu de contexto, e seu submenu Etiquetas: as etiquetas que os arquivos selecionados têm, depois as fixadas. Cada uma é marcada quando todos a têm, parcialmente quando alguns a têm, desconhecida quando nenhum arquivo conhecido a tem e alguns não foram lidos; pressioná-la a alterna em todos

# draft
tags_files_not_found = Os arquivos etiquetados { $tag } não foram encontrados: { $error }

# draft
tags_filter_not_kept = { $done }; seu filtro { $filter } não é mantido com ela

# draft
tags_finder_limits = uma avaliação, ou uma cor de etiqueta diferente das sete do Finder

# draft
tags_follow_both_already = { $to } já estava fixada e colorida como { $count ->
        [1] { $from } estava
       *[other] { $from } estavam
    }

# draft
tags_follow_both_did = manteve { $to } fixada e colorida como { $count ->
        [1] { $from } estava
       *[other] { $from } estavam
    }

# draft
tags_follow_both_will = manter { $to } fixada e colorida como { $count ->
        [1] { $from } estava
       *[other] { $from } estavam
    }

# draft
tags_follow_color_already = { $to } já tinha a cor que { $count ->
        [1] { $from } tinha
       *[other] { $from } tinham
    }

# draft
tags_follow_color_did = deu a { $to } a cor que { $count ->
        [1] { $from } tinha
       *[other] { $from } tinham
    }

# draft
tags_follow_color_will = dar a { $to } a cor que { $count ->
        [1] { $from } tinha
       *[other] { $from } tinham
    }

# draft
tags_follow_pin_already = { $to } já estava fixada onde { $count ->
        [1] { $from } estava
       *[other] { $from } estavam
    }

# draft
tags_follow_pin_did = fixou { $to } onde { $count ->
        [1] { $from } estava
       *[other] { $from } estavam
    }

# draft
tags_follow_pin_will = fixar { $to } onde { $count ->
        [1] { $from } estava
       *[other] { $from } estavam
    }

# draft
tags_follow_unpin_already = { $count ->
        [1] { $from } já estava desafixada
       *[other] { $from } já estavam desafixadas
    }

# draft
tags_follow_unpin_did = desafixou { $count ->
        [1] { $from }
       *[other] { $from }
    }

# draft
tags_follow_unpin_will = desafixar { $count ->
        [1] { $from }
       *[other] { $from }
    }

# draft
tags_give_file_already = { $name } já tinha a etiqueta { $tag }

# draft
tags_give_file_did = deu a { $name } a etiqueta { $tag }

# draft
tags_give_file_will = dar a { $name } a etiqueta { $tag }

# draft
tags_in_category_already = estas etiquetas já estão em { $category }

# draft
tags_in_no_category = estas etiquetas não estão em nenhuma categoria

# draft
tags_include_sub_tags = Incluir subetiquetas

# draft
tags_index_full = Alguns arquivos etiquetados ficam de fora das etiquetas: o espaço que o Skwir lhes dá está cheio

# draft
tags_inside_itself = { $tag } não pode ir para dentro de si mesma

# draft
tags_keep = Fixar a etiqueta mostrada

# draft
tags_keep_description = Fixar a etiqueta que um local de etiqueta de um painel mostra: uma etiqueta da pasta pessoal, não estreitada

# draft
tags_keep_forget = Desafixar esta etiqueta da barra lateral

# draft
tags_keep_one = uma etiqueta da pasta pessoal, não estreitada, é mantida na barra lateral: fixada

# draft
tags_keep_save = Fixar esta etiqueta na barra lateral

# draft
tags_kind_field = Campo

# draft
tags_kind_tag = Etiqueta

# draft
tags_known = Etiquetas conhecidas

# draft
tags_known_description = `{"{"} generation, tags? {"}"}`: toda etiqueta que o usuário tem, cada uma uma vez, da memória: as fixadas, na ordem delas; depois as dadas mais recentemente; depois as vistas em arquivos; depois as contadas sob a pasta pessoal, nos mais arquivos primeiro. `generation` as numera: pedido com a que se tem, `tags` é omitido enquanto ela está atual

# draft
tags_labels_add = Adicionar arquivo…

# draft
tags_labels_columns = a linha { $line } tem { $count ->
        [one] { $count } coluna
       *[other] { $count } colunas
    }, não uma etiqueta e sua tradução, e nenhuma primeira linha dá às colunas os nomes “tag” e “translation”

# draft
tags_labels_description = Arquivos que dão às etiquetas um nome no seu idioma: “blue_hair” pode aparecer como “cabelo azul”.

# draft
tags_labels_description_more = Cada um é um arquivo CSV com uma etiqueta e sua tradução em cada linha, ou um arquivo JSON. Quando vários têm a mesma etiqueta, o primeiro da lista dá o nome: arraste-os para mudar a ordem. Seus arquivos mantêm as etiquetas como estão.

# draft
tags_labels_file = Arquivo

# draft
tags_labels_no_columns = ele não nomeia “tag” e “translation”

# draft
tags_labels_not_json = não foi possível ler seu JSON na linha { $line }

# draft
tags_labels_not_read = As traduções de etiquetas em { $path } não foram lidas: { $why }

# draft
tags_labels_not_utf8 = seu texto não está em UTF-8

# draft
tags_labels_title = Traduções das etiquetas

# draft
tags_labels_too_much = junto com os que vêm antes dele na lista, ele é grande demais

# draft
tags_limit_description = Quanta memória o Skwir pode dar ao que sabe dos arquivos etiquetados, cerca de dezesseis mil arquivos por megabyte, para etiquetas navegadas como pastas, as sugestões da barra lateral e pesquisas de etiqueta mais rápidas.

# draft
tags_limit_description_more = Passando disso, novos arquivos etiquetados ficam de fora das pastas das etiquetas, e o Skwir diz isso.

# draft
tags_limit_title = Espaço para arquivos etiquetados

# draft
tags_list = Listar etiquetas

# draft
tags_list_description = As etiquetas usadas na listagem do painel, com contagens (etiquetas que diferem só por maiúsculas contam como uma); com `read`, lidas também dos arquivos cujas etiquetas a listagem ainda não leu

# draft
tags_looking_home = Procurando os arquivos etiquetados { $tags } na pasta pessoal…

# draft
tags_looking_in = Procurando os arquivos etiquetados { $tags } em { $root }…

# draft
tags_merge_accept = Mesclar

# draft
tags_merge_ask = Mesclar estas etiquetas em uma, em todo arquivo

# draft
tags_merge_item = Mesclar em uma…

# draft
tags_merge_placeholder = A etiqueta em que se tornam

# draft
tags_merge_plan = mesclar as etiquetas { $tags } em { $to }

# draft
tags_merged_into = { $merged ->
        [one] { $merged } arquivo já tinha { $to }, ou várias das etiquetas renomeadas: ele mantém { $to } uma vez.
       *[other] { $merged } arquivos já tinham { $to }, ou várias das etiquetas renomeadas: cada um mantém { $to } uma vez.
    }

# draft
tags_merged_names = { $merged ->
        [one] { $merged } arquivo tinha duas etiquetas que agora têm o mesmo nome: ele mantém essa etiqueta uma vez.
       *[other] { $merged } arquivos tinham duas etiquetas que agora têm o mesmo nome: cada um mantém essa etiqueta uma vez.
    }

# draft
tags_move = Mover etiqueta para uma categoria

# draft
tags_move_accept = Mover

# draft
tags_move_ask = Mover para uma categoria, mantendo os nomes

# draft
tags_move_description = Pôr uma etiqueta (ou `tags`) na categoria `into`, mantendo seu próprio nome (`Paris` em `Locais/França` vira `Locais/França/Paris`), ou fora de sua categoria sem `into`, em todo arquivo sob a pasta pessoal (ou `root`): os arquivos são pesquisados em um worker e o plano proposto para revisão

# draft
tags_move_file_already = { $name } já estava em { $tag }

# draft
tags_move_file_did = moveu { $name } de { $from } para { $tag }

# draft
tags_move_file_will = mover { $name } de { $from } para { $tag }

# draft
tags_move_into_plan = mover a etiqueta { $tag } para { $into }

# draft
tags_move_item = Mover para categoria…

# draft
tags_move_out_all_item = Mover para fora de suas categorias

# draft
tags_move_out_item = Mover para fora de { $category }

# draft
tags_move_out_plan = mover a etiqueta { $tag } para fora de sua categoria

# draft
tags_move_placeholder = Categoria (Locais/França)

# draft
tags_move_several_into_plan = mover as etiquetas { $tags } para { $into }

# draft
tags_move_several_plan = mover as etiquetas { $tags }

# draft
tags_move_tag_plan = mover da etiqueta { $from } para a etiqueta { $tag }

# draft
tags_narrow = Estreitar um local de etiqueta

# draft
tags_narrow_deep_only = um local de etiqueta é estreitado por `deep`; `{ $facet }` é a lente do painel (query.narrow)

# draft
tags_narrow_description = Mostrar, no local de etiqueta que o painel mostra, todo arquivo dentro da etiqueta (`facet` `deep`), não só os etiquetados com ela exatamente; `on` false desfaz, omitido alterna. Outras etiquetas, categorias e anos são a lente do painel (`query.narrow`)

# draft
tags_needs_name = uma etiqueta precisa de um nome

# draft
tags_needs_search = encontrar os arquivos etiquetados precisa do plugin Pesquisa

# draft
tags_new = Nova etiqueta

# draft
tags_new_accept = Criar

# draft
tags_new_ask = Nova etiqueta

# draft
tags_new_description = Criar uma etiqueta `name` na etiqueta que um local de etiqueta mostra (`location`): mostrada lá até um arquivo recebê-la

# draft
tags_new_in_ask = Nova etiqueta em { $tag }

# draft
tags_new_placeholder = Nome

# draft
tags_new_verb = Nova etiqueta…

# draft
tags_no_comma = o nome de uma etiqueta não tem vírgula

# draft
tags_no_home = nenhuma pasta pessoal

# draft
tags_no_home_to_find = nenhuma pasta pessoal onde encontrar etiquetas

# draft
tags_no_rating = Sem avaliação

# draft
tags_no_such_pane = não existe esse painel

# draft
tags_none_tagged_home = Nenhum arquivo na pasta pessoal está etiquetado { $tags }

# draft
tags_none_tagged_in = Nenhum arquivo em { $root } está etiquetado { $tags }

# draft
tags_one_at_a_time = Uma etiqueta de { $category } por vez

# draft
tags_open = Abrir uma etiqueta

# draft
tags_open_description = Mostrar os arquivos da pasta pessoal que têm uma etiqueta, e um local para cada etiqueta dentro dela, como sua cápsula fixada faz, no painel dado ou no ativo

# draft
tags_open_tag = Abrir etiqueta

# draft
tags_pane_shows_no_tags = o painel não mostra nenhuma etiqueta

# draft
tags_pane_shows_nothing = o painel não mostra nada

# draft
tags_pill = Uma etiqueta, aqui

# draft
tags_pill_description = Uma etiqueta da barra lateral clicada com Shift (`how` `also`: também os arquivos mostrados que a têm) ou Alt (`here`: seus arquivos na pasta mostrada)

# draft
tags_pin = Fixar etiquetas

# draft
tags_pin_description = Manter etiquetas (`tag`, `tags`) na barra lateral, antes da etiqueta fixada `before` ou por último; move as que estão fixadas

# draft
tags_pin_item = Fixar na barra lateral

# draft
tags_pin_moved = Moveu a etiqueta { $tag }

# draft
tags_pinned = { $count ->
        [1] Fixou a etiqueta { $tag } na barra lateral
       *[other] Fixou { $count } etiquetas na barra lateral
    }

# draft
tags_pinned_data = As etiquetas fixadas na barra lateral, na ordem delas

# draft
tags_pins = Definir etiquetas fixadas

# draft
tags_pins_back = Repôs as etiquetas fixadas como estavam

# draft
tags_pins_description = Fixar exatamente `tags`, na ordem delas: o que um Desfazer de uma fixação roda

# draft
tags_pins_not_saved = as etiquetas fixadas não foram salvas

# draft
tags_pins_not_saved_said = As etiquetas fixadas não foram salvas: { $error }

# draft
tags_place_files = { $files ->
        [0] Nenhum arquivo da pasta pessoal tem esta etiqueta ainda
        [one] { $files } arquivo da pasta pessoal tem esta etiqueta
       *[other] { $files } arquivos da pasta pessoal têm esta etiqueta
    }

# draft
tags_place_files_within = { $files ->
        [0] Nenhum arquivo da pasta pessoal tem a própria categoria
        [one] { $files } arquivo da pasta pessoal tem a própria categoria
       *[other] { $files } arquivos da pasta pessoal têm a própria categoria
    }; { $tags ->
        [one] { $tags } etiqueta da categoria está em arquivos
       *[other] { $tags } etiquetas da categoria estão em arquivos
    }

# draft
tags_place_menu = Menu das etiquetas

# draft
tags_place_menu_description = Os itens do menu de contexto para as etiquetas selecionadas em um local de etiqueta. Responde da memória

# draft
tags_plan_note_home = { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    } na pasta pessoal; o que suas exclusões deixam de fora fica de fora.

# draft
tags_plan_note_home_merged = { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    } na pasta pessoal; o que suas exclusões deixam de fora fica de fora. { $merged }

# draft
tags_plan_note_in = { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    } em { $root }; o que suas exclusões deixam de fora fica de fora.

# draft
tags_plan_note_in_merged = { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    } em { $root }; o que suas exclusões deixam de fora fica de fora. { $merged }

# draft
tags_plugin_description = Etiquetas, avaliações e comentários guardados nos atributos estendidos dos arquivos, sem banco de dados; de onde os downloads vieram

# draft
tags_plugin_off = o plugin Etiquetas está desativado

# draft
tags_plugin_title = Etiquetas

# draft
tags_rating_choice = Avaliação

# draft
tags_ready_both = Etiquetas fixadas e cores

# draft
tags_ready_colors = Cores

# draft
tags_ready_description = As etiquetas que o menu dos arquivos oferece como uma fileira de pontos, cada uma com um só clique.

# draft
tags_ready_description_more = As etiquetas fixadas são as da barra lateral, na ordem e nas cores delas: fixe uma etiqueta para tê-la aqui. São mostradas no máximo { $most }.

# draft
tags_ready_none = Nenhuma

# draft
tags_ready_pinned = Etiquetas fixadas

# draft
tags_ready_row = Etiquetas

# draft
tags_ready_title = Etiquetas no menu dos arquivos

# draft
tags_remove = Remover etiquetas

# draft
tags_remove_all_plan = remover etiquetas

# draft
tags_remove_all_verb = Remover todas as etiquetas

# draft
tags_remove_description = Remover etiquetas dos itens dados, ou da seleção (plano)

# draft
tags_remove_everywhere_item = Remover etiqueta de todo arquivo…

# draft
tags_remove_everywhere_plan = remover a etiqueta { $tag } de todo arquivo

# draft
tags_remove_from_files = { $count ->
        [1] Remover deste arquivo
       *[other] Remover dos arquivos selecionados
    }

# draft
tags_remove_from_verb = Remover de { $tag }

# draft
tags_remove_plan = remover { $count ->
        [1] etiqueta
       *[other] etiquetas
    } { $tags }

# draft
tags_remove_several_everywhere_plan = remover as etiquetas { $tags } de todo arquivo

# draft
tags_rename = Renomear etiqueta em todo lugar

# draft
tags_rename_accept = Renomear

# draft
tags_rename_ask = Renomear a etiqueta { $tag } em todo arquivo

# draft
tags_rename_description = Renomear uma etiqueta (ou mesclar `tags`) em todo arquivo sob a pasta pessoal (ou `root`) que a tenha, mesclando-a com uma etiqueta do novo nome onde um arquivo tem as duas: os arquivos são pesquisados em um worker e o plano proposto para revisão

# draft
tags_rename_placeholder = Novo nome (uma etiqueta existente as mescla)

# draft
tags_rename_plan = renomear a etiqueta { $tag } para { $to }

# draft
tags_rename_verb = Renomear etiqueta…

# draft
tags_restore_already = as etiquetas fixadas e suas cores já estavam de volta

# draft
tags_restore_did = repôs as etiquetas fixadas e suas cores

# draft
tags_restore_will = repor as etiquetas fixadas e suas cores

# draft
tags_search_cancelled = cancelado

# draft
tags_search_no_location = a pesquisa não deu nenhum local

# draft
tags_search_stopped = a pesquisa parou

# draft
tags_selected = Etiquetas da seleção

# draft
tags_selected_description = `{"{"} items, tags: [{"{"} name, count, color? {"}"}], known {"}"}`: as etiquetas da seleção, lidas de seus arquivos, com quantos carregam cada uma e a cor que um arquivo dá a uma (a de uma etiqueta do Finder), e as etiquetas conhecidas, as fixadas primeiro, depois as usadas mais recentemente

# draft
tags_set = Definir etiquetas

# draft
tags_set_description = Substituir as etiquetas dos itens dados, ou da seleção (plano)

# draft
tags_set_plan = definir { $count ->
        [1] etiqueta
       *[other] etiquetas
    } { $tags }

# draft
tags_show_files_here = Mostrar os arquivos dela aqui

# draft
tags_shown_both = Tradução e etiqueta

# draft
tags_shown_description = Como aparecem as etiquetas que têm uma tradução.

# draft
tags_shown_description_more = Quando não há espaço para as duas, só a tradução aparece. Digitar qualquer uma delas encontra a etiqueta.

# draft
tags_shown_label = Tradução

# draft
tags_shown_tag = Etiqueta

# draft
tags_shown_title = Etiquetas traduzidas

# draft
tags_stars = { $stars ->
        [one] { $stars } estrela
       *[other] { $stars } estrelas
    }

# draft
tags_store_appledouble = Os arquivos ._ de um Mac, ao lado dos arquivos em volumes sem atributos

# draft
tags_store_finder = As etiquetas e os comentários do Finder de um Mac

# draft
tags_store_xdg = Os atributos do ambiente (KDE, Dolphin, Baloo)

# draft
tags_suggested_description = Até uma etiqueta ser fixada, quantas a barra lateral sugere, as dos mais arquivos primeiro; 0 não sugere nenhuma.

# draft
tags_suggested_title = Etiquetas sugeridas na barra lateral

# draft
tags_suggestion_detail = Etiqueta · { $tag }

# draft
tags_tag_menu = Menu de uma etiqueta

# draft
tags_tag_menu_description = Os itens do menu de uma etiqueta onde ela é mostrada: seu chip em Propriedades (tags), sua cápsula na barra lateral (location). Responde da memória

# draft
tags_title = Etiquetas

# draft
tags_toggle = Alternar uma etiqueta

# draft
tags_toggle_description = Dar aos itens dados, ou à seleção, uma etiqueta, ou tirá-la de todo item quando todos a têm: um comando para associar a uma tecla; com `on`, dá-la (true) ou tirá-la (false) seja o que eles tiverem (plano)

# draft
tags_toggle_form = Alternar a etiqueta { $tag }

# draft
tags_unpin = Desafixar etiquetas

# draft
tags_unpin_description = Tirar etiquetas (`tag`, `tags`) da barra lateral; seus arquivos as mantêm

# draft
tags_unpin_item = Desafixar da barra lateral

# draft
tags_unpinned = { $count ->
        [1] Desafixou a etiqueta { $tag }
       *[other] Desafixou { $count } etiquetas
    }

# draft
tags_untag = Remover da etiqueta

# draft
tags_untag_all_file_already = { $name } já não tinha etiquetas

# draft
tags_untag_all_file_did = removeu as etiquetas de { $name }

# draft
tags_untag_all_file_will = remover as etiquetas de { $name }

# draft
tags_untag_all_plan = remover todas as etiquetas

# draft
tags_untag_description = Tirar a etiqueta que um local de etiqueta mostra (a do painel, ou `location`) dos arquivos selecionados; etiquetas selecionadas lá são tiradas de todo arquivo, um plano para revisão. O que Delete faz em um local de etiqueta

# draft
tags_untag_file_already = a etiqueta { $tag } já estava fora de { $name }

# draft
tags_untag_file_did = removeu a etiqueta { $tag } de { $name }

# draft
tags_untag_file_will = remover a etiqueta { $tag } de { $name }

# draft
tags_untag_plan = remover a etiqueta { $tag }

# draft
tags_what_new_name = qual nome novo?

# draft
tags_which_category = qual categoria?

# draft
tags_which_tag = qual etiqueta?

# draft
tags_with_sub_tags = Com subetiquetas

# draft
tags_xdg_limits = uma vírgula em uma etiqueta, ou a cor de uma etiqueta

# draft
tags_zone_origin = Baixado de

# draft
tags_zone_referrer = Encontrado em

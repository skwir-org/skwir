# Catálogo de português (Portugal) de tags, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
tags_aside_no_name = não tem um nome pelo qual um ficheiro ao lado seja nomeado

# draft
tags_aside_unwritable = os seus atributos de Mac são guardados num formato que o Skwir não escreve

# draft
tags_browse_description = Mostrar cada etiqueta dos ficheiros sob uma pasta (`in`, um caminho absoluto) como locais para navegar, cada uma uma pasta dos seus ficheiros: a pasta que o painel mostra quando omitido, ou aquela de um local de etiqueta ou de uma pesquisa lá; com `toggle` e nenhuma pasta, um local de etiqueta volta para a sua pasta

# draft
tags_color_description = Escolher a cor que uma etiqueta usa em todo o lado, ou devolver a que o seu nome lhe dá

# draft
tags_color_gray = Cinzento

# draft
tags_color_not_saved = A cor da etiqueta não foi guardada: { $error }

# draft
tags_colors_data = As cores que o utilizador escolheu para as etiquetas, por etiqueta em minúsculas: {"{"} etiqueta = cor {"}"}

# draft
tags_comment_accept = Guardar

# draft
tags_comment_placeholder = Um comentário sobre a seleção (vazio, remove-o)

# draft
tags_counted_description = `{"{"} root, counting, counted, partial {"}"}`: se as etiquetas dos ficheiros sob `root` (a pasta pessoal quando omitido) estão a ser contadas para os seus locais de etiqueta, a partir de quando uma contagem os cobre (`counted`, em segundos desde a época), e se algumas ficam de fora por falta de espaço (`partial`). Responde da memória

# draft
tags_delete = Remover a etiqueta em todo o lado

# draft
tags_delete_description = Tirar uma etiqueta (ou `tags`) de todos os ficheiros sob a pasta pessoal (ou `root`) que a tenham: os ficheiros são pesquisados num worker e o plano proposto para revisão

# draft
tags_depth_top_below = Todos os ficheiros etiquetados

# draft
tags_drop = Largar numa etiqueta

# draft
tags_drop_description = Dar aos ficheiros largados ou colados num local de etiqueta (`location`) a etiqueta dele: a seleção de um painel (`pane`) ou `entries`; com `move`, fora do local de etiqueta de onde vêm (o do painel, ou `from`). Etiquetas largadas entram nele, um plano para revisão

# draft
tags_drop_on_one = os ficheiros recebem uma etiqueta: largue-os nela

# draft
tags_edit_description = Adicionar algumas etiquetas aos itens dados, ou à seleção, e remover outras, como um plano só: cada item mantém as suas outras etiquetas

# draft
tags_empty_tag = Nenhum ficheiro aqui tem esta etiqueta

# draft
tags_empty_tag_detail = Largue ficheiros aqui para lhes dar a etiqueta.

# draft
tags_empty_top = Nenhum ficheiro aqui tem etiqueta

# draft
tags_empty_top_detail = Dê etiquetas aos ficheiros com Etiquetas… no menu deles, ou largue-os numa etiqueta na barra lateral.

# draft
tags_exclusive = Uma etiqueta de uma categoria de cada vez

# draft
tags_exclusive_data = As categorias das quais um ficheiro tem uma etiqueta de cada vez: campos, cujos valores são as etiquetas dentro deles

# draft
tags_exclusive_description = Fazer uma categoria (`tag`) guardar uma etiqueta por ficheiro de cada vez, um campo cujos valores são as suas etiquetas (`on`), ou várias de novo

# draft
tags_exclusive_off = Um ficheiro pode ter várias etiquetas de { $tag } de novo

# draft
tags_exclusive_on = Um ficheiro tem agora uma etiqueta de { $tag } de cada vez

# draft
tags_export_description = Fazer em `dest` uma pasta dos ficheiros que um local de etiqueta (`location`) lista, com o nome da sua etiqueta, com uma pasta dentro para cada etiqueta dentro dela: um plano proposto para revisão. O que uma etiqueta largada ou colada numa pasta faz

# draft
tags_export_plan = copiar os ficheiros etiquetados { $tag } para { $folder }

# draft
tags_files_menu_description = A fila das etiquetas prontas do menu de contexto, e o seu submenu Etiquetas: as etiquetas que os ficheiros selecionados têm, depois as fixadas. Cada uma é marcada quando todos a têm, parcialmente quando alguns a têm, desconhecida quando nenhum ficheiro conhecido a tem e alguns não foram lidos; premi-la alterna-a em todos

# draft
tags_files_not_found = Os ficheiros etiquetados { $tag } não foram encontrados: { $error }

# draft
tags_filter_not_kept = { $done }; o seu filtro { $filter } não é mantido com ela

# draft
tags_index_full = Alguns ficheiros etiquetados ficam de fora das etiquetas: o espaço que o Skwir lhes dá está cheio

# draft
tags_known_description = `{"{"} generation, tags? {"}"}`: todas as etiquetas que o utilizador tem, cada uma uma vez, da memória: as fixadas, pela sua ordem; depois as dadas mais recentemente; depois as vistas em ficheiros; depois as contadas sob a pasta pessoal, as que estão em mais ficheiros primeiro. `generation` numera-as: pedido com a que se tem, `tags` é omitido enquanto ela está atual

# draft
tags_labels_add = Adicionar ficheiro…

# draft
tags_labels_columns = a linha { $line } tem { $count ->
        [one] { $count } coluna
       *[other] { $count } colunas
    }, não uma etiqueta e a sua tradução, e nenhuma primeira linha dá às colunas os nomes “tag” e “translation”

# draft
tags_labels_description = Ficheiros que dão às etiquetas um nome no seu idioma: “blue_hair” pode aparecer como “cabelo azul”.

# draft
tags_labels_description_more = Cada um é um ficheiro CSV com uma etiqueta e a sua tradução em cada linha, ou um ficheiro JSON. Quando vários têm a mesma etiqueta, o primeiro da lista dá-lhe o nome: arraste-os para mudar a ordem. Os seus ficheiros mantêm as etiquetas como estão.

# draft
tags_labels_file = Ficheiro

# draft
tags_labels_not_json = não foi possível ler o seu JSON na linha { $line }

# draft
tags_labels_not_utf8 = o seu texto não está em UTF-8

# draft
tags_labels_too_much = juntamente com os que o precedem na lista, é demasiado grande

# draft
tags_limit_description = Quanta memória o Skwir pode dar ao que sabe dos ficheiros etiquetados, cerca de dezasseis mil ficheiros por megabyte, para etiquetas navegadas como pastas, as sugestões da barra lateral e pesquisas de etiqueta mais rápidas.

# draft
tags_limit_description_more = Passado esse limite, novos ficheiros etiquetados ficam de fora das pastas das etiquetas, e o Skwir diz isso.

# draft
tags_limit_title = Espaço para ficheiros etiquetados

# draft
tags_list_description = As etiquetas usadas na listagem do painel, com contagens (etiquetas que diferem só por maiúsculas contam como uma); com `read`, lidas também dos ficheiros cujas etiquetas a listagem ainda não leu

# draft
tags_looking_home = A procurar os ficheiros etiquetados { $tags } na pasta pessoal…

# draft
tags_looking_in = A procurar os ficheiros etiquetados { $tags } em { $root }…

# draft
tags_merge_accept = Juntar

# draft
tags_merge_ask = Juntar estas etiquetas numa só, em todos os ficheiros

# draft
tags_merge_item = Juntar numa só…

# draft
tags_merge_plan = juntar as etiquetas { $tags } em { $to }

# draft
tags_merged_into = { $merged ->
        [one] { $merged } ficheiro já tinha { $to }, ou várias das etiquetas cujo nome muda: mantém { $to } uma vez.
       *[other] { $merged } ficheiros já tinham { $to }, ou várias das etiquetas cujo nome muda: cada um mantém { $to } uma vez.
    }

# draft
tags_merged_names = { $merged ->
        [one] { $merged } ficheiro tinha duas etiquetas que agora têm o mesmo nome: mantém essa etiqueta uma vez.
       *[other] { $merged } ficheiros tinham duas etiquetas que agora têm o mesmo nome: cada um mantém essa etiqueta uma vez.
    }

# draft
tags_move_description = Pôr uma etiqueta (ou `tags`) na categoria `into`, mantendo o seu próprio nome (`Paris` em `Locais/França` passa a ser `Locais/França/Paris`), ou fora da sua categoria sem `into`, em todos os ficheiros sob a pasta pessoal (ou `root`): os ficheiros são pesquisados num worker e o plano proposto para revisão

# draft
tags_move_out_all_item = Mover para fora das suas categorias

# draft
tags_move_out_plan = mover a etiqueta { $tag } para fora da sua categoria

# draft
tags_narrow_description = Mostrar, no local de etiqueta que o painel mostra, todos os ficheiros dentro da etiqueta (`facet` `deep`), não só os etiquetados exatamente com ela; `on` false desfaz, omitido alterna. Outras etiquetas, categorias e anos são a lente do painel (`query.narrow`)

# draft
tags_needs_search = encontrar os ficheiros etiquetados precisa do plugin Pesquisa

# draft
tags_new_description = Criar uma etiqueta `name` na etiqueta que um local de etiqueta mostra (`location`): mostrada lá até um ficheiro a receber

# draft
tags_none_tagged_home = Nenhum ficheiro na pasta pessoal está etiquetado { $tags }

# draft
tags_none_tagged_in = Nenhum ficheiro em { $root } está etiquetado { $tags }

# draft
tags_one_at_a_time = Uma etiqueta de { $category } de cada vez

# draft
tags_open_description = Mostrar os ficheiros da pasta pessoal que têm uma etiqueta, e um local para cada etiqueta dentro dela, como faz a sua cápsula fixada, no painel dado ou no ativo

# draft
tags_pill_description = Uma etiqueta da barra lateral clicada com Shift (`how` `also`: também os ficheiros mostrados que a têm) ou Alt (`here`: os seus ficheiros na pasta mostrada)

# draft
tags_pins_description = Fixar exatamente `tags`, na ordem delas: o que um Desfazer de uma fixação executa

# draft
tags_pins_not_saved = as etiquetas fixadas não foram guardadas

# draft
tags_pins_not_saved_said = As etiquetas fixadas não foram guardadas: { $error }

# draft
tags_place_files = { $files ->
        [0] Nenhum ficheiro da pasta pessoal tem esta etiqueta ainda
        [one] { $files } ficheiro da pasta pessoal tem esta etiqueta
       *[other] { $files } ficheiros da pasta pessoal têm esta etiqueta
    }

# draft
tags_place_files_within = { $files ->
        [0] Nenhum ficheiro da pasta pessoal tem a própria categoria
        [one] { $files } ficheiro da pasta pessoal tem a própria categoria
       *[other] { $files } ficheiros da pasta pessoal têm a própria categoria
    }; { $tags ->
        [one] { $tags } etiqueta da categoria está em ficheiros
       *[other] { $tags } etiquetas da categoria estão em ficheiros
    }

# draft
tags_place_menu_description = Os itens do menu de contexto para as etiquetas selecionadas num local de etiqueta. Responde da memória

# draft
tags_plan_note_home = { $count ->
        [one] { $count } ficheiro
       *[other] { $count } ficheiros
    } na pasta pessoal; o que as suas exclusões deixam de fora fica de fora.

# draft
tags_plan_note_home_merged = { $count ->
        [one] { $count } ficheiro
       *[other] { $count } ficheiros
    } na pasta pessoal; o que as suas exclusões deixam de fora fica de fora. { $merged }

# draft
tags_plan_note_in = { $count ->
        [one] { $count } ficheiro
       *[other] { $count } ficheiros
    } em { $root }; o que as suas exclusões deixam de fora fica de fora.

# draft
tags_plan_note_in_merged = { $count ->
        [one] { $count } ficheiro
       *[other] { $count } ficheiros
    } em { $root }; o que as suas exclusões deixam de fora fica de fora. { $merged }

# draft
tags_plugin_description = Etiquetas, avaliações e comentários guardados nos atributos estendidos dos ficheiros, sem base de dados; de onde vieram as transferências

# draft
tags_ready_description = As etiquetas que o menu dos ficheiros oferece como uma fila de pontos, cada uma com um só clique.

# draft
tags_ready_title = Etiquetas no menu dos ficheiros

# draft
tags_remove_everywhere_item = Remover etiqueta de todos os ficheiros…

# draft
tags_remove_everywhere_plan = remover a etiqueta { $tag } de todos os ficheiros

# draft
tags_remove_from_files = { $count ->
        [1] Remover deste ficheiro
       *[other] Remover dos ficheiros selecionados
    }

# draft
tags_remove_several_everywhere_plan = remover as etiquetas { $tags } de todos os ficheiros

# draft
tags_rename = Mudar o nome da etiqueta em todo o lado

# draft
tags_rename_accept = Mudar o nome

# draft
tags_rename_ask = Mudar o nome da etiqueta { $tag } em todos os ficheiros

# draft
tags_rename_description = Mudar o nome de uma etiqueta (ou juntar `tags`) em todos os ficheiros sob a pasta pessoal (ou `root`) que a tenham, juntando-a com uma etiqueta do novo nome onde um ficheiro tem as duas: os ficheiros são pesquisados num worker e o plano proposto para revisão

# draft
tags_rename_placeholder = Novo nome (o de uma etiqueta existente junta-as)

# draft
tags_rename_plan = mudar o nome da etiqueta { $tag } para { $to }

# draft
tags_rename_verb = Mudar o nome da etiqueta…

# draft
tags_restore_already = as etiquetas fixadas e as suas cores já estavam de volta

# draft
tags_restore_did = repôs as etiquetas fixadas e as suas cores

# draft
tags_restore_will = repor as etiquetas fixadas e as suas cores

# draft
tags_selected_description = `{"{"} items, tags: [{"{"} name, count, color? {"}"}], known {"}"}`: as etiquetas da seleção, lidas dos seus ficheiros, com quantos levam cada uma e a cor que um ficheiro dá a uma (a de uma etiqueta do Finder), e as etiquetas conhecidas, as fixadas primeiro, depois as usadas mais recentemente

# draft
tags_show_files_here = Mostrar os ficheiros dela aqui

# draft
tags_shown_description_more = Quando não há espaço para ambas, só a tradução aparece. Escrever qualquer uma delas encontra a etiqueta.

# draft
tags_store_appledouble = Os ficheiros ._ de um Mac, ao lado dos ficheiros em volumes sem atributos

# draft
tags_suggested_description = Até uma etiqueta ser fixada, quantas a barra lateral sugere, as que estão em mais ficheiros primeiro; 0 não sugere nenhuma.

# draft
tags_tag_menu_description = Os itens do menu de uma etiqueta onde ela é mostrada: o seu chip em Propriedades (tags), a sua cápsula na barra lateral (location). Responde da memória

# draft
tags_toggle_description = Dar aos itens dados, ou à seleção, uma etiqueta, ou tirá-la de todos os itens quando todos a têm: um comando para associar a uma tecla; com `on`, dá-la (true) ou tirá-la (false) seja o que eles tiverem (plano)

# draft
tags_unpin_description = Tirar etiquetas (`tag`, `tags`) da barra lateral; os seus ficheiros mantêm-nas

# draft
tags_untag_description = Tirar a etiqueta que um local de etiqueta mostra (a do painel, ou `location`) dos ficheiros selecionados; etiquetas selecionadas lá são tiradas de todos os ficheiros, um plano para revisão. O que Delete faz num local de etiqueta

# draft
tags_xdg_limits = uma vírgula numa etiqueta, ou a cor de uma etiqueta

# draft
tags_zone_origin = Transferido de

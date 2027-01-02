# Catálogo de português (Portugal) de query, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
query_app_ended = a aplicação terminou

# draft
query_below = Esta pasta e as suas subpastas

# draft
query_below_description = Pesquisar na pasta do painel e nas suas subpastas pelo que a filtra: a sua lente e as palavras escritas sobre ela

# draft
query_complete_description = { $shape }: o que o termo que termina em `caret` (bytes; o fim quando omitido) pode continuar, o `text` de cada item escrito no lugar de `range`: as chaves que uma palavra inicia, os valores de uma chave (categorias, as etiquetas dos ficheiros do painel e depois as outras do utilizador, no máximo 200 delas, `more` a contar as deixadas de fora, períodos, tamanhos, estrelas); `typing` quando esse termo ainda está incompleto

# draft
query_contains_placeholder = Texto que os ficheiros contêm

# draft
query_depth_below = Esta pasta e as suas subpastas

# draft
query_describe_description = Os chips da pesquisa, como o campo de endereço os desenha para um painel que mostra uma pesquisa: cada faceta (palavras, categoria, modificado, capturado, tamanho, etiqueta, conteúdo, onde; criado e último acesso depois de definidos) com o seu valor e a invocação que cada uma das suas escolhas executa, e depois as partes que nenhuma faceta contém

# draft
query_describe_filter_description = { $shape }: o que filtra o painel (a sua lente e as palavras escritas sobre ela, ADR-107) como os chips de uma pesquisa (`query.describe`), cada escolha mudando-o (`query.filter`): a profundidade com que procura (de uma pasta: só esta pasta, ou as suas subpastas pesquisadas, `query.below`), e depois cada faceta, definida e não

# draft
query_edit = Editar pesquisa guardada

# draft
query_edit_accept = Guardar

# draft
query_edit_description = Mudar o que uma pesquisa guardada procura, ou o que filtra um local guardado; o seu nome e o seu lugar na barra lateral ficam

# draft
query_edit_search_title = Editar pesquisa guardada

# draft
query_field_among = entre os ficheiros { GENDER($place) ->
        [masculine] { FORM($place, case: "de") }
        [feminine] { FORM($place, case: "de") }
       *[other] de { $place }
    }

# draft
query_field_in_folders = { GENDER($place) ->
        [masculine] { FORM($place, case: "em") }
        [feminine] { FORM($place, case: "em") }
       *[other] em { $place }
    } e nas suas pastas

# draft
query_field_narrow_tags = Escreva mais do nome para as restringir

# draft
query_field_type_value = Escreva um valor para pesquisar

# draft
query_field_within = entre todos os ficheiros dentro { GENDER($place) ->
        [masculine] { FORM($place, case: "de") }
        [feminine] { FORM($place, case: "de") }
       *[other] de { $place }
    }

# draft
query_filter_description = Mudar uma faceta do que filtra o painel (as palavras escritas sobre ele no campo de endereço, a sua lente), como `query.refine` muda a de uma pesquisa; o local continua mostrado

# draft
query_filter_taken = este filtro já está guardado como { $name }

# draft
query_forget = Remover pesquisa guardada

# draft
query_forget_description = Tirar uma pesquisa guardada da barra lateral, nomeada pela sua pesquisa (um local guardado pelo seu filtro e `at`) ou pelo seu nome

# draft
query_forget_recent_description = Tirar uma pesquisa das que o campo de endereço oferece como executadas ultimamente

# draft
query_here_description = Mostrar a pesquisa do painel como a pasta em que procura, filtrada pelas suas palavras, quando só a pasta as consegue dizer; senão, pesquisar só essa pasta. Uma pasta fica como está

# draft
query_keep_place = Guardar com este filtro

# draft
query_keep_search = Guardar esta pesquisa

# draft
query_key_comment_example = palavras no comentário de um ficheiro

# draft
query_key_excluded_example = o que as suas exclusões deixam de fora também: { $yes }, { $no }

# draft
query_key_hidden = Ficheiros ocultos também, ou nunca

# draft
query_key_in_example = uma pasta, "~/Os meus ficheiros"

# draft
query_key_page = Um arquivo com uma página etiquetada

# draft
query_key_taken_example = 2023, last-year, pelo relógio da câmara

# draft
query_key_type = Ficheiros, pastas ou ligações

# draft
query_like_no_file = { $key } não indica nenhum ficheiro em { $path }

# draft
query_like_not_utf8 = não é possível pesquisar ficheiros como { $path }: o caminho dele não é UTF-8

# draft
query_list = Listar pesquisas guardadas

# draft
query_list_description = Devolver as pesquisas guardadas, na ordem da barra lateral

# draft
query_location_description = { $shape }: a pesquisa pelo valor de uma faceta (`tag` `trabalho`, ou `tag` sozinha para qualquer etiqueta) a partir de `root` ou da pasta pessoal, para quem mostra ou executa uma pesquisa sem escrever a sua sintaxe

# draft
query_move = Mover pesquisa guardada

# draft
query_move_description = Pôr uma pesquisa guardada antes de outra na barra lateral, ou em último lugar

# draft
query_narrow_description = Mudar uma faceta da lente do painel (ADR-107: o que do seu filtro ou da sua pesquisa a listagem consegue decidir, os seus ficheiros de uma categoria, de um ano, com ou sem uma etiqueta), mantida enquanto o painel mostra outros locais até ser tirada: a de uma pesquisa no lugar dela, o filtro de qualquer outra coisa; sem `facet`, tirar a lente

# draft
query_no_saved_named = nenhuma pesquisa guardada chamada { $name }

# draft
query_no_tags_among = Nenhuma etiqueta entre estes ficheiros

# draft
query_not_a_lens = uma lente é o que se sabe dos ficheiros: `{ $facet }` é de uma pesquisa (o que contêm, quando uma imagem foi tirada, os nomes)

# draft
query_not_tagged_instead = Sem etiqueta, em vez disso

# draft
query_nothing_found_detail = Nenhum ficheiro corresponde a { $text } aqui. Verifique a ortografia ou pesquise numa pasta acima.

# draft
query_nothing_opens = nada abre { $place }: uma pasta escreve-se com o seu caminho completo

# draft
query_nothing_to_save = o painel não mostra nada para guardar

# draft
query_page_tags_unread = Nada do que lê etiquetas guardadas em arquivos está ativado. Ative TagSpaces, e Banda desenhada ou Arquivos, em Definições › Plugins, e deixe o TagSpaces ser lido em Definições › Etiquetas e anotações.

# draft
query_page_without_tag = { $key } espera uma etiqueta que a página tem; { $none } deixa de fora os arquivos com uma página assim etiquetada

# draft
query_place_needs_filter = um local guardado precisa de um filtro

# draft
query_place_not_saved = Isto não está guardado

# draft
query_place_removed = Removeu { $name } dos Guardados

# draft
query_place_renamed = Mudou o nome de { $name } para { $new }

# draft
query_place_saved = Guardou { $name }

# draft
query_place_saved_already = Isto já está guardado como { $name }

# draft
query_plocate_database = a base de dados do plocate

# draft
query_plugin_description = Pesquisar como um local: consultas por nome, tamanho, data, etiqueta, MIME e conteúdo; pesquisas guardadas na barra lateral

# draft
query_reading_archives = { $at ->
        [first] Arquivos
       *[after] arquivos
    }

# draft
query_reading_empty = { $of ->
        [extension] {" "}que estão vazios
        [folder] {" "}que estão vazias
        [image] {" "}que estão vazias
        [video] {" "}que estão vazios
        [pictures] {" "}que estão vazios
        [audio] {" "}que estão vazios
        [document] {" "}que estão vazios
        [spreadsheet] {" "}que estão vazias
        [presentation] {" "}que estão vazias
        [text] {" "}que estão vazios
        [archive] {" "}que estão vazios
        [font] {" "}que estão vazios
        [program] {" "}que estão vazios
        [several] {" "}que estão vazios
       *[file] {" "}que estão vazios
    }

# draft
query_reading_files = Ficheiros

# draft
query_reading_fonts = { $at ->
        [first] Tipos de letra
       *[after] tipos de letra
    }

# draft
query_reading_modified = { $of ->
        [extension] {" "}modificados { $when }
        [folder] {" "}modificadas { $when }
        [image] {" "}modificadas { $when }
        [video] {" "}modificados { $when }
        [pictures] {" "}modificados { $when }
        [audio] {" "}modificados { $when }
        [document] {" "}modificados { $when }
        [spreadsheet] {" "}modificadas { $when }
        [presentation] {" "}modificadas { $when }
        [text] {" "}modificados { $when }
        [archive] {" "}modificados { $when }
        [font] {" "}modificados { $when }
        [program] {" "}modificados { $when }
        [several] {" "}modificados { $when }
       *[file] {" "}modificados { $when }
    }

# draft
query_reading_named = { $of ->
        [extension] {" "}chamados { $names }
        [folder] {" "}chamadas { $names }
        [image] {" "}chamadas { $names }
        [video] {" "}chamados { $names }
        [pictures] {" "}chamados { $names }
        [audio] {" "}chamados { $names }
        [document] {" "}chamados { $names }
        [spreadsheet] {" "}chamadas { $names }
        [presentation] {" "}chamadas { $names }
        [text] {" "}chamados { $names }
        [archive] {" "}chamados { $names }
        [font] {" "}chamados { $names }
        [program] {" "}chamados { $names }
        [several] {" "}chamados { $names }
       *[file] {" "}chamados { $names }
    }

# draft
query_reading_spreadsheets = { $at ->
        [first] Folhas de cálculo
       *[after] folhas de cálculo
    }

# draft
query_reading_tagged = { $of ->
        [extension] {" "}etiquetados
        [folder] {" "}etiquetadas
        [image] {" "}etiquetadas
        [video] {" "}etiquetados
        [pictures] {" "}etiquetados
        [audio] {" "}etiquetados
        [document] {" "}etiquetados
        [spreadsheet] {" "}etiquetadas
        [presentation] {" "}etiquetadas
        [text] {" "}etiquetados
        [archive] {" "}etiquetados
        [font] {" "}etiquetados
        [program] {" "}etiquetados
        [several] {" "}etiquetados
       *[file] {" "}etiquetados
    } { $count ->
        [one] { $tags }
       *[other] { $tags }
    }

# draft
query_reading_taken = { $of ->
        [extension] {" "}capturados { $when }
        [folder] {" "}capturadas { $when }
        [image] {" "}capturadas { $when }
        [video] {" "}capturados { $when }
        [pictures] {" "}capturados { $when }
        [audio] {" "}capturados { $when }
        [document] {" "}capturados { $when }
        [spreadsheet] {" "}capturadas { $when }
        [presentation] {" "}capturadas { $when }
        [text] {" "}capturados { $when }
        [archive] {" "}capturados { $when }
        [font] {" "}capturados { $when }
        [program] {" "}capturados { $when }
        [several] {" "}capturados { $when }
       *[file] {" "}capturados { $when }
    }

# draft
query_ref_content = Ficheiros que contêm estas palavras

# draft
query_ref_content_regex = Ficheiros que contêm aquilo a que um padrão corresponde

# draft
query_ref_question = ? um carácter

# draft
query_ref_rating = Pelo menos (> < >= <=); rating:0 encontra ficheiros sem avaliação

# draft
query_reference_description = O que o texto de uma pesquisa aceita (ADR-137): os seus termos e opções com o que cada um significa e exemplos, como os termos se juntam, valores, os caracteres universais dos nomes e o que `content:` lê, sinais de regex incluídos; cada item como escrito, o que diz e o que escolhê-lo escreve

# draft
query_refine_description = Mudar uma faceta da pesquisa do painel (ou começar uma na sua pasta, com a sua lente acrescentada) e mostrar o resultado: uma mudança só da sua lente no lugar dela, qualquer outra como um passo que Voltar desfaz; tirado o seu último termo, o painel mostra o local que ela pesquisou

# draft
query_remember_setting_description = O campo de endereço oferece as pesquisas executadas a partir dele ultimamente, guardadas na cache; desligado, são esquecidas.

# draft
query_rename = Mudar o nome da pesquisa guardada

# draft
query_rename_accept = Mudar o nome

# draft
query_rename_description = Mudar o nome que uma pesquisa guardada mostra na barra lateral

# draft
query_rename_place_title = Mudar o nome

# draft
query_rename_search_title = Mudar o nome da pesquisa guardada

# draft
query_requirement_plocate = Pesquisas de nomes instantâneas em discos inteiros (senão é usado um varrimento das pastas)

# draft
query_root_not_path = `root` tem de ser um caminho

# draft
query_save = Guardar pesquisa

# draft
query_save_description = Guardar uma pesquisa nos Guardados da barra lateral, ou com `at` um local e o que o filtra lá, mostrado assim quando aberto (ADR-109); o que o painel mostra quando `expr` é omitido

# draft
query_saved_not_changed = As pesquisas guardadas não foram mudadas: { $error }

# draft
query_saved_not_written = as pesquisas guardadas não foram gravadas

# draft
query_saved_setting = Pesquisas guardadas mostradas na barra lateral, por ordem: { $shape }

# draft
query_saved_unreadable = as pesquisas guardadas no ficheiro de definições não se conseguem ler; nada foi gravado

# draft
query_search_changed = Mudou a pesquisa guardada { $name }

# draft
query_search_description = Pesquisar, mostrado no painel, com a lente do painel acrescentada a menos que `as_is` (ADR-107: os termos de um filtro ou de uma pesquisa que a listagem consegue decidir, mantidos enquanto o painel vai a outros lugares até serem tirados; depois `entries` lista o que encontrou; uma pesquisa que o painel já mostra fica como está, `refresh` lista-a de novo): as palavras correspondem a nomes; `name:`, `ext:pdf,md`, `kind:image,video` (document, text, audio, archive…), `type:dir`, `tag:x`, `content:palavras` ou `content:/regex/`, `page:#x` (os arquivos com uma página assim etiquetada), `comment:`, `size>10M`, `modified<7d` (também `today`, `this-week`, `2026-05`; `created`, `accessed`, e `taken` para o relógio da câmara de uma imagem), `rating>=4`, `near:lat,lon~5km`; `OR`, `NOT` ou `-`, parênteses; `hidden:yes` procura em pastas ocultas, `excluded:yes` nas pastas que as pesquisas deixam de fora (Definições › Exclusões: `node_modules`, caches; nunca uma pasta do lixo nem uma pasta de rede), `depth:2` limita-a. `root` (ou `in:`) é onde procura

# draft
query_search_moved = Moveu a pesquisa guardada { $name }

# draft
query_search_not_saved = Esta pesquisa não está guardada

# draft
query_search_removed = Removeu a pesquisa guardada { $name }

# draft
query_search_renamed = Mudou o nome da pesquisa guardada { $name } para { $new }

# draft
query_search_saved = Guardou a pesquisa { $name }

# draft
query_search_saved_already = Esta pesquisa já está guardada como { $name }

# draft
query_search_taken = esta pesquisa já está guardada como { $name }

# draft
query_similar_description = Pesquisar ficheiros como o selecionado: da mesma categoria, modificados no mesmo dia, de um tamanho semelhante, que partilham uma etiqueta, ou os mais próximos no sentido (um índice semântico classifica-os), na pasta pesquisada ou mostrada

# draft
query_similar_one = selecione um ficheiro para encontrar outros como ele

# draft
query_size_placeholder = Um tamanho ou um intervalo: >10{ $m }, 1{ $m }..5{ $m }, <500{ $k }

# draft
query_tag_choices_description = O seletor do chip Etiqueta: as etiquetas dos ficheiros do painel, lidas deles, cada uma refinando a pesquisa (ou o que `refines` nomeia: o `narrowing` ou o `filter` da pasta)

# draft
query_tag_files = { $count ->
        [one] { $count } ficheiro
       *[other] { $count } ficheiros
    }

# draft
query_tagged_instead = Etiquetados, em vez disso

# draft
query_text_in_file = Texto no ficheiro…

# draft
query_tokens_description = { $shape }: os pedaços do texto de uma pesquisa como o analisador os lê (palavra, chave, valor, opção, operador, ou um erro com a mensagem do analisador), intervalos de bytes; um termo ainda a ser escrito em `caret` ainda não é um erro

# draft
query_unkeep_place = Remover dos Guardados

# draft
query_unkeep_search = Remover pesquisa guardada

# draft
query_value_file = Ficheiro

# draft
query_value_symlink = Ligação

# draft
query_waits_contents = o que os ficheiros contêm

# draft
query_waits_meaning = do que tratam os ficheiros

# draft
query_waits_pages = as etiquetas das páginas nos arquivos

# draft
query_when_placeholder = Uma data, um intervalo ou um período: 2026-05, 2026-01-01..2026-03-31, <30d

# draft
query_where_excluded_files = Ficheiros e pastas excluídos

# draft
query_where_hidden = ficheiros ocultos

# draft
query_where_hidden_excluded = ficheiros ocultos, excluídas

# draft
query_where_hidden_files = Ficheiros ocultos

# draft
query_where_subfolders = Esta pasta e as suas subpastas

# draft
query_which_saved = que pesquisa guardada? Passe o seu `expr` ou o seu `name`

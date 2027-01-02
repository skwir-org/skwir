# Catálogo de português (Brasil) de query, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
query_about_inside = { $key } não pode ser negado nem unido com OR

# draft
query_about_not_within_place = { $key } pesquisa em pastas, não em { $place }

# draft
query_about_once = { $key } só pode aparecer uma vez

# draft
query_about_with_like = { $about } e { $like } não podem aparecer juntos

# draft
query_accept_filter = Filtrar

# draft
query_accept_search = Pesquisar

# draft
query_another_tag = Outra etiqueta…

# draft
query_app_ended = o aplicativo terminou

# draft
query_ask_tag_placeholder = Uma etiqueta

# draft
query_bad_glob = glob { $key } inválido `{ $glob }`: { $error }

# draft
query_bad_regex = regex inválida `{ $regex }`: { $error }

# draft
query_bad_size = tamanho inválido `{ $value }`

# draft
query_bad_time = data ou duração inválida `{ $value }` (tente 2026-05-01, this-week ou 7d)

# draft
query_below = Esta pasta e suas subpastas

# draft
query_below_description = Pesquisar na pasta do painel e em suas subpastas pelo que a filtra: sua lente e as palavras digitadas sobre ela

# draft
query_chip_accessed = Último acesso

# draft
query_chip_contains = Contém

# draft
query_chip_created = Criado

# draft
query_chip_in = Dentro { GENDER($place) ->
        [masculine] { FORM($place, case: "de") }
        [feminine] { FORM($place, case: "de") }
       *[other] de { $place }
    }

# draft
query_chip_kind = Categoria

# draft
query_chip_kinds = { $kinds }

# draft
query_chip_modified = Modificado

# draft
query_chip_name = Nome

# draft
query_chip_not_tag = Sem etiqueta

# draft
query_chip_size = Tamanho

# draft
query_chip_subfolders = E subpastas

# draft
query_chip_tag = Etiqueta

# draft
query_chip_taken = Capturado

# draft
query_chip_when = { $when }

# draft
query_chip_when_days = { $first } → { $last }

# draft
query_complete = Completar uma pesquisa

# draft
query_complete_description = { $shape }: o que o termo que termina em `caret` (bytes; o fim quando omitido) pode continuar, o `text` de cada item escrito no lugar de `range`: as chaves que uma palavra inicia, os valores de uma chave (categorias, as etiquetas dos arquivos do painel e depois as outras do usuário, no máximo 200 delas, `more` contando as deixadas de fora, períodos, tamanhos, estrelas); `typing` quando esse termo ainda está incompleto

# draft
query_contains_placeholder = Texto que os arquivos contêm

# draft
query_contents_index = o índice de conteúdos

# draft
query_custom = Personalizado…

# draft
query_depth_below = Esta pasta e suas subpastas

# draft
query_depth_chip = Só esta pasta

# draft
query_depth_here = Só esta pasta

# draft
query_describe = Descrever pesquisa

# draft
query_describe_description = Os chips da pesquisa, como o campo de endereço os desenha para um painel que mostra uma pesquisa: cada faceta (palavras, categoria, modificado, capturado, tamanho, etiqueta, conteúdo, onde; criado e último acesso depois de definidos) com seu valor e a invocação que cada uma de suas escolhas roda, e então as partes que nenhuma faceta contém

# draft
query_describe_filter = Descrever filtro

# draft
query_describe_filter_description = { $shape }: o que filtra o painel (sua lente e as palavras digitadas sobre ela, ADR-107) como os chips de uma pesquisa (`query.describe`), cada escolha o mudando (`query.filter`): a profundidade com que olha (de uma pasta: só esta pasta, ou suas subpastas pesquisadas, `query.below`), e então cada faceta, definida e não

# draft
query_edit = Editar pesquisa salva

# draft
query_edit_accept = Salvar

# draft
query_edit_description = Mudar o que uma pesquisa salva procura, ou o que filtra um local salvo; seu nome e seu lugar na barra lateral ficam

# draft
query_edit_filter_menu = Editar filtro…

# draft
query_edit_filter_title = Editar filtro

# draft
query_edit_search_menu = Editar pesquisa…

# draft
query_edit_search_placeholder = { $example }  ({ $key } escolhe a raiz)

# draft
query_edit_search_title = Editar pesquisa salva

# draft
query_empty_regex = { $key } regex vazia

# draft
query_error = pesquisa: { $error }

# draft
query_everything = Tudo

# draft
query_expected_bool = esperado { $yes } ou { $no }, veio `{ $value }`

# draft
query_expected_comparison = esperada uma comparação depois de `{ $text }`

# draft
query_expected_term = esperado um termo

# draft
query_expects_distance = { $key } espera uma distância como 5km ou 500m, veio `{ $value }`

# draft
query_expects_edges = { $key } espera as bordas sul, oeste, norte e leste, como 9.9,19.9,10.2,20.3, veio `{ $value }`

# draft
query_expects_either = { $key } espera { $one } ou { $other }, veio `{ $value }`

# draft
query_expects_extension = { $key } espera ao menos uma extensão

# draft
query_expects_folder = { $key } espera uma pasta

# draft
query_expects_kind = { $key } espera { $kinds }, veio `{ $value }`

# draft
query_expects_kinds = { $key } espera { $kinds }

# draft
query_expects_number = { $key } espera um número, veio `{ $value }`

# draft
query_expects_point = { $key } espera uma latitude e uma longitude, como 45.1,6.2, veio `{ $value }`

# draft
query_expects_stars = { $key } espera estrelas de 0 a 5 (metades permitidas), veio `{ $value }`

# draft
query_expects_type = { $key } espera { $file }, { $dir } ou { $link }, veio `{ $value }`

# draft
query_expects_value = { $key } espera um valor

# draft
query_field_among = entre os arquivos { GENDER($place) ->
        [masculine] { FORM($place, case: "de") }
        [feminine] { FORM($place, case: "de") }
       *[other] de { $place }
    }

# draft
query_field_close_quote = Feche as aspas para pesquisar

# draft
query_field_home = em todo o Início

# draft
query_field_in_folders = { GENDER($place) ->
        [masculine] { FORM($place, case: "em") }
        [feminine] { FORM($place, case: "em") }
       *[other] em { $place }
    } e em suas pastas

# draft
query_field_more_tags = { $count ->
        [one] mais { $count } etiqueta
       *[other] mais { $count } etiquetas
    }

# draft
query_field_narrow_tags = Digite mais do nome para estreitá-las

# draft
query_field_recent_in = { GENDER($place) ->
        [masculine] { FORM($place, case: "em") }
        [feminine] { FORM($place, case: "em") }
       *[other] em { $place }
    }

# draft
query_field_saved_in = { $filter } { GENDER($place) ->
        [masculine] { FORM($place, case: "em") }
        [feminine] { FORM($place, case: "em") }
       *[other] em { $place }
    }

# draft
query_field_search = Pesquisar { $search }

# draft
query_field_search_contents = Conteúdo

# draft
query_field_search_disk = Disco inteiro

# draft
query_field_search_for = Pesquisar por { $words }

# draft
query_field_search_names = Nomes

# draft
query_field_type_value = Digite um valor para pesquisar

# draft
query_field_whole_disk = no disco inteiro

# draft
query_field_within = entre todos os arquivos dentro { GENDER($place) ->
        [masculine] { FORM($place, case: "de") }
        [feminine] { FORM($place, case: "de") }
       *[other] de { $place }
    }

# draft
query_filter = Filtrar pasta

# draft
query_filter_description = Mudar uma faceta do que filtra o painel (as palavras digitadas sobre ele no campo de endereço, sua lente), como `query.refine` muda a de uma pesquisa; o local continua mostrado

# draft
query_filter_tags = Filtrar etiquetas

# draft
query_filter_taken = este filtro já está salvo como { $name }

# draft
query_forget = Remover pesquisa salva

# draft
query_forget_description = Tirar uma pesquisa salva da barra lateral, nomeada pela sua pesquisa (um local salvo pelo seu filtro e `at`) ou pelo seu nome

# draft
query_forget_recent = Esquecer uma pesquisa recente

# draft
query_forget_recent_description = Tirar uma pesquisa das que o campo de endereço oferece como rodadas ultimamente

# draft
query_group_100_to_1 = 100 { $unit } a 1 { $next }

# draft
query_group_12_to_24_mp = 12 a 24 MP

# draft
query_group_1_to_100 = 1 a 100 { $unit }

# draft
query_group_1_to_4_mp = 1 a 4 MP

# draft
query_group_1_to_5_minutes = 1 a 5 minutos

# draft
query_group_20_minutes_to_1_hour = 20 minutos a 1 hora

# draft
query_group_4_to_12_mp = 4 a 12 MP

# draft
query_group_5_to_20_minutes = 5 a 20 minutos

# draft
query_group_digits = 0–9

# draft
query_group_earlier_this_month = Antes neste mês

# draft
query_group_earlier_this_week = Antes nesta semana

# draft
query_group_earlier_this_year = Antes neste ano

# draft
query_group_empty = Vazios

# draft
query_group_folders = Pastas

# draft
query_group_future = No futuro

# draft
query_group_last_month = Mês passado

# draft
query_group_last_week = Semana passada

# draft
query_group_matched_further = Mais adiante

# draft
query_group_matched_start = No início

# draft
query_group_no_date = Sem data

# draft
query_group_no_dimensions = Sem dimensões

# draft
query_group_no_duration = Sem duração

# draft
query_group_no_extension = Sem extensão

# draft
query_group_no_folder = Sem pasta

# draft
query_group_no_owner = Sem dono

# draft
query_group_no_tags = Sem etiquetas

# draft
query_group_not_matched = Sem posição anotada

# draft
query_group_not_ranked = Não classificados

# draft
query_group_other_kind = Outros

# draft
query_group_other_letters = Outras letras

# draft
query_group_other_names = Outros

# draft
query_group_over_1 = Acima de 1 { $unit }

# draft
query_group_over_1_hour = Acima de 1 hora

# draft
query_group_over_24_mp = Acima de 24 MP

# draft
query_group_ranked = Classificados por relevância

# draft
query_group_state_unknown = Desconhecido

# draft
query_group_strokes = { $strokes ->
        [one] { $strokes } traço
       *[other] { $strokes } traços
    }

# draft
query_group_today = Hoje

# draft
query_group_unchanged = Inalterados

# draft
query_group_under_100 = Abaixo de 100 { $unit }

# draft
query_group_under_1_minute = Abaixo de 1 minuto

# draft
query_group_under_1_mp = Abaixo de 1 MP

# draft
query_group_unknown_type = Tipo desconhecido

# draft
query_group_unrated = Não avaliados

# draft
query_group_yesterday = Ontem

# draft
query_here = Só esta pasta

# draft
query_here_description = Mostrar a pesquisa do painel como a pasta em que ela olha, filtrada por suas palavras, quando só a pasta consegue dizê-las; senão pesquisar só essa pasta. Uma pasta fica como está

# draft
query_home = Início
    .gender = masculine
    .definite = o Início
    .de = do Início
    .em = no Início

# draft
query_interpret = Ler palavras como uma pesquisa

# draft
query_interpret_description = { $shape } ou null: palavras simples lidas como termos por regras (períodos e anos, categorias, extensões, tamanhos, as etiquetas do painel), o resto mantido como nomes; nunca aplicado por si

# draft
query_keep_place = Salvar com este filtro

# draft
query_keep_search = Salvar esta pesquisa

# draft
query_key_accessed = Último acesso

# draft
query_key_case = Maiúsculas e minúsculas distinguidas, ou não

# draft
query_key_comment = Com um comentário que contém

# draft
query_key_comment_example = palavras no comentário de um arquivo

# draft
query_key_content = Contendo texto

# draft
query_key_content_example = "palavras" ou /regex/

# draft
query_key_created = Criado

# draft
query_key_depth = Até que profundidade olhar

# draft
query_key_depth_example = quantas pastas abaixo ele olha: 2

# draft
query_key_excluded = Pastas excluídas também

# draft
query_key_excluded_example = o que suas exclusões deixam de fora também: { $yes }, { $no }

# draft
query_key_ext = Com uma extensão

# draft
query_key_hidden = Arquivos ocultos também, ou nunca

# draft
query_key_in = Onde olhar

# draft
query_key_in_example = uma pasta, "~/Meus arquivos"

# draft
query_key_inside = Feito dentro de uma caixa

# draft
query_key_inside_example = sul,oeste,norte,leste

# draft
query_key_kind = De uma categoria

# draft
query_key_mime = De um tipo

# draft
query_key_modified = Modificado

# draft
query_key_name = Chamado

# draft
query_key_near = Feito perto de um ponto

# draft
query_key_page = Um arquivo compactado com uma página etiquetada

# draft
query_key_rating = Avaliado

# draft
query_key_size = De um tamanho

# draft
query_key_tag = Com uma etiqueta

# draft
query_key_tag_example = uma etiqueta, ou * para qualquer; #etiqueta também

# draft
query_key_taken = Capturado, imagens e vídeos

# draft
query_key_taken_example = 2023, last-year, pelo relógio da câmera

# draft
query_key_type = Arquivos, pastas ou links

# draft
query_like_no_file = { $key } não indica nenhum arquivo em { $path }

# draft
query_like_not_utf8 = não é possível pesquisar arquivos como { $path }: o caminho dele não é UTF-8

# draft
query_list = Listar pesquisas salvas

# draft
query_list_description = Devolver as pesquisas salvas, na ordem da barra lateral

# draft
query_location = Local da pesquisa

# draft
query_location_description = { $shape }: a pesquisa pelo valor de uma faceta (`tag` `trabalho`, ou `tag` sozinha para qualquer etiqueta) a partir de `root` ou da pasta pessoal, para quem mostra ou roda uma pesquisa sem escrever sua sintaxe

# draft
query_matches_nothing = { $term } não corresponde a nada

# draft
query_meaning_index = o índice semântico

# draft
query_missing_paren = falta `)`

# draft
query_move = Mover pesquisa salva

# draft
query_move_description = Pôr uma pesquisa salva antes de outra na barra lateral, ou por último

# draft
query_name_change = Mudar…

# draft
query_name_contains = O nome contém

# draft
query_name_contains_menu = O nome contém…

# draft
query_name_placeholder = Palavras ou padrões: fatura *.pdf

# draft
query_named_in = { $what } { GENDER($place) ->
        [masculine] { FORM($place, case: "em") }
        [feminine] { FORM($place, case: "em") }
       *[other] em { $place }
    }

# draft
query_narrow = Mudar a lente

# draft
query_narrow_description = Mudar uma faceta da lente do painel (ADR-107: o que de seu filtro ou de sua pesquisa a listagem consegue decidir, seus arquivos de uma categoria, de um ano, com ou sem uma etiqueta), mantida enquanto o painel mostra outros locais até ser tirada: a de uma pesquisa no lugar dela, o filtro de qualquer outra coisa; sem `facet`, tirar a lente

# draft
query_needs_value = `{ $facet }` precisa de um valor

# draft
query_no_facet = nenhuma faceta `{ $facet }`

# draft
query_no_kind = nenhuma categoria `{ $kind }`

# draft
query_no_meaning_index = nenhum índice semântico cobre { $path }

# draft
query_no_pane = não existe esse painel

# draft
query_no_pane_numbered = nenhum painel { $pane }

# draft
query_no_part = nenhuma parte `{ $part }`

# draft
query_no_saved_named = nenhuma pesquisa salva chamada { $name }

# draft
query_no_search_no_filter = o painel não mostra nem uma pesquisa nem um filtro

# draft
query_no_search_no_folder = o painel não mostra nenhuma pesquisa e nenhuma pasta

# draft
query_no_tags_among = Nenhuma etiqueta entre estes arquivos

# draft
query_not_a_lens = uma lente é o que se sabe dos arquivos: `{ $facet }` é de uma pesquisa (o que eles contêm, quando uma imagem foi tirada, os nomes)

# draft
query_not_a_place = { $key } `{ $value }` não é um lugar

# draft
query_not_allowed = { $key } não é permitido aqui

# draft
query_not_on_earth = { $key } uma distância de `{ $value }` não é uma na Terra

# draft
query_not_one_condition = `{ $term }` não é uma condição só

# draft
query_not_tagged_instead = Sem etiqueta então

# draft
query_not_within_search = uma pesquisa não pode olhar dentro de outra pesquisa

# draft
query_nothing_found = Nada encontrado

# draft
query_nothing_found_detail = Nenhum arquivo corresponde a { $text } aqui. Verifique a grafia ou pesquise uma pasta acima.

# draft
query_nothing_opens = nada abre { $place }: uma pasta é escrita como seu caminho inteiro

# draft
query_nothing_to_save = o painel não mostra nada para salvar

# draft
query_only_folders_below = o painel não mostra nenhuma pasta: só as subpastas de uma pasta podem ser pesquisadas

# draft
query_only_in_bytes = só { $key } aceita bytes que não são UTF-8 (\xNN)

# draft
query_page_expects_tags = { $key } espera etiquetas: { $one }, ou { $group } para uma página com as duas

# draft
query_page_tags_unread = Nada que leia etiquetas guardadas em arquivos compactados está ativado. Ative TagSpaces, e Quadrinhos ou Arquivos compactados, em Configurações › Plugins, e deixe o TagSpaces ser lido em Configurações › Etiquetas e anotações.

# draft
query_page_without_tag = { $key } espera uma etiqueta que a página tem; { $none } deixa de fora os arquivos compactados com uma página assim etiquetada

# draft
query_period_last_month = Mês passado

# draft
query_period_last_week = Semana passada

# draft
query_period_last_year = Ano passado

# draft
query_period_older = Mais de um ano atrás

# draft
query_period_this_month = Este mês

# draft
query_period_this_week = Esta semana

# draft
query_period_this_year = Este ano

# draft
query_period_today = Hoje

# draft
query_period_yesterday = Ontem

# draft
query_place_changed = Mudou o filtro de { $name }

# draft
query_place_moved = Moveu { $name }

# draft
query_place_named = { $place } · { $filter }

# draft
query_place_needs_filter = um local salvo precisa de um filtro

# draft
query_place_not_below = um local é pesquisado como ele lista, nunca abaixo dele

# draft
query_place_not_saved = Isto não está salvo

# draft
query_place_removed = Removeu { $name } dos Salvos

# draft
query_place_renamed = Renomeou { $name } para { $new }

# draft
query_place_saved = Salvou { $name }

# draft
query_place_saved_already = Isto já está salvo como { $name }

# draft
query_plocate_database = o banco de dados do plocate

# draft
query_plugin_description = Pesquisar como um local: consultas por nome, tamanho, data, etiqueta, MIME e conteúdo; pesquisas salvas na barra lateral

# draft
query_plugin_title = Pesquisa

# draft
query_rating_five = Cinco estrelas

# draft
query_rating_none = Não avaliados

# draft
query_rating_one = Uma estrela ou mais

# draft
query_rating_three = Três estrelas ou mais

# draft
query_reading = { $subject }{ $named }{ $tagged }{ $year }{ $period }{ $size }

# draft
query_reading_archives = { $at ->
        [first] Arquivos compactados
       *[after] arquivos compactados
    }

# draft
query_reading_audio = { $at ->
        [first] Música e áudio
       *[after] música e áudio
    }

# draft
query_reading_documents = { $at ->
        [first] Documentos
       *[after] documentos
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
        [font] {" "}que estão vazias
        [program] {" "}que estão vazios
        [several] {" "}que estão vazios
       *[file] {" "}que estão vazios
    }

# draft
query_reading_extension = { $ext }s

# draft
query_reading_files = Arquivos

# draft
query_reading_folders = { $at ->
        [first] Pastas
       *[after] pastas
    }

# draft
query_reading_fonts = { $at ->
        [first] Fontes
       *[after] fontes
    }

# draft
query_reading_images = { $at ->
        [first] Imagens
       *[after] imagens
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
        [font] {" "}modificadas { $when }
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
        [font] {" "}chamadas { $names }
        [program] {" "}chamados { $names }
        [several] {" "}chamados { $names }
       *[file] {" "}chamados { $names }
    }

# draft
query_reading_over_1 = {" "}acima de 1 { $unit }

# draft
query_reading_over_100 = {" "}acima de 100 { $unit }

# draft
query_reading_presentations = { $at ->
        [first] Apresentações
       *[after] apresentações
    }

# draft
query_reading_programs = { $at ->
        [first] Programas
       *[after] programas
    }

# draft
query_reading_spreadsheets = { $at ->
        [first] Planilhas
       *[after] planilhas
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
        [font] {" "}etiquetadas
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
        [font] {" "}capturadas { $when }
        [program] {" "}capturados { $when }
        [several] {" "}capturados { $when }
       *[file] {" "}capturados { $when }
    }

# draft
query_reading_text = { $at ->
        [first] Texto e código
       *[after] texto e código
    }

# draft
query_reading_under_100 = {" "}abaixo de 100 { $unit }

# draft
query_reading_videos = { $at ->
        [first] Vídeos
       *[after] vídeos
    }

# draft
query_reading_when_last_month = mês passado

# draft
query_reading_when_last_week = semana passada

# draft
query_reading_when_last_year = ano passado

# draft
query_reading_when_older = mais de um ano atrás

# draft
query_reading_when_this_month = neste mês

# draft
query_reading_when_this_week = nesta semana

# draft
query_reading_when_this_year = neste ano

# draft
query_reading_when_today = hoje

# draft
query_reading_when_year = em { $year }

# draft
query_reading_when_yesterday = ontem

# draft
query_ref_brackets = […] um destes

# draft
query_ref_content = Arquivos que contêm estas palavras

# draft
query_ref_content_regex = Arquivos que contêm o que um padrão corresponde

# draft
query_ref_contents = Conteúdo

# draft
query_ref_date = Um ano, um mês ou um dia: 2026, 2026-05-14

# draft
query_ref_date_range = Do início do primeiro ao fim do segundo

# draft
query_ref_duration = Nos últimos 7 dias: { $m } minutos, { $h } horas, { $d } dias, { $w } semanas, { $mo } meses, { $y } anos

# draft
query_ref_flags = { $i }: maiúsculas ou não; { $c }: maiúsculas e minúsculas distinguidas

# draft
query_ref_key = { $means }: { $example }

# draft
query_ref_line = ^ e $ são o início e o fim de uma linha.

# draft
query_ref_minus = Não isto: -rascunho, -#etiqueta, -kind:image

# draft
query_ref_names = Nomes

# draft
query_ref_not = Não: NOT a, também escrito -a

# draft
query_ref_older = Há mais tempo que um ano

# draft
query_ref_options = Onde e como ele olha

# draft
query_ref_or = Ou: a OR b

# draft
query_ref_parens = Juntos: (a OR b) c

# draft
query_ref_period = Um período: { $periods }

# draft
query_ref_question = ? um caractere

# draft
query_ref_quotes = Como escrito: "duas palavras", "OR", "#3"

# draft
query_ref_rating = Ao menos (> < >= <=); rating:0 encontra arquivos sem avaliação

# draft
query_ref_size = Mais de 10 { $mb }. Cada um de { $decimal } vale 1000 vezes o anterior; cada um de { $binary } vale 1024 vezes, e também cada um de { $alone } escrito sozinho.

# draft
query_ref_size_range = De um tamanho ao outro, ambos incluídos

# draft
query_ref_slash = Uma barra em si: uma sozinha termina o padrão

# draft
query_ref_star = * quaisquer caracteres

# draft
query_ref_terms = Termos

# draft
query_ref_title = Pesquisa

# draft
query_ref_together = Juntos (lado a lado: ambos)

# draft
query_ref_values = Valores

# draft
query_ref_word = Nomes que o contêm, com maiúsculas ou não

# draft
query_reference = Dizer o que uma pesquisa aceita

# draft
query_reference_description = O que o texto de uma pesquisa aceita (ADR-137): seus termos e opções com o que cada um significa e exemplos, como os termos se juntam, valores, curingas de nomes e o que `content:` lê, sinais de regex incluídos; cada item como escrito, o que ele diz e o que escolhê-lo escreve

# draft
query_refine = Refinar pesquisa

# draft
query_refine_description = Mudar uma faceta da pesquisa do painel (ou começar uma em sua pasta, sua lente acrescentada) e mostrar o resultado: uma mudança só de sua lente no lugar dela, qualquer outra como um passo que Desfazer desfaz; tirado seu último termo, o painel mostra o local que ela pesquisou

# draft
query_remember_setting = Lembrar pesquisas recentes

# draft
query_remember_setting_description = O campo de endereço oferece as pesquisas rodadas dele ultimamente, guardadas no cache; desligado, elas são esquecidas.

# draft
query_remove_part = Remover

# draft
query_rename = Renomear pesquisa salva

# draft
query_rename_accept = Renomear

# draft
query_rename_description = Mudar o nome que uma pesquisa salva mostra na barra lateral

# draft
query_rename_place_placeholder = Nome (vazio: feito a partir do filtro)

# draft
query_rename_place_title = Renomear

# draft
query_rename_search_placeholder = Nome (vazio: feito a partir da pesquisa)

# draft
query_rename_search_title = Renomear pesquisa salva

# draft
query_requirement_plocate = Pesquisas de nomes instantâneas em discos inteiros (senão é usada uma varredura de pastas)

# draft
query_root_not_absolute = a raiz da pesquisa { $path } não é um caminho absoluto

# draft
query_root_not_folder = a raiz da pesquisa { $path } não é uma pasta: { $error }

# draft
query_root_not_path = `root` precisa ser um caminho

# draft
query_save = Salvar pesquisa

# draft
query_save_description = Guardar uma pesquisa nos Salvos da barra lateral, ou com `at` um local e o que o filtra lá, mostrado assim quando aberto (ADR-109); o que o painel mostra quando `expr` é omitido

# draft
query_saved_not_changed = As pesquisas salvas não foram mudadas: { $error }

# draft
query_saved_not_written = as pesquisas salvas não foram gravadas

# draft
query_saved_setting = Pesquisas salvas mostradas na barra lateral, em ordem: { $shape }

# draft
query_saved_unreadable = as pesquisas salvas no arquivo de configurações não são lidas; nada foi gravado

# draft
query_search = Pesquisar

# draft
query_search_changed = Mudou a pesquisa salva { $name }

# draft
query_search_description = Pesquisar, mostrado no painel, a lente do painel acrescentada a menos que `as_is` (ADR-107: os termos de um filtro ou de uma pesquisa que a listagem consegue decidir, mantidos enquanto o painel vai a outros lugares até serem tirados; então `entries` lista o que ele encontrou; uma pesquisa que o painel já mostra fica como está, `refresh` a lista de novo): palavras correspondem a nomes; `name:`, `ext:pdf,md`, `kind:image,video` (document, text, audio, archive…), `type:dir`, `tag:x`, `content:palavras` ou `content:/regex/`, `page:#x` (os arquivos compactados com uma página assim etiquetada), `comment:`, `size>10M`, `modified<7d` (também `today`, `this-week`, `2026-05`; `created`, `accessed`, e `taken` para o relógio da câmera de uma imagem), `rating>=4`, `near:lat,lon~5km`; `OR`, `NOT` ou `-`, parênteses; `hidden:yes` olha em pastas ocultas, `excluded:yes` nas pastas que as pesquisas deixam de fora (Configurações › Exclusões: `node_modules`, caches; nunca uma lixeira nem uma pasta de rede), `depth:2` a limita. `root` (ou `in:`) é onde ela olha

# draft
query_search_here = Pesquisar aqui…

# draft
query_search_moved = Moveu a pesquisa salva { $name }

# draft
query_search_not_saved = Esta pesquisa não está salva

# draft
query_search_removed = Removeu a pesquisa salva { $name }

# draft
query_search_renamed = Renomeou a pesquisa salva { $name } para { $new }

# draft
query_search_saved = Salvou a pesquisa { $name }

# draft
query_search_saved_already = Esta pesquisa já está salva como { $name }

# draft
query_search_taken = esta pesquisa já está salva como { $name }

# draft
query_similar = Encontrar semelhantes

# draft
query_similar_day = Mesmo dia

# draft
query_similar_description = Pesquisar arquivos como o selecionado: da mesma categoria, modificados no mesmo dia, de um tamanho semelhante, que compartilham uma etiqueta, ou os mais próximos no sentido (um índice semântico os classifica), na pasta pesquisada ou mostrada

# draft
query_similar_kind = Mesma categoria

# draft
query_similar_no_date = { $name } não tem data de modificação

# draft
query_similar_no_kind = { $name } não é de nenhuma categoria que o ambiente conheça

# draft
query_similar_no_size = { $name } não tem tamanho

# draft
query_similar_no_tags = { $name } não tem etiquetas

# draft
query_similar_one = selecione um arquivo para encontrar outros como ele

# draft
query_similar_size = Tamanho semelhante

# draft
query_similar_tags = Mesmas etiquetas

# draft
query_similar_unreadable = { $name } não pode ser lido

# draft
query_size_1_to_100 = 1 a 100 { $unit }

# draft
query_size_empty = Vazios

# draft
query_size_over_1 = Acima de 1 { $unit }

# draft
query_size_over_100 = Acima de 100 { $unit }

# draft
query_size_placeholder = Um tamanho ou uma faixa: >10{ $m }, 1{ $m }..5{ $m }, <500{ $k }

# draft
query_size_under_1 = Abaixo de 1 { $unit }

# draft
query_size_under_100 = Abaixo de 100 { $unit }

# draft
query_tag_all_of = Tudo em { $tag }

# draft
query_tag_choices = Etiquetas para refinar

# draft
query_tag_choices_description = O seletor do chip Etiqueta: as etiquetas dos arquivos do painel, lidas deles, cada uma refinando a pesquisa (ou o que `refines` nomeia: o `narrowing` ou o `filter` da pasta)

# draft
query_tag_files = { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    }

# draft
query_tag_section_other = Outras

# draft
query_tagged = Etiquetados

# draft
query_tagged_instead = Etiquetados então

# draft
query_tagged_menu = Etiquetados…

# draft
query_term_contains = Contém

# draft
query_term_kind = Categoria

# draft
query_term_modified = Modificado

# draft
query_term_size = Tamanho

# draft
query_term_tag = Etiqueta

# draft
query_term_taken = Capturado

# draft
query_text_in_file = Texto no arquivo…

# draft
query_this_folder_only = Só esta pasta

# draft
query_tokens = Pedaços de uma pesquisa

# draft
query_tokens_description = { $shape }: os pedaços do texto de uma pesquisa como o analisador os lê (palavra, chave, valor, opção, operador, ou um erro com a mensagem do analisador), intervalos de bytes; um termo ainda sendo digitado em `caret` ainda não é um erro

# draft
query_unexpected_paren = `)` inesperado

# draft
query_unkeep_place = Remover dos Salvos

# draft
query_unkeep_search = Remover pesquisa salva

# draft
query_unknown_flag = { $key } sinalizador de regex desconhecido `{ $flag }` ({ $i }: maiúsculas ou não, { $c }: maiúsculas e minúsculas distinguidas; ponha entre aspas o texto que começa com /)

# draft
query_unterminated_quote = aspas não fechadas

# draft
query_value_dir = Pasta

# draft
query_value_false = Falso

# draft
query_value_file = Arquivo

# draft
query_value_insensitive = Ignora maiúsculas e minúsculas

# draft
query_value_sensitive = Diferencia maiúsculas e minúsculas

# draft
query_value_symlink = Link

# draft
query_value_true = Verdadeiro

# draft
query_waits_contents = o que os arquivos contêm

# draft
query_waits_meaning = do que tratam os arquivos

# draft
query_waits_pages = as etiquetas das páginas em arquivos compactados

# draft
query_waits_places = onde as imagens foram tiradas

# draft
query_waits_taken = quando as imagens foram tiradas

# draft
query_when_placeholder = Uma data, uma faixa ou um período: 2026-05, 2026-01-01..2026-03-31, <30d

# draft
query_where_excluded = excluídas

# draft
query_where_excluded_files = Arquivos e pastas excluídos

# draft
query_where_hidden = arquivos ocultos

# draft
query_where_hidden_excluded = arquivos ocultos, excluídas

# draft
query_where_hidden_files = Arquivos ocultos

# draft
query_where_subfolders = Esta pasta e suas subpastas

# draft
query_which_saved = qual pesquisa salva? Passe seu `expr` ou seu `name`

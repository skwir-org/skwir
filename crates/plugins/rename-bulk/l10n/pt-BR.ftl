# Catálogo de português (Brasil) de rename-bulk, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
rename_bulk_bad_date_format = formato de data inválido `{ $format }`: { $why }

# draft
rename_bulk_bad_width = largura de contador inválida `{ $width }`

# draft
rename_bulk_brace = Uma chave propriamente dita ({ $open } e { $close })

# draft
rename_bulk_cancelled = cancelado

# draft
rename_bulk_command = Renomear vários a partir de um modelo

# draft
rename_bulk_command_description = Renomear a seleção, ou os itens dados, a partir de um modelo, de uma regex e de uma regra de maiúsculas e minúsculas (plano)

# draft
rename_bulk_conflict = { $item } passaria a ser { $name }, que já existe

# draft
rename_bulk_counter = Contador

# draft
rename_bulk_counter_overflows = o contador passa do limite

# draft
rename_bulk_counter_too_wide = { $width ->
        [one] um contador de { $width } dígito é mais largo do que um nome pode ser ({ $most } no máximo)
       *[other] um contador de { $width } dígitos é mais largo do que um nome pode ser ({ $most } no máximo)
    }

# draft
rename_bulk_counts = Conta a partir de Início, mais um para cada, na ordem mostrada

# draft
rename_bulk_date_note = Dentro de { $placeholder }: %Y o ano, %m o mês, %d o dia, %H a hora, %M o minuto, %S o segundo, %B o nome do mês (%b abreviado), %A o do dia, %j o dia do ano. No fuso horário deste sistema.

# draft
rename_bulk_day = O dia dele

# draft
rename_bulk_day_and_time = O dia e a hora dele

# draft
rename_bulk_day_first = O dia dele, o dia primeiro

# draft
rename_bulk_day_without_dashes = O dia dele, sem traços

# draft
rename_bulk_dollar = Um cifrão

# draft
rename_bulk_duplicate = { $count ->
        [2] vários itens passariam a ser { $name }: { $first }, { $second }
        [3] vários itens passariam a ser { $name }: { $first }, { $second }, { $third }
       *[other] vários itens passariam a ser { $name }: { $first }, { $second }, { $third } e mais { $more }
    }

# draft
rename_bulk_empty_replacement_note = Deixado em branco, o que o padrão encontrou é retirado.

# draft
rename_bulk_extension = A extensão, sem o ponto

# draft
rename_bulk_extension_with_dot = A extensão com o ponto; nada quando não há

# draft
rename_bulk_first_group = O que o primeiro grupo continha ($2, $3…)

# draft
rename_bulk_group_before_letter = O mesmo, antes de uma letra, de um dígito ou de _

# draft
rename_bulk_group_name_note = { $written } é lido como um grupo chamado { $read }, que não contém nada: escreva { $meant }.

# draft
rename_bulk_invalid_name = { $item } passaria a ser um nome inválido { $name }: { $reason }

# draft
rename_bulk_invalid_regex = regex inválida: { $why }

# draft
rename_bulk_invalid_template = modelo inválido: { $why }

# draft
rename_bulk_menu = Renomear vários…

# draft
rename_bulk_missing_date = { $item } ainda não tem horário de modificação (necessário para { $placeholder })

# draft
rename_bulk_month_and_year = O mês e o ano dele

# draft
rename_bulk_name_without_extension = O nome sem a extensão

# draft
rename_bulk_named_group = O que o grupo chamado year continha

# draft
rename_bulk_no_location = o painel não tem local aberto

# draft
rename_bulk_no_such_pane = não existe esse painel

# draft
rename_bulk_not_read_yet = espaço reservado `{ $placeholder }` ainda não lido

# draft
rename_bulk_not_text = { $item } não é um nome feito de texto; renomeie-o sozinho

# draft
rename_bulk_nothing = nada para renomear

# draft
rename_bulk_parent = A pasta em que ele está

# draft
rename_bulk_parts_note = A regex roda primeiro: estas são as partes do nome que ela deixa. A regra de maiúsculas e minúsculas vem por último e deixa a extensão como está. Uma pasta não tem extensão.

# draft
rename_bulk_parts_of_the_name = Partes do nome

# draft
rename_bulk_plan = { $count ->
        [one] renomear { $count } item
       *[other] renomear { $count } itens
    }

# draft
rename_bulk_plugin_description = Renomear a seleção a partir de um modelo, de uma regex e de regras de maiúsculas e minúsculas

# draft
rename_bulk_plugin_title = Renomeação em massa

# draft
rename_bulk_preview = Pré-visualizar a renomeação em massa

# draft
rename_bulk_preview_description = Devolve os nomes antigos → novos que uma renomeação em massa produziria (`renames`, os primeiros `limit` quando dados; cada um com onde a regex `matched` no nome antigo e o que ela `put` no novo, em faixas de bytes), quantos são (`count`), e o nome do primeiro item (`first`), sobre o qual as referências da regex e da substituição trabalham sozinhas

# draft
rename_bulk_recipe_brackets = Tirar o que está entre colchetes

# draft
rename_bulk_recipe_jpeg = Uma extensão para imagens JPEG → { $shown }

# draft
rename_bulk_recipe_numbers = Tirar os números do começo

# draft
rename_bulk_recipe_one_space = Vários espaços para um → um espaço

# draft
rename_bulk_recipe_spaces = Espaços para sublinhados → { $shown }

# draft
rename_bulk_recipe_start = Tirar um começo (IMG_)

# draft
rename_bulk_recipe_swap = Trocar duas partes em torno de “ - ” → { $shown }

# draft
rename_bulk_recipe_underscores = Sublinhados para espaços → um espaço

# draft
rename_bulk_recipes = Receitas

# draft
rename_bulk_reference = Dizer o que um campo da renomeação em massa aceita

# draft
rename_bulk_reference_description = Devolve o que `field` (template, regex, replacement) aceita: seus espaços reservados ou sinais, cada um com o que dá para o primeiro dos itens dados ou selecionados, os demais argumentos da renomeação como dados, e receitas que preenchem a regex e sua substituição

# draft
rename_bulk_regex = Regex

# draft
rename_bulk_regex_groups_note = O que um grupo continha é $1, $2… na substituição; o que um grupo chamado year continha, { $named }.

# draft
rename_bulk_regex_note = ^ e $ são o começo e o fim do nome. Roda sobre o nome inteiro, extensão incluída, com toda ocorrência substituída; o modelo vem depois.

# draft
rename_bulk_replacement = Substituição

# draft
rename_bulk_signs = Sinais

# draft
rename_bulk_template = Modelo

# draft
rename_bulk_three_digits = O mesmo, três dígitos no mínimo

# draft
rename_bulk_two_digits = O mesmo, dois dígitos no mínimo

# draft
rename_bulk_unclosed = `{ $brace }` sem fechamento em `{ $template }`

# draft
rename_bulk_unknown_placeholder = espaço reservado desconhecido `{ $placeholder }`

# draft
rename_bulk_what_a_match_becomes = O que uma correspondência vira

# draft
rename_bulk_when_modified = Quando foi modificado

# draft
rename_bulk_whole_match = A correspondência inteira

# draft
rename_bulk_whole_name = O nome inteiro

# Catálogo de português (Portugal) de rename-bulk, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
rename_bulk_command = Mudar o nome de vários a partir de um modelo

# draft
rename_bulk_command_description = Mudar o nome da seleção, ou dos itens dados, a partir de um modelo, de uma regex e de uma regra de maiúsculas e minúsculas (plano)

# draft
rename_bulk_menu = Mudar o nome de vários…

# draft
rename_bulk_missing_date = { $item } ainda não tem hora de modificação (necessária para { $placeholder })

# draft
rename_bulk_not_text = { $item } não é um nome feito de texto; mude-lhe o nome à parte

# draft
rename_bulk_nothing = nenhum nome a mudar

# draft
rename_bulk_parent = A pasta em que está

# draft
rename_bulk_parts_note = A regex é executada primeiro: estas são as partes do nome que deixa. A regra de maiúsculas e minúsculas vem por último e deixa a extensão como está. Uma pasta não tem extensão.

# draft
rename_bulk_plan = { $count ->
        [one] mudar o nome de { $count } item
       *[other] mudar o nome de { $count } itens
    }

# draft
rename_bulk_plugin_description = Mudar o nome da seleção a partir de um modelo, de uma regex e de regras de maiúsculas e minúsculas

# draft
rename_bulk_plugin_title = Mudança de nome em massa

# draft
rename_bulk_preview = Pré-visualizar a mudança de nome em massa

# draft
rename_bulk_preview_description = Devolve os nomes antigos → novos que uma mudança de nome em massa produziria (`renames`, os primeiros `limit` quando dados; cada um com onde a regex `matched` no nome antigo e o que `put` no novo, em intervalos de bytes), quantos são (`count`), e o nome do primeiro item (`first`), sobre o qual as referências da regex e da substituição trabalham sozinhas

# draft
rename_bulk_recipe_brackets = Tirar o que está entre parênteses retos

# draft
rename_bulk_reference = Dizer o que um campo da mudança de nome em massa aceita

# draft
rename_bulk_reference_description = Devolve o que `field` (template, regex, replacement) aceita: os seus espaços reservados ou sinais, cada um com o que dá para o primeiro dos itens dados ou selecionados, os demais argumentos da mudança de nome como dados, e receitas que preenchem a regex e a sua substituição

# draft
rename_bulk_regex_note = ^ e $ são o começo e o fim do nome. É executada sobre o nome inteiro, extensão incluída, com todas as ocorrências substituídas; o modelo vem depois.

# draft
rename_bulk_unclosed = `{ $brace }` por fechar em `{ $template }`

# draft
rename_bulk_what_a_match_becomes = O que uma correspondência passa a ser

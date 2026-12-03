# Catálogo de português (Portugal) de tables, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
tables_cells_cut = { $count ->
        [one] { $count } célula encurtada por ter
       *[other] { $count } células encurtadas por terem
    } mais de { $characters ->
       *[other] { $characters } caracteres
    }

# draft
tables_database_empty = A base de dados não tem nenhuma tabela

# draft
tables_plugin_description = Mostrar ficheiros CSV, TSV e JSON Lines, folhas de cálculo e bases de dados SQLite como tabelas alinhadas

# draft
tables_rows_cut = { $count ->
        [one] { $count } linha reduzida
       *[other] { $count } linhas reduzidas
    } a { $columns ->
       *[other] { $columns } colunas
    }

# draft
tables_spreadsheet_empty = A folha de cálculo não tem nenhuma folha de células

# draft
tables_spreadsheet_members = { $count ->
       *[other] A folha de cálculo contém mais de { $count } itens
    }

# draft
tables_spreadsheet_too_large = A folha de cálculo excede { $size } descomprimida

# draft
tables_spreadsheets = Folhas de cálculo

# draft
tables_spreadsheets_description = Os livros do Excel (.xlsx, .xlsm, .xlsb) mostram as suas células como uma tabela, uma folha após a outra.

# draft
tables_spreadsheets_description_more = Páginas mostra-os como o LibreOffice os imprime, quando está instalado.

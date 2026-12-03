# Catálogo de português (Brasil) de tables, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
tables_blob = { $size } blob

# draft
tables_cells_cut = { $count ->
        [one] { $count } célula
       *[other] { $count } células
    } mais longa que { $characters ->
       *[other] { $characters } caracteres
    } encurtada

# draft
tables_columns_cut = { $count ->
       *[other] Só as primeiras { $count } colunas são mostradas
    }

# draft
tables_database_empty = O banco de dados não tem nenhuma tabela

# draft
tables_detail_columns = Colunas

# draft
tables_detail_rows = Linhas

# draft
tables_detail_separator = Separador

# draft
tables_detail_sheet = Folha

# draft
tables_detail_sheets = Folhas

# draft
tables_detail_table = Tabela

# draft
tables_detail_tables = Tabelas

# draft
tables_keys_cut = { $count ->
       *[other] Só as primeiras { $count } chaves são mostradas
    }

# draft
tables_line_too_long = Uma linha passa do limite de { $size } da pré-visualização

# draft
tables_lines_invalid = { $count ->
        [one] { $count } linha não é JSON
       *[other] { $count } linhas não são JSON
    }

# draft
tables_plugin_description = Mostrar arquivos CSV, TSV e JSON Lines, planilhas e bancos de dados SQLite como tabelas alinhadas

# draft
tables_plugin_title = Tabelas

# draft
tables_row_too_long = uma linha é mais longa que { $size }

# draft
tables_rows_cut = { $count ->
        [one] { $count } linha
       *[other] { $count } linhas
    } reduzidas a { $columns ->
       *[other] { $columns } colunas
    }

# draft
tables_rows_more = { $count ->
       *[other] mais de { $count }
    }

# draft
tables_separator_comma = Vírgula

# draft
tables_separator_pipe = Barra vertical

# draft
tables_separator_semicolon = Ponto e vírgula

# draft
tables_separator_space = Espaço

# draft
tables_separator_tab = Tabulação

# draft
tables_spreadsheet_empty = A planilha não tem nenhuma folha de células

# draft
tables_spreadsheet_members = { $count ->
       *[other] A planilha contém mais de { $count } itens
    }

# draft
tables_spreadsheet_too_large = A planilha passa de { $size } descompactada

# draft
tables_spreadsheets = Planilhas

# draft
tables_spreadsheets_description = As pastas de trabalho do Excel (.xlsx, .xlsm, .xlsb) mostram suas células como uma tabela, uma folha após a outra.

# draft
tables_spreadsheets_description_more = Páginas as mostra como o LibreOffice as imprime, quando ele está instalado.

# draft
tables_spreadsheets_pages = Páginas

# draft
tables_spreadsheets_table = Tabela

# draft
tables_title_database_rows = { $table } · linhas { $first }–{ $last }

# draft
tables_title_json_lines = JSON Lines

# draft
tables_title_json_lines_rows = JSON Lines · linhas { $first }–{ $last }

# draft
tables_title_sheet_rows = { $sheet } · linhas { $first }–{ $last }

# draft
tables_title_table = Tabela

# draft
tables_title_table_rows = Tabela · linhas { $first }–{ $last }

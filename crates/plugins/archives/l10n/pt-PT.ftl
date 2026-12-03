# Catálogo de português (Portugal) de archives, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
archives_among_inputs = { $name } está entre o que entra no arquivo

# draft
archives_ask_as = { $count ->
        [1] Comprimir { $name } como
       *[other] Comprimir { $count } itens como
    }

# draft
archives_ask_as_note = A terminação diz o formato: { $endings }

# draft
archives_ask_with_password = { $count ->
        [1] Comprimir { $name } com uma palavra-passe, como
       *[other] Comprimir { $count } itens com uma palavra-passe, como
    }

# draft
archives_ask_with_password_note = Um arquivo ZIP, encriptado: a sua palavra-passe é pedida em seguida

# draft
archives_cancelled_compress = Cancelado: nada foi comprimido

# draft
archives_compress = Comprimir

# draft
archives_compress_as = { $count ->
        [1] comprimir { $name } como { $archive }
       *[other] comprimir { $count } itens como { $archive }
    }

# draft
archives_compress_ask = Comprimir…

# draft
archives_compress_ask_description = Pedir o nome de um arquivo da seleção, cuja terminação diz o formato, e criá-lo

# draft
archives_compress_button = Comprimir

# draft
archives_compress_description = Criar um arquivo da seleção, ou dos itens dados, ao lado deles ou em `dest`: o seu formato é aquele com que `name` termina (.zip, .7z, .tar.gz, .tar.xz, .tar.zst, .tar.bz2, .tar), senão `format`, senão ZIP (plano)

# draft
archives_compress_plan = { $count ->
        [1] comprimir { $name }
       *[other] comprimir { $count } itens
    }

# draft
archives_compressed_as = { $count ->
        [1] comprimiu { $name } como { $archive }
       *[other] comprimiu { $count } itens como { $archive }
    }

# draft
archives_detail_encrypted = Encriptados

# draft
archives_detail_files = Ficheiros

# draft
archives_detail_unpacked = Descomprimido

# draft
archives_extract_description = Extrair cada arquivo da seleção, ou dos itens dados, ao lado dele ou em `dest`: um arquivo de uma pasta ou de um ficheiro dá essa pasta ou esse ficheiro, um de vários uma pasta com o nome dele (plano)

# draft
archives_extract_plan = { $count ->
        [1] extrair { $name }
       *[other] extrair { $count } arquivos
    }

# draft
archives_first_members = { $count ->
        [1] Só o primeiro item é listado · abra o arquivo numa aplicação de arquivos para ver o resto
       *[other] Só os primeiros { $count } itens são listados · abra o arquivo numa aplicação de arquivos para ver o resto
    }

# draft
archives_holds_archive = { $there } contém { $archive }, o arquivo a extrair

# draft
archives_holds_input = { $there } contém { $input }, que entra no arquivo

# draft
archives_in_a_folder = um arquivo está numa pasta

# draft
archives_member_not_previewed = Este item não pode ser pré-visualizado (diretório, ligação ou ficheiro encriptado)

# draft
archives_no_longer_there = { $name } já não está lá

# draft
archives_not_an_archive = { $name } não é um arquivo

# draft
archives_not_in_archive = { $member } já não está em { $archive }

# draft
archives_nothing_compressed = Nada é comprimido até escolher.

# draft
archives_nothing_extracted = Nada é extraído até escolher.

# draft
archives_nothing_to_compress = Nada para comprimir

# draft
archives_only_zip_password = Só um arquivo ZIP pode ter palavra-passe

# draft
archives_only_zip_password_end = Só um arquivo ZIP pode ter palavra-passe: termine o seu nome com .zip

# draft
archives_password_again = A mesma palavra-passe de novo, para ter a certeza

# draft
archives_password_differed = As duas palavras-passe eram diferentes: uma palavra-passe para { $name }

# draft
archives_password_empty = Palavra-passe para { $name }: não pode estar vazia

# draft
archives_password_for = Palavra-passe para { $name }

# draft
archives_password_new = Uma palavra-passe para { $name }

# draft
archives_password_new_empty = Uma palavra-passe para { $name }: não pode estar vazia

# draft
archives_password_next = Seguinte

# draft
archives_password_unasked = { $name } seria encriptado: a sua palavra-passe é pedida na janela do Skwir

# draft
archives_plugin_description = Listar o conteúdo de arquivos ZIP, tar, 7z e outros, pré-visualizar os seus itens sem extrair, extraí-los (Extrair aqui, no menu de um arquivo e no que se abre ao largá-lo) e criá-los (Comprimir, no menu do que seleciona)

# draft
archives_plugin_title = Arquivos

# draft
archives_requirement = Listar, ler, extrair e criar arquivos

# draft
archives_status_encrypted = Encriptado

# draft
archives_status_link = Ligação / especial

# draft
archives_through_link = { $name } é uma ligação: nada é extraído através dela

# draft
archives_title = { $count ->
        [one] Arquivo · { $count } item
       *[other] Arquivo · { $count } itens
    }

# draft
archives_too_deep = { $count ->
        [one] O caminho no arquivo passa de { $count } componente
       *[other] O caminho no arquivo passa de { $count } componentes
    }

# draft
archives_unasked = { $name } está encriptado: a sua palavra-passe é pedida na janela do Skwir

# draft
archives_went_missing = { $name } desapareceu enquanto era criado

# draft
archives_with_password = Com uma palavra-passe…

# draft
archives_wrong_password = Palavra-passe errada para { $name }: tente de novo

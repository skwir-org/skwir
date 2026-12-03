# Catálogo de português (Brasil) de archives, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
archives_already_extracted_into = { $archive } já tinha sido extraído em { $into }

# draft
archives_already_extracted_to = { $archive } já tinha sido extraído para { $into }

# draft
archives_already_held = { $count ->
        [1] { $archive } já continha { $name }
       *[other] { $archive } já continha { $count } itens
    }

# draft
archives_already_there = { $name } já está lá

# draft
archives_among_inputs = { $name } está entre o que entra no arquivo compactado

# draft
archives_ask_as = { $count ->
        [1] Compactar { $name } como
       *[other] Compactar { $count } itens como
    }

# draft
archives_ask_as_note = Seu final diz o formato: { $endings }

# draft
archives_ask_with_password = { $count ->
        [1] Compactar { $name } com uma senha, como
       *[other] Compactar { $count } itens com uma senha, como
    }

# draft
archives_ask_with_password_note = Um arquivo ZIP, criptografado: sua senha é pedida em seguida

# draft
archives_attributes_unread = as etiquetas e os atributos de { $name } não puderam ser lidos

# draft
archives_cancelled_compress = Cancelado: nada foi compactado

# draft
archives_cancelled_extract = Cancelado: nada foi extraído

# draft
archives_cannot_list_whole = { $name } não pode ser listado inteiro

# draft
archives_choose_format = Escolher formato…

# draft
archives_column_name = Nome

# draft
archives_column_size = Tamanho

# draft
archives_column_status = Estado

# draft
archives_compress = Compactar

# draft
archives_compress_as = { $count ->
        [1] compactar { $name } como { $archive }
       *[other] compactar { $count } itens como { $archive }
    }

# draft
archives_compress_ask = Compactar…

# draft
archives_compress_ask_description = Pedir o nome de um arquivo compactado da seleção, seu final dizendo o formato, e criá-lo

# draft
archives_compress_button = Compactar

# draft
archives_compress_description = Criar um arquivo compactado da seleção, ou dos itens dados, ao lado deles ou em `dest`: seu formato é o com que `name` termina (.zip, .7z, .tar.gz, .tar.xz, .tar.zst, .tar.bz2, .tar), senão `format`, senão ZIP (plano)

# draft
archives_compress_plan = { $count ->
        [1] compactar { $name }
       *[other] compactar { $count } itens
    }

# draft
archives_compressed_as = { $count ->
        [1] compactou { $name } como { $archive }
       *[other] compactou { $count } itens como { $archive }
    }

# draft
archives_detail_encrypted = Criptografados

# draft
archives_detail_files = Arquivos

# draft
archives_detail_folders = Pastas

# draft
archives_detail_unpacked = Descompactado

# draft
archives_encrypted_members = { $count ->
        [one] { $count } item
       *[other] { $count } itens
    }

# draft
archives_endings = .zip, .7z, .tar.gz, .tar.xz, .tar.zst, .tar.bz2 ou .tar

# draft
archives_extract = Extrair aqui

# draft
archives_extract_button = Extrair

# draft
archives_extract_description = Extrair cada arquivo compactado da seleção, ou os itens dados, ao lado dele ou em `dest`: um arquivo compactado de uma pasta ou arquivo dá essa pasta ou arquivo, um de vários uma pasta nomeada a partir dele (plano)

# draft
archives_extract_here = Extrair aqui

# draft
archives_extract_into = extrair { $archive } em { $into }

# draft
archives_extract_plan = { $count ->
        [1] extrair { $name }
       *[other] extrair { $count } arquivos compactados
    }

# draft
archives_extract_to = extrair { $archive } para { $into }

# draft
archives_extract_verb = Extrair

# draft
archives_extracted_into = extraiu { $archive } em { $into }

# draft
archives_extracted_to = extraiu { $archive } para { $into }

# draft
archives_first_members = { $count ->
        [1] Só o primeiro item é listado · abra o arquivo compactado em um aplicativo de arquivos compactados para o resto
       *[other] Só os primeiros { $count } itens são listados · abra o arquivo compactado em um aplicativo de arquivos compactados para o resto
    }

# draft
archives_folder_not_there = a pasta em que { $name } entra não está lá

# draft
archives_format_differs = { $name } diz { $said }, e o formato { $asked }

# draft
archives_holds_archive = { $there } contém { $archive }, o arquivo compactado a extrair

# draft
archives_holds_input = { $there } contém { $input }, que entra no arquivo compactado

# draft
archives_in_a_folder = um arquivo compactado está em uma pasta

# draft
archives_member_not_previewed = Este item não pode ser pré-visualizado (diretório, link ou arquivo criptografado)

# draft
archives_no_format = { $name } não diz nenhum formato: termine-o com { $endings }

# draft
archives_no_longer_there = { $name } não está mais lá

# draft
archives_not_a_folder = { $name } não é uma pasta

# draft
archives_not_a_folder_to_extract_into = { $name } não é uma pasta onde extrair

# draft
archives_not_an_archive = { $name } não é um arquivo compactado

# draft
archives_not_in_archive = { $member } não está mais em { $archive }

# draft
archives_not_placed = { $name } não pôde ser colocado em { $folder }

# draft
archives_not_writable = { $name } não aceita gravação: nada é extraído nele

# draft
archives_nothing_compressed = Nada é compactado até você escolher.

# draft
archives_nothing_extracted = Nada é extraído até você escolher.

# draft
archives_nothing_to_compress = Nada para compactar

# draft
archives_only_zip_password = Só um arquivo ZIP pode ter senha

# draft
archives_only_zip_password_end = Só um arquivo ZIP pode ter senha: termine seu nome com .zip

# draft
archives_password_again = A mesma senha de novo, para ter certeza

# draft
archives_password_differed = As duas senhas diferiram: uma senha para { $name }

# draft
archives_password_empty = Senha para { $name }: ela não pode estar vazia

# draft
archives_password_for = Senha para { $name }

# draft
archives_password_new = Uma senha para { $name }

# draft
archives_password_new_empty = Uma senha para { $name }: ela não pode estar vazia

# draft
archives_password_next = Próximo

# draft
archives_password_unasked = { $name } seria criptografado: sua senha é pedida na janela do Skwir

# draft
archives_plugin_description = Listar o conteúdo de arquivos ZIP, tar, 7z e outros, pré-visualizar seus itens sem extrair, extraí-los (Extrair aqui, no menu de um arquivo compactado e no de uma soltura) e criá-los (Compactar, no menu do que você seleciona)

# draft
archives_plugin_title = Arquivos compactados

# draft
archives_requirement = Listar, ler, extrair e criar arquivos compactados

# draft
archives_status_encrypted = Criptografado

# draft
archives_status_link = Link / especial

# draft
archives_through_link = { $name } é um link: nada é extraído através dele

# draft
archives_title = { $count ->
        [one] Arquivo compactado · { $count } item
       *[other] Arquivo compactado · { $count } itens
    }

# draft
archives_to_zip = Para ZIP

# draft
archives_too_deep = { $count ->
        [one] O caminho no arquivo compactado passa de { $count } componente
       *[other] O caminho no arquivo compactado passa de { $count } componentes
    }

# draft
archives_two_as_one = dois itens seriam extraídos como { $name }

# draft
archives_unasked = { $name } está criptografado: sua senha é pedida na janela do Skwir

# draft
archives_unknown_format = { $format } não é um formato aqui: diga um de { $endings }

# draft
archives_unreadable = { $name } não pôde ser lido

# draft
archives_went_missing = { $name } sumiu enquanto era criado

# draft
archives_with_password = Com uma senha…

# draft
archives_would_leave = o que é extraído em { $name } sairia dele

# draft
archives_wrong_password = Senha errada para { $name }: tente de novo

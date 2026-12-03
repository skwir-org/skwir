# Catálogo de português (Brasil) de cleaners, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
cleaners_cancelled = parou antes do fim

# draft
cleaners_duplicates = Encontrar duplicatas para a lixeira

# draft
cleaners_duplicates_description = Arquivos abaixo de uma pasta cujos conteúdos são iguais (pelo seu hash): a cópia mais antiga de cada um é mantida, as demais vão para a lixeira (plano, revisado). Links físicos são um arquivo só, nunca duplicatas; arquivos vazios ficam de fora

# draft
cleaners_duplicates_empty = { $count ->
        [one] { $count } arquivo vazio fica de fora: todo arquivo vazio é igual.
       *[other] { $count } arquivos vazios ficam de fora: todo arquivo vazio é igual.
    }

# draft
cleaners_duplicates_kept = { $groups ->
        [one] A cópia modificada primeiro é mantida: { $kept }.
       *[other] De cada grupo de cópias, a modificada primeiro é mantida: { $kept }.
    }

# draft
cleaners_duplicates_none = nenhuma duplicata abaixo de { $root }

# draft
cleaners_duplicates_none_unread = { $count ->
        [one] nenhuma duplicata abaixo de { $root }; { $count } arquivo cujo tamanho outro tem não pôde ser lido
       *[other] nenhuma duplicata abaixo de { $root }; { $count } arquivos cujos tamanhos outros têm não puderam ser lidos
    }

# draft
cleaners_duplicates_title = { $count ->
        [one] mover { $count } cópia duplicada para a lixeira
       *[other] mover { $count } cópias duplicadas para a lixeira
    }

# draft
cleaners_duplicates_unread = { $count ->
        [one] { $count } arquivo cujo tamanho outro tem não pôde ser lido, e fica de fora.
       *[other] { $count } arquivos cujos tamanhos outros têm não puderam ser lidos, e ficam de fora.
    }

# draft
cleaners_empty_folders = Encontrar pastas vazias para a lixeira

# draft
cleaners_empty_folders_description = Pastas abaixo de uma pasta que não contêm nada, nem um arquivo oculto, ou só pastas vazias, colocadas na lixeira, a mais externa de cada (plano, revisado). A própria pasta, as pastas do seu ambiente e os favoritos são mantidos

# draft
cleaners_empty_none = nenhuma pasta vazia abaixo de { $root }

# draft
cleaners_empty_places = { $count ->
        [one] { $count } pasta do seu ambiente ou favorita é mantida, por mais vazia que esteja.
       *[other] { $count } pastas do seu ambiente ou favoritas são mantidas, por mais vazias que estejam.
    }

# draft
cleaners_empty_title = { $count ->
        [one] mover { $count } pasta vazia para a lixeira
       *[other] mover { $count } pastas vazias para a lixeira
    }

# draft
cleaners_empty_within = { $count ->
        [one] { $count } pasta vazia dentro delas vai junto.
       *[other] { $count } pastas vazias dentro delas vão junto.
    }

# draft
cleaners_in_trash = { $folder } está na lixeira

# draft
cleaners_more = { $count ->
        [one] mais { $count }
       *[other] mais { $count }
    }

# draft
cleaners_no_downloads = não há pasta Downloads

# draft
cleaners_no_trash_there = { $folder } está em uma pasta de rede que um programa monta, que não mantém lixeira: o que um limpador encontra vai para a lixeira

# draft
cleaners_note_three = { $first } { $second } { $third }

# draft
cleaners_note_two = { $first } { $second }

# draft
cleaners_plugin_description = Encontra arquivos duplicados, pastas vazias e downloads antigos, e oferece colocá-los na lixeira: você revisa o que ele encontrou antes de qualquer coisa se mover

# draft
cleaners_plugin_title = Limpeza

# draft
cleaners_root_not_read = { $folder } não pôde ser lida: { $error }

# draft
cleaners_root_private = { $root } é privada: nada nela é olhado

# draft
cleaners_stale_downloads = Encontrar downloads antigos para a lixeira

# draft
cleaners_stale_downloads_description = Arquivos na sua pasta Downloads, e abaixo dela, não modificados há 90 dias (ou os dias dados, 24 horas cada), colocados na lixeira (plano, revisado). Um download ainda sendo gravado nunca é levado

# draft
cleaners_stale_no_days = older_than_days é pelo menos 1

# draft
cleaners_stale_none = { $days ->
        [one] nada em { $folder } é mais antigo que um dia
       *[other] nada em { $folder } é mais antigo que { $days } dias
    }

# draft
cleaners_stale_note = { $days ->
        [one] Arquivos em { $folder } não modificados há mais de um dia, de 24 horas.
       *[other] Arquivos em { $folder } não modificados há mais de { $days } dias, de 24 horas cada.
    }

# draft
cleaners_stale_title = { $count ->
        [one] mover { $count } download antigo para a lixeira
       *[other] mover { $count } downloads antigos para a lixeira
    }

# draft
cleaners_stale_unsure = { $count ->
        [one] { $count } arquivo sendo gravado, ou datado no futuro, fica de fora.
       *[other] { $count } arquivos sendo gravados, ou datados no futuro, ficam de fora.
    }

# Catálogo de português (Brasil) de cleaners, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
cleaners_cancelled = parou antes do fim

# draft
cleaners_clean_up_menu = Nomear os limpadores no menu de uma pasta

# draft
cleaners_clean_up_menu_description = Os itens do submenu Limpar de uma pasta: encontrar duplicatas, imagens semelhantes e pastas vazias sob a única pasta selecionada, senão a pasta mostrada quando nada está selecionado, senão `folder`; cada um só enquanto o que distingue os arquivos é lido. Responde da memória

# draft
cleaners_duplicate_mark = Igual a { $kept }, a cópia mantida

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
cleaners_duplicates_no_hashes = Duplicatas são reconhecidas pelo que os arquivos contêm, que o plugin Índice lê, e ele está desligado: ative-o em Configurações, Plugins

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
cleaners_duplicates_working = Procura de duplicatas em { $folder }

# draft
cleaners_empty_folders = Encontrar pastas vazias para a lixeira

# draft
cleaners_empty_folders_description = Pastas abaixo de uma pasta que não contêm nada, nem um arquivo oculto, ou só pastas vazias, colocadas na lixeira, a mais externa de cada (plano, revisado). A própria pasta, o que está oculto nela e toda pasta que é um local (da barra lateral, própria do seu ambiente, um marcador) são mantidos

# draft
cleaners_empty_folders_working = Procura de pastas vazias em { $folder }

# draft
cleaners_empty_mark = { $inside ->
        [0] Não contém nada
        [one] Contém só { $inside } pasta vazia
       *[other] Contém só { $inside } pastas vazias
    }

# draft
cleaners_empty_none = nenhuma pasta vazia abaixo de { $root }

# draft
cleaners_empty_places = { $count ->
        [one] { $count } pasta que é um local (da barra lateral, própria do seu ambiente, um marcador) é mantida, por mais vazia que esteja.
       *[other] { $count } pastas que são locais (da barra lateral, próprias do seu ambiente, marcadores) são mantidas, por mais vazias que estejam.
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
cleaners_find_duplicates = Encontrar duplicatas

# draft
cleaners_find_empty_folders = Encontrar pastas vazias

# draft
cleaners_find_similar_pictures = Encontrar imagens semelhantes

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
cleaners_plugin_description = Encontra arquivos duplicados, imagens semelhantes, pastas vazias e downloads antigos, e oferece colocá-los na lixeira: você revisa o que ele encontrou antes de qualquer coisa se mover

# draft
cleaners_plugin_title = Limpeza

# draft
cleaners_root_not_read = { $folder } não pôde ser lida: { $error }

# draft
cleaners_root_private = { $root } é privada: nada nela é olhado

# draft
cleaners_similar = Encontrar imagens semelhantes para a lixeira

# draft
cleaners_similar_description = Imagens abaixo de uma pasta que se parecem, por um hash da aparência lido das miniaturas: cópias redimensionadas, recodificadas ou levemente editadas. De cada grupo, a de mais pixels é mantida, depois a modificada primeiro; as demais são propostas para a lixeira, cada uma indicada como incerta e deixada de fora até ser marcada na revisão (plano, revisado). Links físicos são um arquivo só. distance (de 0 a 16, 10 quando omitida) indica em quantos dos 64 bits duas imagens podem diferir

# draft
cleaners_similar_kept = { $groups ->
        [one] Das imagens que se parecem, a de mais pixels é mantida, depois a modificada primeiro: { $kept }.
       *[other] De cada grupo de imagens que se parecem, a de mais pixels é mantida, depois a modificada primeiro: { $kept }.
    }

# draft
cleaners_similar_mark = Semelhante a { $kept }, a imagem mantida

# draft
cleaners_similar_mark_larger = Semelhante a { $kept }, a imagem mantida: tem mais pixels

# draft
cleaners_similar_mark_older = Semelhante a { $kept }, a imagem mantida: foi modificada primeiro

# draft
cleaners_similar_no_looks = Imagens semelhantes são reconhecidas pela aparência, que o plugin Índice lê, e ele está desligado: ative-o em Configurações, Plugins

# draft
cleaners_similar_none = nenhuma imagem semelhante abaixo de { $root }

# draft
cleaners_similar_none_unread = { $count ->
        [one] nenhuma imagem semelhante abaixo de { $root }; { $count } imagem não pôde ser lida
       *[other] nenhuma imagem semelhante abaixo de { $root }; { $count } imagens não puderam ser lidas
    }

# draft
cleaners_similar_plain = { $count ->
        [one] { $count } imagem de uma só cor fica de fora: não há nada a comparar na sua aparência.
       *[other] { $count } imagens de uma só cor ficam de fora: não há nada a comparar na sua aparência.
    }

# draft
cleaners_similar_title = { $count ->
        [one] mover { $count } imagem semelhante para a lixeira
       *[other] mover { $count } imagens semelhantes para a lixeira
    }

# draft
cleaners_similar_too_far = distance é no máximo { $most }

# draft
cleaners_similar_unread = { $count ->
        [one] { $count } imagem não pôde ser lida, e fica de fora.
       *[other] { $count } imagens não puderam ser lidas, e ficam de fora.
    }

# draft
cleaners_similar_working = Procura de imagens semelhantes em { $folder }

# draft
cleaners_stale_downloads = Encontrar downloads antigos para a lixeira

# draft
cleaners_stale_downloads_description = Arquivos na sua pasta Downloads, e abaixo dela, intocados há 90 dias (ou os dias dados, 24 horas cada): nem modificados nem criados, renomeados ou movidos para lá desde então, seja qual for a data que tragam, colocados na lixeira (plano, revisado). Um download ainda sendo gravado nunca é levado

# draft
cleaners_stale_downloads_working = Procura de downloads antigos em { $folder }

# draft
cleaners_stale_mark = { $days ->
        [one] Intocado há { $days } dia
       *[other] Intocado há { $days } dias
    }

# draft
cleaners_stale_no_days = older_than_days é pelo menos 1

# draft
cleaners_stale_none = { $days ->
        [one] nada em { $folder } é mais antigo que um dia
       *[other] nada em { $folder } é mais antigo que { $days } dias
    }

# draft
cleaners_stale_note = { $days ->
        [one] Arquivos em { $folder } intocados há mais de um dia, de 24 horas: nem modificados nem criados, renomeados ou movidos para lá desde então, seja qual for a data que tragam.
       *[other] Arquivos em { $folder } intocados há mais de { $days } dias, de 24 horas cada: nem modificados nem criados, renomeados ou movidos para lá desde então, seja qual for a data que tragam.
    }

# draft
cleaners_stale_title = { $count ->
        [one] mover { $count } download antigo para a lixeira
       *[other] mover { $count } downloads antigos para a lixeira
    }

# draft
cleaners_stale_unsure = { $count ->
        [one] { $count } arquivo datado no futuro fica de fora.
       *[other] { $count } arquivos datados no futuro ficam de fora.
    }

# draft
cleaners_under_way = { $task } já está em andamento: o que for encontrado será proposto para revisão quando terminar

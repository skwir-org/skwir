# Catálogo de português (Portugal) de cleaners, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
cleaners_clean_up_menu_description = Os itens do submenu Limpar de uma pasta: encontrar duplicados, imagens semelhantes e pastas vazias sob a única pasta selecionada, senão a pasta mostrada quando nada está selecionado, senão `folder`; cada um só enquanto o que distingue os ficheiros é lido. Responde da memória

# draft
cleaners_duplicates = Encontrar duplicados para o Lixo

# draft
cleaners_duplicates_description = Ficheiros abaixo de uma pasta cujos conteúdos são iguais (pelo seu hash): a cópia mais antiga de cada um é mantida, as restantes vão para o Lixo (plano, revisto). Ligações físicas são um só ficheiro, nunca duplicados; ficheiros vazios ficam de fora

# draft
cleaners_duplicates_empty = { $count ->
        [one] { $count } ficheiro vazio fica de fora: todos os ficheiros vazios são iguais.
       *[other] { $count } ficheiros vazios ficam de fora: todos os ficheiros vazios são iguais.
    }

# draft
cleaners_duplicates_no_hashes = Os duplicados são reconhecidos pelo que os ficheiros contêm, que o plugin Índice lê, e está desligado: ative-o em Definições, Plugins

# draft
cleaners_duplicates_none = nenhum duplicado abaixo de { $root }

# draft
cleaners_duplicates_none_unread = { $count ->
        [one] nenhum duplicado abaixo de { $root }; { $count } ficheiro cujo tamanho outro tem não pôde ser lido
       *[other] nenhum duplicado abaixo de { $root }; { $count } ficheiros cujos tamanhos outros têm não puderam ser lidos
    }

# draft
cleaners_duplicates_title = { $count ->
        [one] mover { $count } cópia duplicada para o Lixo
       *[other] mover { $count } cópias duplicadas para o Lixo
    }

# draft
cleaners_duplicates_unread = { $count ->
        [one] { $count } ficheiro cujo tamanho outro tem não pôde ser lido, e fica de fora.
       *[other] { $count } ficheiros cujos tamanhos outros têm não puderam ser lidos, e ficam de fora.
    }

# draft
cleaners_duplicates_working = Procura de duplicados em { $folder }

# draft
cleaners_empty_folders = Encontrar pastas vazias para o Lixo

# draft
cleaners_empty_folders_description = Pastas abaixo de uma pasta que não contêm nada, nem sequer um ficheiro oculto, ou só pastas vazias, colocadas no Lixo, a mais exterior de cada (plano, revisto). A própria pasta, o que nela está oculto e todas as pastas que são um local (da barra lateral, próprias do ambiente de trabalho, um marcador) são mantidos

# draft
cleaners_empty_places = { $count ->
        [one] { $count } pasta que é um local (da barra lateral, própria do seu ambiente de trabalho, um marcador) é mantida, por mais vazia que esteja.
       *[other] { $count } pastas que são locais (da barra lateral, próprias do seu ambiente de trabalho, marcadores) são mantidas, por mais vazias que estejam.
    }

# draft
cleaners_empty_title = { $count ->
        [one] mover { $count } pasta vazia para o Lixo
       *[other] mover { $count } pastas vazias para o Lixo
    }

# draft
cleaners_empty_within = { $count ->
        [one] { $count } pasta vazia dentro delas vai com elas.
       *[other] { $count } pastas vazias dentro delas vão com elas.
    }

# draft
cleaners_find_duplicates = Encontrar duplicados

# draft
cleaners_in_trash = { $folder } está no Lixo

# draft
cleaners_no_downloads = não há pasta Transferências

# draft
cleaners_no_trash_there = { $folder } está numa pasta de rede que um programa monta, que não tem Lixo: o que um limpador encontra vai para o Lixo

# draft
cleaners_plugin_description = Encontra ficheiros duplicados, imagens semelhantes, pastas vazias e transferências antigas, e propõe pô-los no Lixo: revê o que encontrou antes de alguma coisa sair do lugar

# draft
cleaners_similar = Encontrar imagens semelhantes para o Lixo

# draft
cleaners_similar_description = Imagens abaixo de uma pasta que se parecem, por um hash da aparência lido das miniaturas: cópias redimensionadas, recodificadas ou ligeiramente editadas. De cada grupo, a de mais píxeis é mantida, depois a modificada primeiro; as restantes são propostas para o Lixo, cada uma indicada como incerta e deixada de fora até ser marcada na revisão (plano, revisto). Ligações físicas são um só ficheiro. distance (de 0 a 16, 10 quando omitida) indica em quantos dos 64 bits duas imagens podem diferir

# draft
cleaners_similar_kept = { $groups ->
        [one] Das imagens que se parecem, a de mais píxeis é mantida, depois a modificada primeiro: { $kept }.
       *[other] De cada grupo de imagens que se parecem, a de mais píxeis é mantida, depois a modificada primeiro: { $kept }.
    }

# draft
cleaners_similar_mark_larger = Semelhante a { $kept }, a imagem mantida: tem mais píxeis

# draft
cleaners_similar_no_looks = As imagens semelhantes são reconhecidas pela aparência, que o plugin Índice lê, e está desligado: ative-o em Definições, Plugins

# draft
cleaners_similar_title = { $count ->
        [one] mover { $count } imagem semelhante para o Lixo
       *[other] mover { $count } imagens semelhantes para o Lixo
    }

# draft
cleaners_stale_downloads = Encontrar transferências antigas para o Lixo

# draft
cleaners_stale_downloads_description = Ficheiros na sua pasta Transferências, e abaixo dela, intocados há 90 dias (ou os dias indicados, de 24 horas cada): nem modificados nem criados, com o nome mudado ou movidos para lá desde então, seja qual for a data que tragam, colocados no Lixo (plano, revisto). Uma transferência ainda a ser escrita nunca é levada

# draft
cleaners_stale_downloads_working = Procura de transferências antigas em { $folder }

# draft
cleaners_stale_note = { $days ->
        [one] Ficheiros em { $folder } intocados há mais de um dia, de 24 horas: nem modificados nem criados, com o nome mudado ou movidos para lá desde então, seja qual for a data que tragam.
       *[other] Ficheiros em { $folder } intocados há mais de { $days } dias, de 24 horas cada: nem modificados nem criados, com o nome mudado ou movidos para lá desde então, seja qual for a data que tragam.
    }

# draft
cleaners_stale_title = { $count ->
        [one] mover { $count } transferência antiga para o Lixo
       *[other] mover { $count } transferências antigas para o Lixo
    }

# draft
cleaners_stale_unsure = { $count ->
        [one] { $count } ficheiro datado no futuro fica de fora.
       *[other] { $count } ficheiros datados no futuro ficam de fora.
    }

# draft
cleaners_under_way = { $task } já está em curso: o que for encontrado será proposto para revisão quando terminar

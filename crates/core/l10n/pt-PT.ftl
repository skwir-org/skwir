## draft
# draft
convert_loss_depth = As suas cores foram reduzidas a 8 bits por amostra: o formato não guarda mais do que isso.

# draft
convert_loss_exif = A data, a câmara e outros detalhes foram deixados de fora: o formato não guarda nenhum.

# draft
convert_loss_frames = Só a primeira imagem foi mantida: a cópia não é animada.

# draft
convert_loss_profile_unfit = O perfil de cor foi deixado de fora: não servia para as cores em que a cópia é escrita.

# draft
fields_matched_at = { $kind ->
        [page] Página { $part }
        [slide] Diapositivo { $part }
        [section] Secção { $part }
        [chapter] Capítulo { $part }
        [sheet] Folha { $part }
       *[other] Parte { $part }
    }

# draft
fields_matched_at_more = { $kind ->
        [page] Página { $part } · mais { $more }
        [slide] Diapositivo { $part } · mais { $more }
        [section] Secção { $part } · mais { $more }
        [chapter] Capítulo { $part } · mais { $more }
        [sheet] Folha { $part } · mais { $more }
       *[other] Parte { $part } · mais { $more }
    }

op_end_move_unread = { $name } foi colado antes de o Skwir o ler como estava ao ser cortado: fica onde está

 Catálogo de português (Portugal) de core, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
access_another_file = { $name } agora é outro ficheiro

# draft
access_clause_no_longer = { $who ->
        [u] o dono
        [g] o grupo
        [o] outros
        [ug] o dono e o grupo
        [uo] o dono e outros
        [go] o grupo e outros
        [umask] todos, menos o que a umask ({ $umask }) deixa de fora
       *[all] todos
    } já não pode { $does }

# draft
access_drive_read_only = a unidade é só de leitura

# draft
access_each_class = o dono { $owner ->
        [none] não pode usá-lo
       *[some] pode { $owner_does }
    }, o grupo { $group ->
        [none] não pode usá-lo
       *[some] pode { $group_does }
    }, outros { $others ->
        [none] não podem usá-lo
       *[some] podem { $others_does }
    }

# draft
access_files_and_folders = ficheiros { $files }; pastas { $folders }

# draft
access_folder_keeps_set_id = { $said }; uma pasta mantém os bits de set-ID que tem ({ $clears } limpa-os)

# draft
access_gone = { $name } já não está lá

# draft
access_in_trash = { $name } está no Lixo: restaure-o primeiro

# draft
access_no_class = { $part } não nomeia nenhuma classe, e este sistema não diz o que a sua umask deixa de fora, como o chmod faria: nomeie as classes, como u{ $clause } para o dono ou a{ $clause } para todos

# draft
access_not_in_group = não está no grupo { $group }

# draft
access_not_kept = a unidade que contém { $name } não manteve a mudança: o seu sistema de ficheiros não guarda permissões

# draft
access_not_read_only = Não é só de leitura

# draft
access_put_back_done = { $more ->
        [0] restaurou quem pode usar { $name }
       *[other] restaurou quem pode usar { $name } e mais { $more }
    }

# draft
access_read_only = Só de leitura

# draft
access_reference_no_longer = Já não pode

# draft
access_reference_s = Executar como o seu dono ou grupo; o grupo de uma pasta passa adiante

# draft
access_set_gid_cleared = o sistema limpou o bit de set-group-ID de { $name }: só um membro do seu grupo o pode definir

# draft
access_sgid_both_file = um ficheiro é executado como o seu grupo

# draft
access_sgid_both_file_gone = um ficheiro já não é executado como o seu grupo

# draft
access_sgid_both_folder = o que é criado numa pasta assume o seu grupo

# draft
access_sgid_both_folder_gone = o que é criado numa pasta já não assume o seu grupo

# draft
access_sgid_file = é executado como o seu grupo

# draft
access_sgid_file_gone = já não é executado como o seu grupo

# draft
access_sgid_folder = o que é criado nela assume o seu grupo

# draft
access_sgid_folder_gone = o que é criado nela já não assume o seu grupo

# draft
access_sticky_file = mantém um sticky bit, que um ficheiro ignora

# draft
access_sticky_file_gone = o seu sticky bit, que um ficheiro ignora, desaparece

# draft
access_suid_both = um ficheiro é executado como o seu dono

# draft
access_suid_both_gone = um ficheiro já não é executado como o seu dono

# draft
access_suid_file = é executado como o seu dono

# draft
access_suid_file_gone = já não é executado como o seu dono

# draft
access_suid_folder = mantém um bit de set-user-ID, que uma pasta ignora

# draft
access_suid_folder_gone = o seu bit de set-user-ID, que uma pasta ignora, desaparece

# draft
app_apply_plan_description = Aplicar um plano dado como dados (plan): como o de qualquer comando, quem chama aplica-o, de imediato para o gesto do próprio utilizador, após revisão para um agente

# draft
app_arriving = A chegar a uma pasta

# draft
app_arriving_description = Devolver o que as operações em espera e em curso trazem para uma pasta (a do painel quando nenhuma é dada) e ainda não chegou (ADR-135): o nome de cada item lá, o plano que o traz, o seu estado (em espera, a começar, a copiar com outras na fração do lote, a mover na própria fração de 0 a 1, chegado: no lugar enquanto a sua operação continua), se a sua operação está em pausa, de onde é copiado ou movido, e se é uma pasta ou um ficheiro de que tamanho

# draft
app_cache_key_written = O Skwir gravou um pequeno ficheiro oculto em { $drive }: a chave que protege as pré-visualizações que guarda dela

# draft
app_cancel_in = Cancelar o que é executado numa pasta

# draft
app_cancel_in_description = Cancelar as operações em curso ou em espera que tocam uma pasta ou o que ela contém; o que fizeram permanece feito, e pode ser desfeito

# draft
app_commands_description = Devolver cada comando registado com o seu esquema de argumentos

# draft
app_delete = Eliminar permanentemente

# draft
app_delete_description = Eliminar a seleção, ou os itens dados, sem o Lixo (plano, irreversível)

# draft
app_delete_title = eliminar permanentemente

# draft
app_entries_description = O que um painel mostra, pela sua ordem (ordenado, filtrado, com as pastas abertas no lugar), ou com `location` o que uma pasta contém, listado sem a mostrar: o id, o nome, o caminho, o tipo, o tamanho e a hora de modificação de cada item (segundos desde 1970), e se está selecionado; a partir de `offset`, no máximo `limit`. `complete: false`: a listagem ainda estava a chegar, pergunte de novo. `index`, quando presente: um índice deu a resposta (`by` diz qual; `proof` até onde está provado: `live`, os ficheiros como estão, `checked`, comparado com as suas pastas em `at`, ou `as_of`, a partir de `at`, por isso um ficheiro criado, com o nome mudado ou removido desde então não está nele; `at` em segundos desde 1970; `nearest`, quando presente: uma pesquisa semântica examinou só essa quantidade dos ficheiros que o seu índice classifica como mais próximos, e outros além deles podem corresponder, que uma pesquisa numa pasta menor ou com outras palavras encontra; com `gone: true`, o seu índice desapareceu enquanto lhe eram pedidos mais ficheiros (desativado, ou a pasta deixou de ser indexada), e uma pesquisa encontra-os quando voltar a responder). `as_of`, quando presente: a resposta é de um índice a partir da sua última atualização (`by` diz qual, `updated` quando, em segundos desde 1970). `excluded`, quando presente: quantos ficheiros e pastas abaixo da raiz a pesquisa deixou de fora (as pastas omitidas em Definições › Exclusões, caches, lixo, pastas de rede); `excluded:yes` na pesquisa também percorre essas pastas

# draft
app_expand_description = Abrir pastas no lugar sob a mostrada, como a vista em árvore as desenha, ou fechá-las

# draft
app_filter_description = Mostrar só os itens que `text` mantém: como o leitor do filtro o lê (o plugin de consulta: as palavras encontram nomes, os termos que a listagem consegue decidir como kind:image, ext:pdf ou size>1M valem para ficheiros, uma pasta a aparecer quando uma pesquisa nela encontra um), senão aqueles cujo nome o contém (maiúsculas ignoradas a menos que tenha uma); sem `text`, todos. Os seus termos que valem para ficheiros são a lente do painel, mantida enquanto mostra outros locais até ser tirada; as suas palavras acompanham o local

# draft
app_folders_shows_roots = o painel Pastas mostra só as suas raízes

# draft
app_group_description = Agrupar os itens de um painel sob cabeçalhos (ADR-130): por `by` (none, same_as_sort: pela chave da ordenação na sua direção, ou uma chave como `sort` aceita: name, kind, type, extension, size, modified, created, accessed, deleted, rating, tags, owner, folder; taken, dimensions, duration, lidos dos ficheiros a pedido), na direção `ascending` (uma chave começa na sua própria: palavras de A a Z, o maior, o mais novo, o mais bem avaliado primeiro; a mesma chave de novo inverte-a). Dentro de cada grupo, as pastas vêm primeiro enquanto vêm em todo o lado, depois a ordenação decide

# draft
app_group_fold_description = Recolher ou abrir os grupos de um painel (ADR-131): o grupo `group` (contado a partir do primeiro cabeçalho, de 0; o do cursor quando omitido) como `mode` diz: toggle, fold, unfold, fold_others (todos os grupos menos ele), unfold_all. Os itens de um grupo recolhido saem do que o painel mostra (não desenhados, saltados pelas teclas, fora de Selecionar tudo e do que os comandos atingem), com o seu cabeçalho mantido com a sua contagem; os recolhimentos são mantidos enquanto o painel agrupa pelo mesmo critério, e só valem sob uma vista que desenha os cabeçalhos dos grupos (a lista, a árvore, a grelha): sob qualquer outra, todos os ficheiros continuam mostrados

# draft
app_history_description = Devolver as ações que Desfazer pode desfazer, das mais novas primeiro (ADR-079, 13). Cada uma dá o seu `entry` (o que desfazer e refazer recebem como `entry`), o seu `title`, `at`: quando foi aplicada (segundos desde 1970, UTC), o seu `state` (running, waiting, done ou undone), `can`: o que o seu Desfazer, ou o Refazer de uma ação desfeita, pode fazer agora (`now`; `once_ended`, enquanto é executada ou espera; `after`, depois de a ação que ele nomeia ser desfeita ou refeita primeiro; `going`, enquanto está a ser desfeita ou refeita; `never`), e `with`: os itens que um desfazer dado `with_after` leva consigo

# draft
app_hydrate_description = Pedir metadados para itens (as vistas chamam isto para as linhas visíveis)

# draft
app_keep_description = Manter o que o painel mostra na barra lateral, como o mostra (ADR-109): uma pasta como marcador, uma pesquisa como pesquisa guardada, qualquer coisa mostrada filtrada como local guardado com o seu filtro

# draft
app_link = Criar ligação para…

# draft
app_link_description = Criar uma ligação numa pasta para cada um da seleção, ou dos itens dados, com o seu nome (plano); on_conflict diz o que acontece a um nome em uso lá

# draft
app_navigate_description = Abrir um caminho ou local num painel, com um item dele selecionado depois de listado quando `select` nomeia um, senão, subido até ele, aquele por onde a volta desce; `in_place` coloca-o no lugar da etapa que o painel mostra, sem etapa própria; `as_kept` mostra-o como um local guardado é mantido, filtrado só por `filter`, com a lente do painel de fora (ADR-109)

# draft
app_new_file = Novo ficheiro

# draft
app_new_file_description = Criar um ficheiro vazio na pasta dada em `in`, ou na que o painel mostra (plano); um nome terminado em / cria uma pasta

# draft
app_new_file_title = novo ficheiro { $name }

# draft
app_no_directory = o painel não está a mostrar uma pasta

# draft
app_no_provider = nenhum fornecedor para o esquema `{ $scheme }`

# draft
app_notes_read_all = Guarda todas as anotações de um ficheiro.

# draft
app_notes_read_merged = Ler, o que guarda é mostrado juntamente com as anotações dos outros lugares.

# draft
app_notes_write_attributes = Nunca; só onde um ficheiro já tem anotações aqui; ou para cada ficheiro editado.

# draft
app_notes_write_renames = Nunca; ou, onde o nome de um ficheiro já contém etiquetas, mudar o nome do ficheiro conforme uma edição as muda.

# draft
app_notes_write_when = Nunca; só onde um ficheiro já tem anotações aqui; também onde o seu volume não guarda atributos; ou ao lado de cada ficheiro editado, num ficheiro que as ferramentas de sincronização levam consigo.

# draft
app_nothing_taken_out = nada é tirado daqui: Mover para o Lixo elimina

# draft
app_orders_unreadable = { $key } no ficheiro de dados não contém uma lista: corrija-o, ou retire-o, para lembrar uma ordem

# draft
app_passphrase = Frase-passe

# draft
app_password = Palavra-passe

# draft
app_plan_agents_off = um passo `{ $kind }` é só do utilizador: ele pode deixar que agentes o peçam com { $setting }, nas Definições do Skwir

# draft
app_redo_description = Refazer o plano desfeito mais recentemente, ou a entrada do histórico desfeita nomeada quando nada desfeito depois dela tocou o que ela fez; perguntado de fora da janela, diz o que aplicou de novo; da janela, responde o id pelo qual a sua execução corre (runs), como Desfazer faz

# draft
app_remember_order_description = Lembrar como a pasta que um painel mostra é ordenada, agrupada e disposta (pastas primeiro, onde ficam os ficheiros ocultos; ADR-132), e a vista em que é mostrada (`view`: list ou grid), ou esquecê-lo (`on`; alternado quando omitido): uma pasta que lembra é mostrada assim em todos os painéis das janelas do utilizador (lembrada numa janela que responde ao diálogo de outro programa, é mostrada assim em todos os painéis dessas janelas: o que os diálogos lembram é mantido à parte, ADR-145), uma mudança da sua ordenação, grupos, disposição ou vista feita lá muda o que ela lembra, com a ordem e a vista próprias do painel postas de lado enquanto ele a mostra e de volta assim que mostra outra; esquecida, as próprias do painel voltam. A sua vista é mostrada só enquanto o painel mostra uma vista que uma pasta pode lembrar, nunca no lugar das colunas ou da árvore; cada coluna das colunas está na ordem da sua própria pasta. Qualquer local menos uma pesquisa, cujos termos são o que ela é (o Lixo, o local de uma etiqueta); se os ficheiros ocultos são mostrados continua a ser do painel; uma pasta lembrada antes de guardar a sua disposição toma as definições do utilizador (as próprias dos diálogos nas deles)

# draft
app_rename = Mudar o nome

# draft
app_rename_description = Mudar o nome do item selecionado, ou do dado (plano)

# draft
app_rename_fixed = Não é possível mudar o nome de { $name }

# draft
app_rename_one = mudar o nome precisa de exatamente um item

# draft
app_rename_title = mudar o nome para { $name }

# draft
app_room_detail = { $title }: uma unidade, sobretudo uma partilha de rede, pode dizer que tem menos espaço do que tem. Copiar mesmo assim, ou cancelar e libertar espaço.

# draft
app_running = Operações em curso

# draft
app_running_description = Devolver as operações em curso, pela ordem em que começaram: o título, as etapas concluídas, os bytes feitos e o total quando conhecido (planned), a velocidade em bytes por segundo e o tempo restante em segundos enquanto podem ser ditos, e os ficheiros que um servidor ainda recebe (ADR-113)

# draft
app_search_order = a ordem de uma pesquisa não é lembrada: os seus termos são o que ela é

# draft
app_set_access_describe_description = Dizer em palavras o que `mode` (como o chmod aceita) faz de itens cujo modo é `current` (todos a partilhá-lo, um número; senão o que cada cláusula faz a cada um), `folders` ou `files` quando todos são um (senão ambos, ditos à parte onde diferem); um erro para o que não é um modo, como `set_access` o recusa

# draft
app_set_access_description = Mudar quem pode ler, escrever e executar a seleção, ou os itens dados: `mode` como o chmod aceita, `group` por número, `inside` para o que as pastas contêm (plano). Aquilo para que uma ligação aponta muda; o dono nunca

# draft
app_show_companions = Mostrar ficheiros ocultos e companheiros

# draft
app_show_companions_description = Mostrar ficheiros ocultos no painel, e ativar Mostrar ficheiros companheiros (`core.show_companions`): os ficheiros que guardam as anotações de outro ficheiro ao lado dele, em todas as pastas

# draft
app_show_in_folder_description = Abrir a pasta em que o ficheiro selecionado está, com o ficheiro selecionado: de uma pesquisa, de uma etiqueta, da Prateleira, onde são listados ficheiros de muitas pastas

# draft
app_show_in_folder_one = selecione um ficheiro para mostrar na sua pasta

# draft
app_sort_description = Definir a chave de ordenação, a direção e a visibilidade de ficheiros ocultos de um painel, se as pastas vêm primeiro (`folders_first`) e onde ficam os itens ocultos (`hidden_place`: entre os demais, primeiro ou por último, entre as pastas e entre os ficheiros enquanto as pastas vêm primeiro). Essas duas são o que a pasta mostrada lembra, se ela se lembra da sua ordem (ADR-132); senão as próprias de um diálogo numa janela que responde ao diálogo de outro programa, senão as definições do utilizador em todas as suas janelas, que uma chamada de agente pede primeiro ao utilizador

# draft
app_take_out_description = Tirar a seleção de um local que lista ficheiros guardados noutro lugar, como ele diz (o de uma etiqueta tira-lhes a etiqueta, o da Prateleira tira-os dela): os ficheiros ficam onde estão. O que a tecla Delete faz lá

# draft
app_take_out_not_in_dialogs = { $action } não é feito numa janela que responde ao diálogo de outro programa

# draft
app_toggle_hidden = Alternar ficheiros ocultos

# draft
app_trash = Mover para o Lixo

# draft
app_trash_description = Mover a seleção, ou os itens dados, para o Lixo (plano)

# draft
app_trash_none_kept = { $count ->
        [1] Está numa pasta de rede, que não tem Lixo
       *[other] Estão em pastas de rede, que não têm Lixo
    }

# draft
app_trash_others_kept = { $count ->
        [1] Está numa pasta de rede, que não tem Lixo
       *[other] Estão em pastas de rede, que não têm Lixo
    }; { $kept ->
        [1] o outro item vai para o Lixo
       *[other] os outros { $kept } itens vão para o Lixo
    }

# draft
app_trash_title = mover para o Lixo

# draft
app_undo_description = Desfazer o plano mais recente, ou o plano ou a entrada do histórico nomeada quando nada pedido depois dela tocou o que ela fez (with_after, com uma entrada: com as entradas depois dela que tocaram, das mais novas primeiro); perguntado de fora da janela, diz o que desfez, pelos títulos das entradas do histórico; da janela, responde os ids pelos quais as suas execuções correm (runs), para a janela seguir só as próprias execuções

# draft
app_up_description = Ir para a pasta que contém a mostrada, ou para o local antes dela no seu trilho (a categoria de uma etiqueta, a pasta em que uma pesquisa procura), e selecionar lá a que acabou de ser deixada

# draft
command_panicked = { $command } parou por uma falha própria (o registo diz onde)

# draft
encrypted_forget_previews = Esquecer as pré-visualizações de uma unidade encriptada

# draft
encrypted_forget_previews_description = Eliminar as miniaturas e pré-visualizações que o Skwir guarda de uma unidade ou cofre encriptado que esteja aberto, e a chave que as protege, na unidade ou no porta-chaves

# draft
encrypted_forget_previews_locked = Esta unidade está bloqueada ou não ligada

# draft
encrypted_previews_as_in_settings = Como nas definições

# draft
encrypted_previews_command = Escolher como são guardadas as pré-visualizações de uma unidade encriptada

# draft
encrypted_previews_command_description = Guardar as miniaturas e pré-visualizações de uma unidade ou cofre encriptado de forma diferente do que diz a definição, ou de novo como ela diz

# draft
encrypted_previews_keyring = Chave no meu porta-chaves

# draft
encrypted_previews_left_readable = As miniaturas de { $drive } e os nomes dos seus ficheiros podem agora ser lidos neste computador enquanto a unidade estiver bloqueada

# draft
encrypted_previews_left_readable_unnamed = As miniaturas desta unidade e os nomes dos seus ficheiros podem agora ser lidos neste computador enquanto ela estiver bloqueada

# draft
encrypted_previews_not_saved = A forma de guardar as pré-visualizações desta unidade não foi guardada: { $error }

# draft
encrypted_previews_not_yet = Proteger as pré-visualizações de unidades encriptadas ainda não está disponível em { $system }

# draft
entry_kept_elsewhere = { $count ->
        [one] { $count } ficheiro tem nomes noutro lugar: o disco mantém os seus { $size }
       *[other] { $count } ficheiros têm nomes noutro lugar: o disco mantém os seus { $size }
    }

# draft
exclusions_agent_exposes = um agente não pode tornar pastas privadas legíveis ({ $folders }): só o utilizador o pode fazer, em Definições, Exclusões

# draft
exclusions_agent_shell = um agente não pode mudar se as variáveis do shell de início de sessão são lidas: uma pasta privada que só elas nomeiam deixaria de ser privada. Só o utilizador o pode fazer, em Definições, Privacidade

# draft
exclusions_beside_files = { $pattern }: beside junto a um ficheiro vai com pastas, não com ficheiros

# draft
exclusions_beside_name = { $sibling }: beside nomeia um ficheiro ou uma pasta, não um caminho

# draft
exclusions_beside_path = { $pattern }: junto a um ficheiro, a pasta é um nome (target), não um caminho

# draft
exclusions_entries_description = O que mudou das exclusões do Skwir (um papel desmarcado, uma categoria), e das suas: um padrão (um nome, um caminho, um glob ou regex:…, de ficheiros, pastas ou ambos, com beside), ou holding (um ficheiro que uma pasta contém), o que é, a sua categoria, e os papéis dos quais é excluída

# draft
exclusions_holding_name = holding é o nome de um ficheiro que uma pasta contém

# draft
exclusions_id_dot = um id seu não tem ponto: esses são do Skwir e dos seus plugins

# draft
exclusions_pattern_or_holding = um padrão ou um ficheiro que ela contém, não ambos

# draft
exclusions_ref_cache_mark = A marca própria de uma cache (assinada)

# draft
exclusions_ref_file_held = Um ficheiro que ela contém

# draft
exclusions_ref_holding_named = Qualquer pasta que contenha um ficheiro com esse nome

# draft
exclusions_ref_holding_note = O nome de um ficheiro: a pasta que o contém é excluída, onde quer que esteja.

# draft
exclusions_ref_one = Um carácter

# draft
exclusions_ref_regex_note = Depois de regex:, sobre o caminho escrito com ~ para a sua pasta pessoal.

# draft
exclusions_ref_so_named_beside = Só onde um ficheiro ou pasta com esse nome está ao lado dela

# draft
exclusions_ref_stars = Quaisquer pastas, num caminho

# draft
exclusions_said_kernel = onde os sistemas de ficheiros do próprio kernel são montados: proc, sysfs, cgroup e semelhantes

# draft
exclusions_said_like = { $names ->
        [files] qualquer ficheiro
        [folders] qualquer pasta
       *[both] qualquer ficheiro ou pasta
    } cujo nome é como { $pattern }

# draft
exclusions_said_like_beside = { $names ->
        [files] qualquer ficheiro
        [folders] qualquer pasta
       *[both] qualquer ficheiro ou pasta
    } cujo nome é como { $pattern } ao lado de um { $sibling }

# draft
exclusions_said_matching = { $names ->
        [files] os ficheiros
        [folders] as pastas
       *[both] os ficheiros e as pastas
    } que correspondem a { $pattern }

# draft
exclusions_said_name = { $names ->
        [files] qualquer ficheiro
        [folders] qualquer pasta
       *[both] qualquer ficheiro ou pasta
    } com o nome { $pattern }

# draft
exclusions_said_name_beside = { $names ->
        [files] qualquer ficheiro
        [folders] qualquer pasta
       *[both] qualquer ficheiro ou pasta
    } com o nome { $pattern } ao lado de um { $sibling }

# draft
exclusions_said_path_like = { $names ->
        [files] os ficheiros
        [folders] as pastas
       *[both] os ficheiros e as pastas
    } como { $pattern }

# draft
exclusions_shell_variables_description = Ler variáveis como CARGO_HOME também do seu shell de início de sessão, onde um caminho começa por uma.

# draft
exclusions_shell_variables_description_more = Um Skwir iniciado pelo seu ambiente de trabalho não vê o que .zshrc ou config.fish exportam. O shell é consultado em segundo plano assim que os seus ficheiros mudam, e só as variáveis que esses caminhos nomeiam são guardadas.

# draft
exclusions_unreadable = { $count ->
        [1] Uma exclusão não pode ser lida, por isso não se aplica: { $first }
       *[other] { $count } exclusões não podem ser lidas, por isso não se aplicam. A primeira: { $first }
    }

# draft
exclusions_what_cache_home = A sua pasta de cache (XDG_CACHE_HOME)

# draft
exec_being_redone = { $title } já está a ser refeita

# draft
exec_being_undone = { $title } já está a ser desfeita

# draft
exec_chain_did_not_run = { $title } não foi executada

# draft
exec_gone_from_history_redo = essa ação já não está no histórico: nada para refazer

# draft
exec_gone_from_history_undo = essa ação já não está no histórico: nada para desfazer

# draft
exec_under_way = { $count ->
        [1] { $actions } está em curso lá
       *[other] { $actions } estão em curso lá
    }

# draft
exec_undo_held_running = { $title } não pode ser desfeita sozinha: { $other }, pedida depois dela e em execução agora, está a mudar o que ela fez; desfaça aquela primeiro

# draft
exec_undo_held_waiting = { $title } não pode ser desfeita sozinha: { $other }, pedida depois dela e à espera de ser executada, vai mudar o que ela fez; desfaça aquela primeiro

# draft
folders_not_private = { $path } não é só do utilizador

# draft
form_one_of_choices = { $field } é uma das suas escolhas

# draft
fs_folder_gone = Esta pasta foi eliminada ou já não está disponível.

# draft
fs_folder_trashed = Esta pasta foi movida para o Lixo.

# draft
fs_not_regular = não é um ficheiro comum

# draft
fs_sync_not_yet = Gravar diretamente numa unidade ainda não está disponível em { $system }

# draft
fs_taken = está a ser movido ou removido

# draft
fs_too_large = ficheiro demasiado grande

# draft
fs_volume_no_hidden = o seu volume não guarda marca de oculto

# draft
io_bad_name = o nome é demasiado longo, ou não é permitido lá

# draft
io_gone = já não está lá

# draft
io_not_folder = uma parte do seu caminho não é uma pasta

# draft
io_quota = a quota do disco esgotou-se

# draft
io_read_only = a unidade é só de leitura

# draft
io_share_gone = a partilha de rede desapareceu

# draft
io_too_large = o ficheiro é demasiado grande para essa unidade

# draft
keymap_command_description = O que as teclas executam, pelo nome como os comandos da paleta são registados: mkdir, ui.jump, tab.new. Vazio liberta as teclas

# draft
keymap_keys_description = Uma tecla com os seus modificadores, ou várias uma após outra: ctrl-shift-n, g h, shift-g

# draft
keymap_needs_keys = um atalho precisa das suas teclas

# draft
keymap_shortcuts = Os seus atalhos

# draft
keymap_shortcuts_description = Teclas que define, sobre as que o Skwir e os seus plugins definem.

# draft
keymap_shortcuts_description_more = Deixe o comando vazio para libertar uma tecla.

# draft
keymap_unknown_command = { $keys } executa { $command }, que não é o nome de nenhum comando (o plugin dele está ativado?)

# draft
keymap_where_description = Onde as teclas funcionam: vazio para qualquer lugar, pane para a lista de ficheiros, com condições como selection, single, dir, file, folder

# draft
locked_place_locked = { $volume } está bloqueado ou não ligado

# draft
name_quote_close = »

# draft
name_quote_open = «

# draft
notes_changed_since = as anotações de { $what } mudaram desde então, noutro lugar

# draft
notes_gone = { $name } já não está lá

# draft
notes_kept_nowhere = { $path }: o seu volume não guarda anotações, e nenhum armazenamento está definido para as guardar ao lado dele

# draft
notes_rate_description = Avaliar os itens dados, ou a seleção, de 1 a 5 estrelas, ou remover a sua avaliação com 0 (plano)

# draft
notes_rename_tag = mudar o nome da etiqueta { $tag } para { $to } em { $name }

# draft
notes_renamed_tag = mudou o nome da etiqueta { $tag } para { $to } em { $name }

# draft
op_all_in_trash = tudo isso está no Lixo

# draft
op_attributes_not_kept = manter etiquetas e outros atributos ao copiar: { $folder } não guarda atributos, e nada está definido para os guardar ao lado dele; desative { $setting } nas Definições para copiar sem eles

# draft
op_attributes_refused = manter etiquetas e outros atributos ao copiar: verifique se o destino guarda atributos estendidos e permite gravá-los, ou desative { $setting } nas Definições

# draft
op_batch_copying = { $transfer } a copiar { $count ->
        [one] { $count } item
       *[other] { $count } itens
    }

# draft
op_batch_link = { $path } é uma ligação

# draft
op_batch_read_short = { $read ->
        [one] { $path }: só foi possível ler { $read } byte de { $bytes }
       *[other] { $path }: só foi possível ler { $read } bytes de { $bytes }
    }

# draft
op_change_delete = eliminar { $path }

# draft
op_change_link = criar ligação { $link } -> { $target }

# draft
op_change_rename = mudar o nome { $from } -> { $to }

# draft
op_change_trash = mover para o Lixo { $path }

# draft
op_changed_after_copy = { $name } mudou depois de ser copiado para { $folder }: o seu original fica onde estava

# draft
op_entry_gone = { $name } já não está lá

# draft
op_entry_replaced = { $name } agora é outro ficheiro

# draft
op_foreign_folder = esta pasta pertence a outro utilizador e as suas permissões impediriam Desfazer de restaurar o seu conteúdo

# draft
op_holes_not_yet = Copiar um ficheiro com buracos (um ficheiro esparso) ainda não está disponível em { $system }

# draft
op_in_trash_already = { $name } já está no Lixo

# draft
op_in_trash_restore_first = { $name } está no Lixo: restaure-o primeiro

# draft
op_link_title = { $count ->
        [1] criar ligação para { $name } em { $folder }
       *[other] criar ligações para { $count } itens em { $folder }
    }

# draft
op_made_changed = { $name } mudou desde que foi criado: Desfazer deixa-o

# draft
op_made_companion_changed = { $companion } mudou desde que foi criado: Desfazer deixa-o a ele e a { $name }

# draft
op_mount_point = { $name } é onde uma unidade ou um remoto é montado: ejete em vez de eliminar

# draft
op_move_original_changed = { $name } ficou onde estava, mudado desde que foi movido: Desfazer deixa-o a ele e à sua cópia

# draft
op_moved_while_deleted = foi movido ou mudou de nome enquanto era eliminado

# draft
op_moves_nothing = este dispositivo (uma câmara ou um telemóvel) só aceita cópias gravadas diretamente nele: nada feito à parte pode ser movido para lá

# draft
op_name_control = um nome não pode conter um carácter de controlo

# draft
op_name_nul = um nome não pode conter um carácter NUL

# draft
op_no_longer_a_file = { $name } já não é um ficheiro

# draft
op_no_longer_a_link = { $name } já não é uma ligação

# draft
op_no_longer_empty = { $name } já não está vazio

# draft
op_no_longer_in_trash = { $name } já não está no Lixo

# draft
op_no_longer_there = { $name } já não está lá

# draft
op_no_record = { $name } não é o registo de um item do Lixo

# draft
op_no_trash_s = { $name } não nomeia nenhum item de uma pasta do lixo

# draft
op_no_trash_there = { $name } está numa pasta de rede que um programa monta, que não tem Lixo

# draft
op_not_a_file = { $name } não é um ficheiro

# draft
op_not_all_deleted = não foi possível eliminar { $name } por inteiro

# draft
op_not_in_trash = { $name } não está no Lixo

# draft
op_not_linked = não foi possível criar uma ligação para { $name } em { $folder }

# draft
op_not_renamed = não foi possível mudar o nome de { $name } para { $new }

# draft
op_not_trashed = não foi possível mover { $name } para o Lixo

# draft
op_original_stays = { $name } foi copiado por inteiro para { $folder }, mas o seu original não pôde ser todo removido

# draft
op_original_stays_path = { $path } foi copiado por inteiro para { $folder }, mas o seu original não pôde ser todo removido

# draft
op_place_taken_in_trash = outro { $name } tomou o seu lugar no Lixo

# draft
op_plan_steps_kind = um plano lista cada uma das suas etapas: `{ $kind }` não é nenhuma

# draft
op_read_short = { $read ->
        [one] só foi possível ler { $read } byte de { $bytes }
       *[other] só foi possível ler { $read } bytes de { $bytes }
    }

# draft
op_record_unread = não foi possível ler o registo { $name } do Lixo

# draft
op_record_unwritten = não foi possível gravar o registo { $name } do Lixo

# draft
op_refused_on_close = a sua unidade ou servidor recusou-o ao ser fechado

# draft
op_renames_duplicate = vários itens passariam a chamar-se { $path }

# draft
op_spellings_undistinguished = não foi possível distinguir as grafias das ligações físicas deste ficheiro

# draft
op_stopped_being_read = o ficheiro deixou de ser lido

# draft
op_swap_windows = O Windows não consegue trocar dois nomes numa etapa

# draft
op_there_again = { $name } está lá de novo: mude-lhe o nome ou mova-o primeiro

# draft
op_time_not_given = não foi possível dar a { $path } a sua hora

# draft
op_too_large_fat = uma unidade formatada em FAT não guarda um ficheiro de { $size } ou mais

# draft
op_too_large_for_fat = { $name } é demasiado grande para { $folder }: uma unidade formatada em FAT não guarda um ficheiro de { $size } ou mais

# draft
op_too_many_entries = contém demasiados itens para ser listado

# draft
op_trash_copy_not_removed = a cópia de { $name } no Lixo não pôde ser toda removida

# draft
op_trash_folder_gone = a pasta do Lixo em que { $name } estava desapareceu

# draft
op_trash_unread = não foi possível ler o Lixo: { $error }

# draft
op_trash_unread_context = não foi possível ler o Lixo

# draft
op_would_stay_in_trash = { $name } ficaria no Lixo

# draft
op_write_new_no_content = o que devia conter já não é conhecido

# draft
op_write_new_waiting = Nada é colado até escolher.

# draft
op_write_new_went_missing = { $name } desapareceu enquanto era criado

# draft
orders_dialog_order_state = A ordem em que as janelas que respondem aos diálogos de outros programas listam ficheiros, a última deixada (ADR-145): { $fields }

# draft
orders_kept = As ordens que os locais lembram (ADR-132), cada uma { $fields }: mostrada assim em todos os painéis

# draft
orders_kept_dialogs = As ordens que os locais lembram nas janelas que respondem aos diálogos de outros programas (ADR-145), cada uma { $fields }: à parte das que as janelas do utilizador lembram

# draft
orders_window_order_state = A ordem em que as janelas que o Skwir abre por si listam os ficheiros, a última que o utilizador escolheu numa das suas (ADR-130): { $fields }

# draft
permissions_names_private = isto nomeia uma pasta privada, que o Skwir mantém longe dos agentes (Definições, Privacidade)

# draft
permissions_reaches_machine = procurar { $path } faria o sistema alcançar outra máquina, o que um agente não pode fazer sem ser pedido: o utilizador abre-o no Skwir primeiro

# draft
permissions_read = lê o que os ficheiros contêm

# draft
permissions_write = altera ficheiros

# draft
playing_not_answering = o leitor não está a responder

# draft
playing_nothing = nada está a ser reproduzido

# draft
playing_now = O que está a ser reproduzido

# draft
playing_now_description = A faixa que está a ser reproduzida, o seu estado e onde vai, ou null

# draft
playing_request = Comandar o leitor

# draft
playing_request_description = Pedir ao que está a ser reproduzido para reproduzir, pausar, parar, ir para a faixa seguinte ou a anterior, avançar, mudar o seu volume ou a sua velocidade, escolher o áudio ou as legendas de um filme ou mostrá-lo em ecrã inteiro; é executado quando o leitor despertar de novo

# draft
plugins_answer_description = A resposta à pergunta que o Skwir faz uma vez: manter todos os grupos de plugins ativados, ou só o essencial; o que versões posteriores acrescentarem segue

# draft
plugins_ask = O Skwir tem muitas funcionalidades, todas ativadas agora. Manter todas, ou começar pelo essencial? Pode mudar isto a qualquer momento em Definições › Plugins.

# draft
plugins_essentials_always = O Essencial não tem interruptor: os seus plugins estão sempre ativados

# draft
plugins_essentials_kept = Tudo menos o essencial está desativado. As etiquetas permanecem nos seus ficheiros, e um grupo reativado volta como estava.

# draft
plugins_group_documents_line = Ler PDFs, ficheiros de escritório, livros, banda desenhada, Markdown, tabelas, ficheiros de dados, e-mails e tipos de letra no painel de pré-visualização, e imprimi-los

# draft
plugins_group_essentials_line = Navegar, pesquisar, copiar, mover, mudar o nome, mover para o Lixo e abrir ficheiros; arquivos; miniaturas de imagens

# draft
plugins_group_finding_line = Ir para as pastas que usa, uma linha do tempo, uso do disco, pesquisas respondidas por um índice

# draft
plugins_group_maps_models_line = Trilhos de GPS em mapas, modelos 3D e impressões, placas de circuito

# draft
plugins_group_media_line = Reproduzir músicas e filmes no painel de pré-visualização, com as teclas multimédia do ambiente

# draft
plugins_group_remote_line = Servidores, nuvens remotas, telemóveis e câmaras como pastas

# draft
plugins_group_tags_notes_line = Etiquetar, avaliar e comentar ficheiros, como as aplicações de fotos e o TagSpaces fazem, e dar ícones próprios às pastas

# draft
plugins_group_tools_line = Um terminal sob os painéis, comandos e ações personalizadas, mudança de nomes em massa, a Prateleira, Git, somas de verificação, hexadecimal, cópias menores, teclas do Vim, agentes e scripts

# draft
plugins_groups_description = Cada grupo de plugins com o seu interruptor, quantos dos seus plugins estão ativados, se é novo, e quais dos auxiliares do Skwir lhe faltam

# draft
plugins_list_description = Cada plugin com o seu título, descrição, grupo, se está ativado (`enabled`: a sua própria marca e o interruptor do seu grupo), a sua marca (`ticked`), o interruptor do seu grupo (`group_enabled`) e se esta versão é a primeira a tê-lo (`new`)

# draft
plugins_not_saved = A escolha do plugin não foi guardada: { $error }

# draft
plugins_set_enabled_description = Marcar um plugin como ativado ou desativado em tempo de execução e lembrar a escolha; só fica ativado enquanto o seu grupo também estiver (`plugins.set_group`); com a janela aberta, a conclusão é sinalizada por um despertar e `plugins.list`

# draft
plugins_set_group_description = Alternar um grupo de plugins e lembrar a escolha: os seus plugins marcados são ativados com ele, e todos desativados sem ele; cada um mantém a sua própria marca

# draft
properties_shared_permissions = Permissões partilhadas

# draft
reference_any = Qualquer carácter

# draft
reference_range = Um neste intervalo

# draft
registry_compress = Comprimir

# draft
registry_group_saved = Guardados

# draft
registry_group_skwir_tabs = Separadores do Skwir

# draft
registry_group_tabs = Separadores

# draft
secrets_unread = Não foi possível ler de novo a frase-passe da memória que a guarda: escreva-a outra vez

# draft
settings_apart_own = { $file ->
        [state] o estado da janela, não uma definição: o Skwir lê o seu, no seu ficheiro de estado, nunca este
       *[data] o que cria no Skwir (pesquisas guardadas, etiquetas fixadas, cores das etiquetas), não uma definição: o Skwir lê o seu, no seu ficheiro de dados, nunca este
    }

# draft
settings_apart_until = { $file ->
        [state] o estado da janela, não uma definição: lido daqui só até o Skwir guardar o seu, no seu ficheiro de estado
       *[data] o que cria no Skwir (pesquisas guardadas, etiquetas fixadas, cores das etiquetas), não uma definição: lido daqui só até o Skwir guardar o seu, no seu ficheiro de dados
    }

# draft
settings_apply = Guardar definições

# draft
settings_apply_description = Mudar preferências, cada chave com o texto que a sua linha em Definições aceita; todas são guardadas, ou nenhuma

# draft
settings_check = Verificar definições

# draft
settings_check_description = Verificar um ficheiro de definições, ou definições dadas como uma tabela, contra as definições que esta compilação do Skwir declara: falha com o que está errado (um valor que uma definição não aceita, uma chave que nenhuma definição tem), e anota as chaves de donos que não conhece

# draft
settings_check_not_settings = não são definições: { $error }

# draft
settings_check_one = dê um ficheiro ou definições, um deles

# draft
settings_close_split_description = Que painel sai quando fecha a divisão com Dividir ou F3.

# draft
settings_close_split_description_more = Outro mantém o painel em que está. Ativo fecha-o e mantém o outro. Direita fecha sempre o painel da direita, ou o de baixo quando os painéis estão empilhados.

# draft
settings_delete_asks = Perguntar antes de eliminar permanentemente

# draft
settings_delete_asks_description = Eliminar permanentemente, Delete no Lixo e Esvaziar o Lixo perguntam antes, listando o que eliminam.

# draft
settings_delete_asks_description_more = Desligue isto para eliminar de imediato: o que é eliminado permanentemente não pode ser desfeito. Delete numa pasta de rede, que não tem Lixo, pergunta de qualquer forma.

# draft
settings_drop_asks = Perguntar o que fazem os ficheiros largados

# draft
settings_drop_asks_description = Os ficheiros largados numa pasta sem nenhuma tecla premida abrem um menu: mover, copiar ou criar ligações para eles lá.

# draft
settings_drop_asks_description_more = Desligue isto para os mover dentro de uma unidade e os copiar para outra. Shift move, Ctrl copia e Ctrl+Shift cria ligações, de qualquer forma.

# draft
settings_encrypted_previews = Pré-visualizações de unidades encriptadas

# draft
settings_encrypted_previews_description = Como o Skwir guarda as miniaturas e pré-visualizações de uma unidade ou cofre encriptado, para que ninguém as veja aqui enquanto estiver bloqueado.

# draft
settings_encrypted_previews_description_more = Com a chave na unidade, é gravado nela um pequeno ficheiro oculto; no seu porta-chaves, nada é gravado na unidade. Não protegidas: as miniaturas e os nomes dos ficheiros podem ser vistos aqui enquanto a unidade estiver bloqueada.

# draft
settings_encrypted_previews_keyring = Chave no meu porta-chaves

# draft
settings_encrypted_previews_of = As unidades encriptadas cujas pré-visualizações são guardadas de outra forma, pelo seu identificador

# draft
settings_encrypted_previews_warning = As miniaturas de unidades encriptadas e os nomes dos seus ficheiros podem ser lidos neste computador enquanto as unidades estiverem bloqueadas.

# draft
settings_expected_records = esperada uma lista de registos: { $error }

# draft
settings_field_range = { $title }: escreva um número inteiro de { $min } a { $max }

# draft
settings_field_secret = { $title } é guardado no porta-chaves, não nas definições

# draft
settings_file_invalid = { $path } não é válido ({ $problem }): nada é guardado por cima dele até ser corrigido

# draft
settings_folder_names_description = Desktop, Documents, Downloads e as outras pastas que o seu sistema cria são mostradas como o Explorador de Ficheiros ou o Finder as mostra, no idioma do seu sistema.

# draft
settings_folders_first_description = Listar pastas antes dos ficheiros, cada grupo ordenado entre si.

# draft
settings_folders_first_description_more = Desligado, são ordenados juntos: por data de modificação, o mais novo vem primeiro, pasta ou ficheiro. Por tamanho, as pastas, que não são pesadas, contam como se não tivessem nenhum.

# draft
settings_hidden_place = Onde ficam os ficheiros ocultos

# draft
settings_hidden_place_description = Listar os ficheiros e pastas ocultos entre os demais, antes ou depois deles, seja qual for a ordenação.

# draft
settings_hidden_place_description_more = Com Pastas primeiro, as pastas ocultas ficam antes ou depois das outras pastas, e os ficheiros ocultos antes ou depois dos outros ficheiros. Uma pasta que se lembra da sua ordem mantém a sua.

# draft
settings_invalid_key = chave de definição inválida

# draft
settings_keep_attributes_description = As cópias levam as etiquetas, a avaliação, o comentário e a origem da transferência da sua fonte.

# draft
settings_language_description_more = Automático fala o primeiro dos idiomas do seu sistema para o qual o Skwir foi traduzido, senão inglês; uma tradução ainda em rascunho di-lo. Um idioma listado como incompleto só é falado se o escolher, com o que lhe falta em inglês. Os agentes e os scripts são respondidos em inglês seja qual for a sua escolha.

# draft
settings_language_draft = { $language } — rascunho, { $reviewed }% revisto

# draft
settings_language_incomplete = { $language } — incompleto, { $translated }% traduzido, { $reviewed }% revisto

# draft
settings_language_self = Português (Portugal)

# draft
settings_managed = { $key } é gerido pelos seus comandos donos

# draft
settings_new_windows_keep_order_description = Uma janela que o Skwir abre por si, ao iniciar ou para outro programa, lista os ficheiros na ordem que escolheu por último: a ordenação, os grupos e se os ficheiros ocultos são mostrados.

# draft
settings_new_windows_keep_order_description_more = Desligado, essa janela lista-os por nome, sem grupos, e esconde os ficheiros ocultos. Uma janela que abre a partir de um painel adota a ordem desse painel de qualquer forma, uma pasta que se lembra da sua ordem mostra a sua, e as janelas e os separadores reabertos ao iniciar voltam cada um como estava.

# draft
settings_no_such = essa definição não existe

# draft
settings_not_file_value = não é um valor que um ficheiro guarde: { $error }

# draft
settings_range = escreva um número inteiro de { $min } a { $max }

# draft
settings_read_only = o { $file ->
        [state] ficheiro de estado
        [data] ficheiro de dados
       *[settings] ficheiro de definições
    } é só de leitura, por isso a mudança não é mantida

# draft
settings_read_only_link = o ficheiro de definições é uma ligação para um que não pode ser gravado (o do Home Manager, por exemplo), por isso a mudança não é mantida: mude-a onde é declarada

# draft
settings_read_only_link_apart = o { $file ->
        [state] ficheiro de estado
       *[data] ficheiro de dados
    } é uma ligação para um que não pode ser gravado, por isso a mudança não é mantida

# draft
settings_record_needs_id = todos os registos precisam de um id

# draft
settings_records_repeat_id = dois registos partilham o id { $id }: as Definições dão outro ao posterior, mantido quando a lista voltar a ser mudada lá

# draft
settings_records_share_id = dois registos partilham o id { $id }

# draft
settings_renamed = agora { $new }: o Skwir move-o para lá

# draft
settings_save_did_not_run = a gravação das definições não foi executada

# draft
settings_saving_already = as definições já estão a ser guardadas

# draft
settings_section_deleting = Eliminação

# draft
settings_section_drag_and_drop = Arrastar e largar

# draft
settings_section_grid = Grelha

# draft
settings_section_spreadsheets = Folhas de cálculo

# draft
settings_section_tabs = Separadores

# draft
settings_show_companions = Mostrar ficheiros companheiros

# draft
settings_show_companions_description = Com os ficheiros ocultos mostrados, listar também os ficheiros que guardam as anotações de outro ficheiro ao lado dele: os ficheiros ._ de um Mac, os sidecars XMP e do TagSpaces.

# draft
settings_show_companions_description_more = As Propriedades listam os companheiros de um ficheiro de qualquer forma.

# draft
settings_startup_folder_description_more = Deixe vazio para a sua pasta pessoal.

# draft
settings_startup_last = As janelas e os separadores deixados abertos

# draft
settings_unknown = definição desconhecida: { $key }

# draft
settings_unreadable_kept = { $file ->
        [data] As suas pesquisas guardadas, etiquetas fixadas e cores das etiquetas não puderam ser lidas ({ $why }), por isso o Skwir iniciou sem elas, e não guarda nada lá até { $path } ser corrigido ou removido ({ $error }).
       *[settings] As suas definições não puderam ser lidas ({ $why }), por isso o Skwir iniciou com as suas predefinições, e não guarda nada lá até { $path } ser corrigido ou removido ({ $error }).
    }

# draft
settings_unreadable_set_aside = { $file ->
        [data] As suas pesquisas guardadas, etiquetas fixadas e cores das etiquetas não puderam ser lidas ({ $why }), por isso o Skwir iniciou sem elas. O ficheiro foi posto de lado como { $aside }.
       *[settings] As suas definições não puderam ser lidas ({ $why }), por isso o Skwir iniciou com as suas predefinições. O ficheiro foi posto de lado como { $aside }.
    }

# draft
settings_unreadable_unsaved = { $file ->
        [data] As suas pesquisas guardadas, etiquetas fixadas e cores das etiquetas não puderam ser lidas ({ $why }), por isso o Skwir iniciou sem elas, e não guarda nada lá desta vez.
       *[settings] As suas definições não puderam ser lidas ({ $why }), por isso o Skwir iniciou com as suas predefinições, e não guarda nada lá desta vez.
    }

# draft
settings_users_alone = só o utilizador altera { $setting }, nas Definições do Skwir

# draft
shrink_note_date_not_kept = A sua data não pôde ser mantida, por isso foi omitida.

# draft
shrink_note_date_part_unread = Parte da sua data não pôde ser lida, por isso foi omitida.

# draft
shrink_note_exif_unread = O seu EXIF não pôde ser lido, por isso a sua data foi omitida.

# draft
shrink_note_pixels_as_stored = Os seus píxeis foram mantidos como armazenados, endireitados pelo seu EXIF como antes.

# draft
shrink_note_pixels_kept = Os seus píxeis foram mantidos como estavam: gravados de novo, saíram maiores.

# draft
shrink_note_profile_left_out = O seu perfil de cor foi omitido: não serve para as cores em que a cópia é gravada, que podem parecer diferentes.

# draft
shrink_note_protected = está protegido por uma palavra-passe, que uma cópia menor não manteria

# draft
shrink_note_put_back = as suas imagens reduzidas pareciam diferentes numa cópia e foram repostas como estavam, o que o deixou sem redução

# draft
shrink_note_signed = está assinado, e uma cópia menor quebraria a sua assinatura

# draft
shrink_note_signed_rights = carrega direitos que o seu autor assinou (para o preencher e guardar no Adobe Reader), que uma cópia menor quebraria

# draft
shrink_note_still_unlike = uma cópia feita ainda parecia diferente dele com as suas imagens repostas, por isso nenhuma foi mantida

# draft
shrink_note_unlike = uma cópia feita parecia diferente dele além das suas imagens, por isso nenhuma foi mantida

# draft
shrink_screen = Ecrã

# draft
sort_phrase_deleted = data de eliminação

# draft
sort_title_accessed = Acedido

# draft
sort_title_deleted = Eliminado

# draft
suggest_reading = Queria dizer

# draft
suggest_saved = Pesquisas guardadas

# draft
suggest_tabs = Separadores abertos

# draft
sys_group_not_yet = Mudar o grupo de um ficheiro ainda não está disponível em { $system }

# draft
sys_now_a_link = agora é uma ligação

# draft
sys_now_another_file = agora é outro ficheiro

# draft
sys_swap_windows = O Windows não consegue trocar dois nomes numa etapa

# draft
sys_trash_refused = mover para o Lixo { $path }: { $error }

# draft
sys_write_through_not_yet = Gravar diretamente numa unidade ainda não está disponível em { $system }

# draft
tabs_close = Fechar separador

# draft
tabs_close_description = Fechar um separador (o mostrado, por predefinição); a notificação oferece Desfazer. O último separador de uma janela fecha a janela enquanto outra estiver aberta; o último separador da última janela fica (o Ctrl+W da própria janela fecha a janela)

# draft
tabs_close_window_description = Fechar uma janela (a ativa, por predefinição) e os seus separadores, que Reabrir separador fechado traz de volta; a última janela só fecha pelo próprio botão de fechar ou por Sair

# draft
tabs_closed = Separador { $title } fechado

# draft
tabs_go_to_family = Ir para um separador

# draft
tabs_last = Último separador

# draft
tabs_last_tabs = Os separadores mostrados quando a janela foi fechada pela última vez, antes de haver janelas

# draft
tabs_last_window = A última janela fecha com o seu botão de fechar ou Sair

# draft
tabs_last_windows = As janelas mostradas por último e os seus separadores

# draft
tabs_list = Listar separadores

# draft
tabs_list_description = Os separadores por ordem, janela após janela: a janela, os painéis, os seus locais, que painel está ativo e se a sua janela o mostra

# draft
tabs_list_windows_description = As janelas: os separadores de cada uma, o separador que mostra, e qual está ativa

# draft
tabs_move = Mover separador

# draft
tabs_move_description = Pôr um separador noutra posição, ou movê-lo por etapas; ou movê-lo para outra janela, ou uma nova

# draft
tabs_move_family = Mover o separador

# draft
tabs_move_left = Mover o separador para a esquerda

# draft
tabs_move_right = Mover o separador para a direita

# draft
tabs_move_to_window = Mover o separador para uma nova janela

# draft
tabs_new = Novo separador

# draft
tabs_new_description = Abrir um separador que mostra um local, ou o que o painel mostra; mostrado de imediato a menos que `show` seja false

# draft
tabs_new_window_description = Abrir uma janela que mostra um local, ou o que o painel mostra, moldada como a janela do painel; torna-se a janela ativa

# draft
tabs_next = Separador seguinte

# draft
tabs_no_tab = não existe esse separador

# draft
tabs_nothing_for_tab = o painel não mostra nada para abrir num separador

# draft
tabs_nothing_for_window = o painel não mostra nada para abrir numa janela

# draft
tabs_nth = Separador { $number }

# draft
tabs_only_folders = Só pastas e locais abrem num separador ou numa janela

# draft
tabs_open = Abrir em novo separador

# draft
tabs_open_description = Abrir cada pasta selecionada num separador próprio, atrás do separador mostrado; os ficheiros não abrem em separadores

# draft
tabs_open_window_description = Abrir cada pasta selecionada numa janela própria, moldada como a do painel; os ficheiros não abrem em janelas

# draft
tabs_previous = Separador anterior

# draft
tabs_reopen = Reabrir separador fechado

# draft
tabs_reopen_description = Abrir de novo o separador ou a janela fechados por último, ou o que um fechamento relatou, com o seu histórico

# draft
tabs_select = Mostrar separador

# draft
tabs_select_description = Mostrar um separador: por id, ou entre os separadores da janela ativa por posição (negativa a partir da direita) ou por etapas a partir do mostrado

# draft
tabs_sleep = Libertar a memória dos separadores ocultos

# draft
tabs_sleep_description = Um separador que não está a ver larga a sua lista de ficheiros e lista-a de novo quando mostrado.

# draft
tabs_sleep_description_more = O que uma pesquisa ou a vista Uso encontrou é guardado durante dez minutos. Desligue isto para manter todos os separadores listados e atualizados, o que usa mais memória e trabalho em segundo plano.

# draft
tabs_which_window = que janela: `window` é necessário

# draft
tabs_window_one_tab = essa janela tem um só separador

# draft
topic_files = Ficheiros

# draft
topic_tabs = Separadores e painéis

# draft
topic_view = Vistas e painéis

# draft
trash_op_mounted_remote = uma pasta de rede que um programa monta não tem Lixo: elimine-o em vez disso

# draft
trash_op_no_home = não há pasta pessoal para o seu Lixo

# draft
trash_op_share_refused = a partilha de rede não tem um Lixo que possa usar: elimine-o em vez disso

# draft
trash_op_top = o topo de um sistema de ficheiros não pode ir para o Lixo

# draft
vcs_holds_new = Contém ficheiros novos

# draft
volumes_server_gone = O servidor que contém esta pasta foi desligado. A pasta aparece aqui de novo assim que for ligado.

# draft
workspace_no_tab = não existe esse separador

# draft
workspace_tab_alone = o separador está sozinho na sua janela

# draft
workspace_tab_there = o separador já está nessa janela

# draft
op_trash_holds_another = o Lixo agora tem outro { $name }

# draft
op_trash_needs_access = O Skwir precisa do Acesso total ao disco para ler o Lixo: ative-o para o Skwir nas Definições do Sistema e abra o Skwir de novo

# draft
op_end_move_changed = { $name } mudou depois de ser cortado: fica onde está

# draft
op_end_move_left = { $count ->
        [one] Um item em { $name } mudou depois de ser cortado: fica lá
       *[other] { $count } itens em { $name } mudaram depois de serem cortados: ficam lá
    }

# draft
settings_section_hidden = Ficheiros ocultos

# draft
remembered_a_volume = um disco ou uma imagem de disco encriptados

# draft
remembered_agent_asks = Um agente pede para esquecer { $opens ->
        [volume] a frase-passe
       *[other] a palavra-passe
    } que o Skwir guarda para { $what }

# draft
remembered_forget_consequence = É removida do seu porta-chaves, e o Skwir não a pode recuperar: ser-lhe-á pedida de novo da próxima vez que for necessária.

# draft
remembered_forget_question = Esquecer { $opens ->
        [volume] a frase-passe
       *[other] a palavra-passe
    } que o Skwir guarda para { $what }?

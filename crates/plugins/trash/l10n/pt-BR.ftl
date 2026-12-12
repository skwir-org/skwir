# Catálogo de português (Brasil) do skwir-plugin-trash, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
trash_empty = A Lixeira está vazia

# draft
trash_empty_all = Esvaziar a Lixeira

# draft
trash_empty_all_description = Excluir definitivamente todos os arquivos da Lixeira (plano, irreversível)

# draft
trash_empty_detail = Arquivos movidos para a Lixeira ficam aqui até ela ser esvaziada: restaure-os pelo menu.

# draft
trash_empty_menu = Esvaziar a Lixeira…

# draft
trash_empty_title = esvaziar a Lixeira

# draft
trash_folder_empty = Esta pasta está vazia

# draft
trash_folder_empty_detail = Nada do que ela continha restou na Lixeira.

# draft
trash_list = Listar a Lixeira

# draft
trash_list_description = Retornar os arquivos da Lixeira: o nome de cada um, de onde veio, onde está e quando foi colocado lá

# draft
trash_move_title = mover para a Lixeira

# draft
trash_plugin_description = A Lixeira como local: restaure seus arquivos, exclua-os definitivamente, esvazie-a

# draft
trash_plugin_title = Lixeira

# draft
trash_put = Colocar na Lixeira

# draft
trash_put_description = Mover arquivos para a Lixeira (plano): a seleção de um painel, ou os itens informados (arquivos arrastados para a Lixeira)

# draft
trash_restore = Restaurar da Lixeira

# draft
trash_restore_description = Devolver os arquivos da Lixeira ao lugar de onde vieram (plano): a seleção do painel da Lixeira, ou os itens informados

# draft
trash_restore_title = restaurar da Lixeira

# draft
# noun
trash_title = Lixeira
    .gender = feminine
    .definite = a Lixeira
    .de = da Lixeira
    .em = na Lixeira

# draft
trash_allow = Permitir que o Skwir mostre a Lixeira

# draft
trash_allow_description = Abrir a página Acesso Total ao Disco dos Ajustes do Sistema, onde um Mac permite que o Skwir leia a Lixeira

# draft
trash_empty_locked = { $count ->
        [one] Um item está bloqueado: ele também é excluído.
       *[other] { $count } itens estão bloqueados: eles também são excluídos.
    }

# draft
trash_needs_access = O Skwir precisa de Acesso Total ao Disco para mostrar a Lixeira. Ative-o para o Skwir nos Ajustes do Sistema e abra o Skwir de novo.

# draft
trash_open_privacy = Abrir Ajustes de Privacidade

# draft
trash_origin_unknown = { $count ->
        [one] Não se sabe de onde { $name } veio: arraste-o para fora da Lixeira até onde quiser.
       *[other] Não se sabe de onde vieram { $count } destes arquivos: arraste-os para fora da Lixeira até onde quiser.
    }

# draft
trash_allow_failed = Não foi possível abrir os Ajustes do Sistema: { $error }

# draft
trash_empty_left = { $count ->
        [one] Um item fica, pois só um administrador pode removê-lo: esvazie a Lixeira no Finder para removê-lo.
       *[other] { $count } itens ficam, pois só um administrador pode removê-los: esvazie a Lixeira no Finder para removê-los.
    }

# draft
trash_empty_locked_left = Os itens bloqueados também são excluídos. { $count ->
        [one] Um item fica, pois só um administrador pode removê-lo: esvazie a Lixeira no Finder para removê-lo.
       *[other] { $count } itens ficam, pois só um administrador pode removê-los: esvazie a Lixeira no Finder para removê-los.
    }

# draft
trash_only_left = Só um administrador pode remover o que a Lixeira contém: esvazie-a no Finder para removê-lo.

# Catálogo de português (Brasil) de edit-as-buffer, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
edit_as_buffer_command = Editar como texto…

# draft
edit_as_buffer_command_description = Abrir a listagem em $EDITOR; salvar propõe um plano para revisão

# draft
edit_as_buffer_duplicate_handle = linha { $line }: o identificador { $handle } aparece duas vezes

# draft
edit_as_buffer_duplicate_target = `{ $name }` é o destino de várias linhas

# draft
edit_as_buffer_editor_exited = o editor saiu com { $status }

# draft
edit_as_buffer_editor_failed = o editor falhou

# draft
edit_as_buffer_empty_name = um nome não pode ser vazio

# draft
edit_as_buffer_failed = editar como texto: { $error }

# draft
edit_as_buffer_header = # Skwir: edite esta listagem, salve e saia.
    #   alterar um nome            -> renomear
    #   apagar uma linha           -> mover para a lixeira
    #   nome com uma barra         -> mover para essa pasta (criada se preciso)
    #   linha nova terminando em / -> nova pasta
    # Mantenha o número no início de cada linha. A ordem não importa.
    # Em nomes, \\ é uma barra invertida e \xHH um byte cru (\x0a uma quebra de
    # linha, \x20 um espaço em qualquer das pontas).

# draft
edit_as_buffer_invalid_name = linha { $line }: nome inválido `{ $name }`: { $reason }

# draft
edit_as_buffer_menu = Editar como texto…

# draft
edit_as_buffer_new_file = linha { $line }: arquivos novos não são aceitos (`{ $name }`); termine a linha com / para uma pasta

# draft
edit_as_buffer_no_changes = editar como texto: nenhuma alteração

# draft
edit_as_buffer_no_pane = painel inexistente

# draft
edit_as_buffer_not_yet = Editar nomes em um editor ainda não está disponível em { $system }

# draft
edit_as_buffer_nothing_open = o painel não tem nenhum local aberto

# draft
edit_as_buffer_outside = um caminho precisa ficar dentro desta pasta

# draft
edit_as_buffer_plan = editar { $folder }

# draft
edit_as_buffer_plugin_description = Editar a listagem no seu editor; a diferença vira um plano para revisão

# draft
edit_as_buffer_plugin_title = Editar como texto

# draft
edit_as_buffer_taken = linha { $line }: `{ $name }` já existe

# draft
edit_as_buffer_unknown_handle = linha { $line }: identificador desconhecido { $handle }

# draft
edit_as_buffer_unreadable = não é possível ler o buffer editado

# Catálogo de português (Portugal) de edit-as-buffer, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
edit_as_buffer_command_description = Abrir a listagem em $EDITOR; guardar propõe um plano para revisão

# draft
edit_as_buffer_header = # Skwir: edite esta listagem, guarde e saia.
    #   alterar um nome            -> mudar o nome
    #   apagar uma linha           -> mover para o Lixo
    #   nome com uma barra         -> mover para essa pasta (criada se preciso)
    #   linha nova terminada em /  -> nova pasta
    # Mantenha o número no início de cada linha. A ordem não importa.
    # Em nomes, \\ é uma barra invertida e \xHH um byte cru (\x0a uma quebra de
    # linha, \x20 um espaço em qualquer das pontas).

# draft
edit_as_buffer_new_file = linha { $line }: ficheiros novos não são aceites (`{ $name }`); termine a linha com / para uma pasta

# draft
edit_as_buffer_not_yet = Editar nomes num editor ainda não está disponível em { $system }

# draft
edit_as_buffer_outside = um caminho tem de ficar dentro desta pasta

# draft
edit_as_buffer_plugin_description = Editar a listagem no seu editor; a diferença torna-se um plano para rever

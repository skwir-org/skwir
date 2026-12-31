# Catálogo de português (Brasil) de notes-sync, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
notes_sync_add = Adicionar pasta

# draft
notes_sync_agree = As anotações de { $folder } e as de seu arquivo de anotações coincidem

# draft
notes_sync_agree_many = As anotações de { $count } pastas e as de seus arquivos de anotações coincidem

# draft
notes_sync_cancelled = parou antes do fim

# draft
notes_sync_changed_since = { $file } mudou desde que foi lido: sincronize de novo

# draft
notes_sync_command = Sincronizar anotações

# draft
notes_sync_command_description = Mesclar as anotações de uma pasta listada em notes-sync.folders (pelo seu `id`, ou de todas) com seu arquivo de anotações, contando as mudanças de cada anotação, em relação à última sincronização desta máquina: um plano que define as anotações dos arquivos daqui que mudam e depois escreve o arquivo de anotações

# draft
notes_sync_decided_here = { $count ->
        [one] A avaliação ou o comentário de { $count } arquivo foi mudado aqui e em outra máquina: a versão desta máquina é mantida.
       *[other] As avaliações ou os comentários de { $count } arquivos foram mudados aqui e em outra máquina: as versões desta máquina são mantidas.
    }

# draft
notes_sync_file = Arquivo de anotações

# draft
notes_sync_file_description = O arquivo que guarda as anotações dela, criado na primeira sincronização: em uma pasta que suas outras máquinas alcançam

# draft
notes_sync_file_gone = { $file } não está lá, embora esta pasta tenha sido sincronizada com ele: conecte o servidor ou a unidade onde ele fica. Para começar de novo, tire a pasta da lista e adicione-a outra vez.

# draft
notes_sync_file_shared = { $file } é o arquivo de anotações de várias pastas: dê a cada uma o seu, em Configurações › Etiquetas e anotações

# draft
notes_sync_file_unread = { $file } não pôde ser lido: { $error }

# draft
notes_sync_file_wrong = { $file }: { $reason }

# draft
notes_sync_folder = Pasta

# draft
notes_sync_folder_description = A pasta cujos arquivos têm as anotações guardadas, incluindo tudo o que está dentro dela

# draft
notes_sync_folder_gone = a pasta que contém { $file } não está lá: conecte o servidor ou a unidade onde ela fica e sincronize de novo

# draft
notes_sync_folders = Anotações guardadas em um arquivo

# draft
notes_sync_folders_description = As etiquetas, avaliações e comentários de cada pasta, guardados em um arquivo de anotações que suas outras máquinas também alcançam.

# draft
notes_sync_folders_more = Guarde-o em uma pasta que uma ferramenta de sincronização compartilha, na pasta de um servidor ou em uma cópia git. Sincronizar o mescla com as anotações dos próprios arquivos, aqui e em cada máquina.

# draft
notes_sync_later = { $file } foi escrito por uma versão mais recente do Skwir: atualize o Skwir para sincronizá-lo

# draft
notes_sync_no_folder = Nenhuma pasta { $id } tem suas anotações em um arquivo de anotações

# draft
notes_sync_no_header = não é um arquivo de anotações do Skwir

# draft
notes_sync_none = Nenhuma pasta tem suas anotações guardadas em um arquivo de anotações: adicione uma em Configurações › Etiquetas e anotações

# draft
notes_sync_not_utf8 = não é texto UTF-8

# draft
notes_sync_note_two = { $first } { $second }

# draft
notes_sync_plugin_description = As etiquetas, avaliações e comentários de uma pasta guardados em um arquivo de anotações onde você escolher (uma pasta sincronizada, a pasta de um servidor, uma cópia git), mesclados com os dos arquivos quando você sincroniza

# draft
notes_sync_plugin_title = Anotações em várias máquinas

# draft
notes_sync_put_back_did = restaurou { $file } como estava

# draft
notes_sync_put_back_will = restaurar { $file } como estava

# draft
notes_sync_retag_did = deu a { $name } as etiquetas { $tags } e tirou { $gone }

# draft
notes_sync_retag_will = dar a { $name } as etiquetas { $tags } e tirar { $gone }

# draft
notes_sync_root_encrypted = { $folder } está em uma unidade criptografada ou em um cofre: um arquivo de anotações guardaria sem criptografia os nomes e as anotações dos arquivos dela

# draft
notes_sync_root_not_read = { $folder } não pôde ser lida: { $error }

# draft
notes_sync_root_private = { $folder } é privada: nada nela é lido

# draft
notes_sync_set_already = { $name } já tinha as anotações sincronizadas

# draft
notes_sync_set_did = definiu as anotações de { $name } como sincronizadas

# draft
notes_sync_set_will = definir as anotações de { $name } como sincronizadas

# draft
notes_sync_sync_now = Sincronizar agora

# draft
notes_sync_task = Sincronização das anotações de { $folder }

# draft
notes_sync_task_many = Sincronização das anotações de { $count } pastas

# draft
notes_sync_title = sincronizar as anotações de { $folder }

# draft
notes_sync_title_many = sincronizar as anotações de { $count } pastas

# draft
notes_sync_unnamed = { $count ->
        [one] { $count } nome não é texto UTF-8: um arquivo de anotações não consegue guardar as anotações dele.
       *[other] { $count } nomes não são texto UTF-8: um arquivo de anotações não consegue guardar as anotações deles.
    }

# draft
notes_sync_unread = { $count ->
        [one] As anotações de { $count } arquivo não puderam ser lidas: ficam como estão.
       *[other] As anotações de { $count } arquivos não puderam ser lidas: ficam como estão.
    }

# draft
notes_sync_untag_did = tirou de { $name } as etiquetas { $tags }

# draft
notes_sync_untag_will = tirar de { $name } as etiquetas { $tags }

# draft
notes_sync_write_did = guardou as anotações de { $folder } em { $file }

# draft
notes_sync_write_will = guardar as anotações de { $folder } em { $file }

# draft
notes_sync_wrong_line = a linha { $line } não contém as anotações de um arquivo

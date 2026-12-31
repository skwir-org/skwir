# Catálogo de português (Portugal) de notes-sync, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
notes_sync_agree = As anotações de { $folder } e as do seu ficheiro de anotações coincidem

# draft
notes_sync_agree_many = As anotações de { $count } pastas e as dos seus ficheiros de anotações coincidem

# draft
notes_sync_command_description = Juntar as anotações de uma pasta listada em notes-sync.folders (pelo seu `id`, ou de todas) com o seu ficheiro de anotações, contando as mudanças de cada anotação, face à última sincronização desta máquina: um plano que define as anotações dos ficheiros daqui que mudam e depois escreve o ficheiro de anotações

# draft
notes_sync_decided_here = { $count ->
        [one] A avaliação ou o comentário de um ficheiro foi mudado aqui e noutra máquina: a versão desta máquina é mantida.
       *[other] As avaliações ou os comentários de { $count } ficheiros foram mudados aqui e noutra máquina: as versões desta máquina são mantidas.
    }

# draft
notes_sync_file = Ficheiro de anotações

# draft
notes_sync_file_description = O ficheiro que guarda as suas anotações, criado na primeira sincronização: numa pasta que as suas outras máquinas alcançam

# draft
notes_sync_file_gone = { $file } não está lá, embora esta pasta tenha sido sincronizada com ele: ligue-se ao servidor ou ligue a unidade onde ele está. Para recomeçar do zero, retire a pasta da lista e adicione-a outra vez.

# draft
notes_sync_file_shared = { $file } é o ficheiro de anotações de várias pastas: dê a cada uma o seu, em Definições › Etiquetas e anotações

# draft
notes_sync_folder_description = A pasta cujos ficheiros têm as anotações guardadas, incluindo tudo o que está dentro dela

# draft
notes_sync_folder_gone = a pasta que contém { $file } não está lá: ligue-se ao servidor ou ligue a unidade onde ela está e sincronize de novo

# draft
notes_sync_folders = Anotações guardadas num ficheiro

# draft
notes_sync_folders_description = As etiquetas, avaliações e comentários de cada pasta, guardados num ficheiro de anotações que as suas outras máquinas também alcançam.

# draft
notes_sync_folders_more = Guarde-o numa pasta que uma ferramenta de sincronização partilha, na pasta de um servidor ou numa cópia git. Sincronizar junta-o às anotações dos próprios ficheiros, aqui e em cada máquina.

# draft
notes_sync_later = { $file } foi escrito por uma versão mais recente do Skwir: atualize o Skwir para o sincronizar

# draft
notes_sync_no_folder = Nenhuma pasta { $id } tem as suas anotações num ficheiro de anotações

# draft
notes_sync_no_header = não é um ficheiro de anotações do Skwir

# draft
notes_sync_none = Nenhuma pasta tem as suas anotações guardadas num ficheiro de anotações: adicione uma em Definições › Etiquetas e anotações

# draft
notes_sync_plugin_description = As etiquetas, avaliações e comentários de uma pasta guardados num ficheiro de anotações onde escolher (uma pasta sincronizada, a pasta de um servidor, uma cópia git), juntos aos dos ficheiros quando sincroniza

# draft
notes_sync_root_encrypted = { $folder } está numa unidade encriptada ou num cofre: um ficheiro de anotações guardaria sem encriptação os nomes e as anotações dos ficheiros dela

# draft
notes_sync_unnamed = { $count ->
        [one] Um nome não é texto UTF-8: um ficheiro de anotações não consegue guardar as anotações dele.
       *[other] { $count } nomes não são texto UTF-8: um ficheiro de anotações não consegue guardar as anotações deles.
    }

# draft
notes_sync_unread = { $count ->
        [one] Não foi possível ler as anotações de um ficheiro: ficam como estão.
       *[other] Não foi possível ler as anotações de { $count } ficheiros: ficam como estão.
    }

# draft
notes_sync_wrong_line = a linha { $line } não contém as anotações de um ficheiro

# Catálogo de português (Portugal) de notes-sync, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
notes_sync_ask_waits = { $count ->
        [one] { $count } ficheiro em { $folder } teve anotações perdidas ou substituídas fora do Skwir. Revê-lo?
       *[other] { $count } ficheiros em { $folder } tiveram anotações perdidas ou substituídas fora do Skwir. Revê-los?
    }

# draft
notes_sync_automatic_description = Enquanto o Skwir está aberto, as anotações alteradas numa máquina são alteradas nas outras.

# draft
notes_sync_automatic_more = O que alterar é partilhado alguns segundos depois, e o que outra máquina alterou é aplicado quando o ficheiro dela chega, sem revisão: o histórico lista cada sincronização e pode desfazê-la. Duas coisas esperam que as reveja: a primeira sincronização de uma pasta e as anotações perdidas ou substituídas fora do Skwir.

# draft
notes_sync_command_description = Fundir as anotações de uma pasta listada em notes-sync.folders (pelo seu `id`, ou de todas) com o que as outras máquinas dizem dos ficheiros dela na pasta de sincronização, mantendo a última alteração de cada anotação: um plano que define as anotações dos ficheiros daqui que mudam e depois escreve o ficheiro de anotações desta máquina

# draft
notes_sync_command_setting_more = O Skwir escreve o ficheiro desta máquina, executa o comando e depois lê os ficheiros das outras máquinas; no máximo a cada dois minutos na sincronização automática. O guia tem linhas para git e para WebDAV. O Skwir não guarda nenhuma palavra-passe: a ferramenta usa as dela.

# draft
notes_sync_decided = { $count ->
        [one] A avaliação ou o comentário de { $count } ficheiro foi alterado aqui e noutra máquina: a última alteração é mantida.
       *[other] As avaliações ou os comentários de { $count } ficheiros foram alterados aqui e noutra máquina: as últimas alterações são mantidas.
    }

# draft
notes_sync_file_gone = { $file } não está lá, embora esta pasta tenha sido sincronizada com ele: ligue-se ao servidor ou ligue a unidade onde ele está. Para recomeçar do zero, retire a pasta da lista e adicione-a outra vez.

# draft
notes_sync_folder_description = A pasta cujas anotações dos ficheiros são sincronizadas, com tudo o que há dentro dela

# draft
notes_sync_folders_description = As pastas cujos ficheiros têm as mesmas etiquetas, avaliações e comentários nas suas máquinas.

# draft
notes_sync_folders_more = Cada máquina tem a sua própria cópia da pasta, onde quiser: o que liga duas é o nome delas e o caminho de um ficheiro lá dentro.

# draft
notes_sync_later = { $file } foi escrito por uma versão mais recente do Skwir: atualize o Skwir para o sincronizar

# draft
notes_sync_look = Rever

# draft
notes_sync_machine_description = O nome que os ficheiros desta máquina têm na pasta de sincronização, criado uma só vez.

# draft
notes_sync_name_shared = Várias pastas chamam-se { $name }: dê a cada uma o seu próprio nome, em Definições › Etiquetas e anotações

# draft
notes_sync_name_wrong = { $name } não pode ser o nome de um ficheiro em todos os sistemas: dê outro nome a { $folder }, em Definições › Etiquetas e anotações

# draft
notes_sync_no_header = não é um ficheiro de anotações do Skwir

# draft
notes_sync_no_place = Nenhuma pasta de sincronização foi escolhida: indique uma a que as suas outras máquinas cheguem, em Definições › Etiquetas e anotações

# draft
notes_sync_none = Nenhuma pasta é sincronizada: adicione uma em Definições › Etiquetas e anotações

# draft
notes_sync_not_brought = O seu comando não foi executado antes: o que as outras máquinas mudaram desde a última execução virá com uma próxima sincronização.

# draft
notes_sync_place_description = Uma pasta a que todas as suas máquinas chegam, onde cada uma guarda as anotações dos seus ficheiros.

# draft
notes_sync_place_gone = a pasta de sincronização { $folder } não está lá: ligue-se ao servidor ou ligue a unidade onde ela está e sincronize de novo

# draft
notes_sync_place_more = A de uma ferramenta de sincronização (Syncthing, Nextcloud, Dropbox), a de um servidor aberto no Skwir ou uma cópia git. Cada máquina escreve nela um ficheiro próprio: duas nunca escrevem o mesmo.

# draft
notes_sync_plugin_description = As etiquetas, avaliações e comentários das suas pastas, os mesmos nas suas máquinas, através de uma pasta que elas partilham: a de uma ferramenta de sincronização, a de um servidor, uma cópia git

# draft
notes_sync_root_encrypted = { $folder } está numa unidade encriptada ou num cofre: um ficheiro de anotações guardaria sem encriptação os nomes e as anotações dos ficheiros dela

# draft
notes_sync_settle_did = partilhou as anotações de { $folder } com as suas outras máquinas

# draft
notes_sync_settle_will = partilhar as anotações de { $folder } com as suas outras máquinas

# draft
notes_sync_tags_more = Vão para a pasta de sincronização com as anotações, mantendo a última alteração de cada uma. Um dicionário de etiquetas colocado nessa pasta e adicionado numa máquina é usado em todas.

# draft
notes_sync_tags_tell_did = partilhou as cores, a fixação e as categorias das suas etiquetas com as suas outras máquinas

# draft
notes_sync_tags_tell_will = partilhar as cores, a fixação e as categorias das suas etiquetas com as suas outras máquinas

# draft
notes_sync_tell_did = removeu das suas outras máquinas as anotações que { $name } já não tem

# draft
notes_sync_tell_will = remover das suas outras máquinas as anotações que { $name } já não tem

# draft
notes_sync_unnamed = { $count ->
        [one] { $count } nome não é texto UTF-8: um ficheiro de anotações não pode conter as anotações dele.
       *[other] { $count } nomes não são texto UTF-8: um ficheiro de anotações não pode conter as anotações deles.
    }

# draft
notes_sync_unread = { $count ->
        [one] As anotações de { $count } ficheiro não puderam ser lidas: ficam como estão.
       *[other] As anotações de { $count } ficheiros não puderam ser lidas: ficam como estão.
    }

# draft
notes_sync_waits = { $count ->
        [one] { $count } ficheiro teve anotações perdidas ou substituídas fora do Skwir: prima Sincronizar agora para o rever.
       *[other] { $count } ficheiros tiveram anotações perdidas ou substituídas fora do Skwir: prima Sincronizar agora para os rever.
    }

# draft
notes_sync_waits_first = { $folder } espera a sua primeira sincronização: prima Sincronizar agora para a rever.

# draft
notes_sync_wrong_line = a linha { $line } não contém as anotações de um ficheiro

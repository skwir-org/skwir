# Catálogo de português (Brasil) de notes-sync, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
notes_sync_add = Adicionar pasta

# draft
notes_sync_agree = As anotações de { $folder } são as mesmas aqui e nas suas outras máquinas

# draft
notes_sync_agree_many = As anotações de { $count } pastas são as mesmas aqui e nas suas outras máquinas

# draft
notes_sync_ask_first = As anotações de { $folder } estão prontas para uma primeira sincronização com as suas outras máquinas

# draft
notes_sync_ask_waits = { $count ->
        [one] { $count } arquivo em { $folder } teve anotações perdidas ou substituídas fora do Skwir. Revisá-lo?
       *[other] { $count } arquivos em { $folder } tiveram anotações perdidas ou substituídas fora do Skwir. Revisá-los?
    }

# draft
notes_sync_automatic = Sincronizar automaticamente

# draft
notes_sync_automatic_description = Enquanto o Skwir está aberto, as anotações mudadas em uma máquina mudam nas outras.

# draft
notes_sync_automatic_more = O que você muda é compartilhado alguns segundos depois, e o que outra máquina mudou é aplicado quando o arquivo dela chega, sem revisão: o histórico lista cada sincronização e pode desfazê-la. Duas coisas esperam que você as revise: a primeira sincronização de uma pasta e as anotações perdidas ou substituídas fora do Skwir.

# draft
notes_sync_automatic_synced = { $machines ->
        [0] Ativada. Última sincronização às { $time }; nenhuma outra máquina sincronizou ainda.
        [one] Ativada. Última sincronização às { $time }, com outra máquina.
       *[other] Ativada. Última sincronização às { $time }, com outras { $machines } máquinas.
    }

# draft
notes_sync_cancelled = parou antes do fim

# draft
notes_sync_carried_did = deixou como está o que o seu comando enviou

# draft
notes_sync_carried_will = deixar como está o que o seu comando enviou

# draft
notes_sync_carry_did = executou o seu comando na pasta de sincronização

# draft
notes_sync_carry_will = executar o seu comando na pasta de sincronização

# draft
notes_sync_clear_did = removeu as anotações de { $name }

# draft
notes_sync_clear_will = remover as anotações de { $name }

# draft
notes_sync_command = Sincronizar anotações

# draft
notes_sync_command_description = Mesclar as anotações de uma pasta listada em notes-sync.folders (pelo seu `id`, ou de todas) com o que as outras máquinas dizem dos arquivos dela na pasta de sincronização, mantendo a última mudança de cada anotação: um plano que define as anotações dos arquivos daqui que mudam e depois escreve o arquivo de anotações desta máquina

# draft
notes_sync_command_failed = O comando da pasta de sincronização falhou: { $reason }

# draft
notes_sync_command_setting = Comando a executar

# draft
notes_sync_command_setting_description = Executado na pasta de sincronização a cada sincronização, para uma ferramenta que não a acompanha sozinha: git, rclone.

# draft
notes_sync_command_setting_more = O Skwir escreve o arquivo desta máquina, executa o comando e depois lê os arquivos das outras máquinas; no máximo a cada dois minutos na sincronização automática. O guia tem linhas para git e para WebDAV. O Skwir não guarda nenhuma senha: a ferramenta usa as dela.

# draft
notes_sync_decided = { $count ->
        [one] A avaliação ou o comentário de { $count } arquivo foi mudado aqui e em outra máquina: a última mudança é mantida.
       *[other] As avaliações ou os comentários de { $count } arquivos foram mudados aqui e em outra máquina: as últimas mudanças são mantidas.
    }

# draft
notes_sync_file_gone = { $file } não está lá, embora esta pasta tenha sido sincronizada com ele: conecte o servidor ou a unidade onde ele fica. Para começar de novo, tire a pasta da lista e adicione-a outra vez.

# draft
notes_sync_file_unread = { $file } não pôde ser lido: { $error }

# draft
notes_sync_file_unwritten = { $file } não pôde ser escrito: { $error }

# draft
notes_sync_file_wrong = { $file }: { $reason }

# draft
notes_sync_folder = Pasta

# draft
notes_sync_folder_description = A pasta cujas anotações dos arquivos são sincronizadas, com tudo o que há dentro dela

# draft
notes_sync_folders = Pastas sincronizadas

# draft
notes_sync_folders_description = As pastas cujos arquivos têm as mesmas etiquetas, avaliações e comentários nas suas máquinas.

# draft
notes_sync_folders_more = Cada máquina tem a sua própria cópia da pasta, onde quiser: o que liga duas é o nome delas e o caminho de um arquivo lá dentro.

# draft
notes_sync_later = { $file } foi escrito por uma versão mais recente do Skwir: atualize o Skwir para sincronizá-lo

# draft
notes_sync_look = Revisar

# draft
notes_sync_machine_description = O nome que os arquivos desta máquina têm na pasta de sincronização, criado uma só vez.

# draft
notes_sync_name = Nome em cada máquina

# draft
notes_sync_name_description = O mesmo em cada máquina; vazio, o nome da própria pasta

# draft
notes_sync_name_shared = Várias pastas se chamam { $name }: dê a cada uma o seu próprio nome, em Configurações › Etiquetas e anotações

# draft
notes_sync_name_wrong = { $name } não pode ser o nome de um arquivo em todos os sistemas: dê outro nome a { $folder }, em Configurações › Etiquetas e anotações

# draft
notes_sync_no_folder = Nenhuma pasta { $id } é sincronizada

# draft
notes_sync_no_header = não é um arquivo de anotações do Skwir

# draft
notes_sync_no_place = Nenhuma pasta de sincronização foi escolhida: indique uma que as suas outras máquinas alcancem, em Configurações › Etiquetas e anotações

# draft
notes_sync_none = Nenhuma pasta é sincronizada: adicione uma em Configurações › Etiquetas e anotações

# draft
notes_sync_not_brought = Seu comando não foi executado antes: o que as outras máquinas mudaram desde a última execução virá com uma próxima sincronização.

# draft
notes_sync_not_utf8 = não é texto UTF-8

# draft
notes_sync_note_two = { $first } { $second }

# draft
notes_sync_place = Pasta de sincronização

# draft
notes_sync_place_description = Uma pasta que todas as suas máquinas alcançam, onde cada uma guarda as anotações dos seus arquivos.

# draft
notes_sync_place_gone = a pasta de sincronização { $folder } não está lá: conecte o servidor ou a unidade onde ela fica e sincronize de novo

# draft
notes_sync_place_more = A de uma ferramenta de sincronização (Syncthing, Nextcloud, Dropbox), a de um servidor aberto no Skwir ou uma cópia git. Cada máquina escreve nela um arquivo próprio: duas nunca escrevem o mesmo.

# draft
notes_sync_plugin_description = As etiquetas, avaliações e comentários das suas pastas, os mesmos nas suas máquinas, por uma pasta que elas compartilham: a de uma ferramenta de sincronização, a de um servidor, uma cópia git

# draft
notes_sync_plugin_title = Anotações em várias máquinas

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
notes_sync_section = Em várias máquinas

# draft
notes_sync_set_already = { $name } já tinha as anotações sincronizadas

# draft
notes_sync_set_did = definiu as anotações de { $name }: { $notes }

# draft
notes_sync_set_will = definir as anotações de { $name }: { $notes }

# draft
notes_sync_settle_did = compartilhou as anotações de { $folder } com as suas outras máquinas

# draft
notes_sync_settle_will = compartilhar as anotações de { $folder } com as suas outras máquinas

# draft
notes_sync_sync_now = Sincronizar agora

# draft
notes_sync_tags = Também cores, etiquetas fixadas e categorias

# draft
notes_sync_tags_description = As suas etiquetas têm as mesmas cores, as mesmas fixadas e as mesmas categorias de uma só etiqueta em cada máquina.

# draft
notes_sync_tags_did = deu às suas etiquetas as cores, a fixação e as categorias das suas outras máquinas

# draft
notes_sync_tags_more = Elas vão para a pasta de sincronização com as anotações, mantendo a última mudança de cada uma. Um dicionário de etiquetas colocado nessa pasta e adicionado em uma máquina é usado em todas.

# draft
notes_sync_tags_tell_did = compartilhou as cores, a fixação e as categorias das suas etiquetas com as suas outras máquinas

# draft
notes_sync_tags_tell_will = compartilhar as cores, a fixação e as categorias das suas etiquetas com as suas outras máquinas

# draft
notes_sync_tags_will = dar às suas etiquetas as cores, a fixação e as categorias que têm nas suas outras máquinas

# draft
notes_sync_task = Sincronização das anotações de { $folder }

# draft
notes_sync_task_many = Sincronização das anotações de { $count } pastas

# draft
notes_sync_tell_did = removeu das suas outras máquinas as anotações que { $name } não tem mais

# draft
notes_sync_tell_tags_did = tirou de { $name } as etiquetas { $tags } também nas suas outras máquinas

# draft
notes_sync_tell_tags_will = tirar de { $name } as etiquetas { $tags } também nas suas outras máquinas

# draft
notes_sync_tell_will = remover das suas outras máquinas as anotações que { $name } não tem mais

# draft
notes_sync_title = sincronizar as anotações de { $folder }

# draft
notes_sync_title_many = sincronizar as anotações de { $count } pastas

# draft
notes_sync_unnamed = { $count ->
        [one] { $count } nome não é texto UTF-8: um arquivo de anotações não pode conter as anotações dele.
       *[other] { $count } nomes não são texto UTF-8: um arquivo de anotações não pode conter as anotações deles.
    }

# draft
notes_sync_unread = { $count ->
        [one] As anotações de { $count } arquivo não puderam ser lidas: ficam como estão.
       *[other] As anotações de { $count } arquivos não puderam ser lidas: ficam como estão.
    }

# draft
notes_sync_unsettle_did = manteve as anotações de { $folder } como estavam aqui

# draft
notes_sync_unsettle_will = manter as anotações de { $folder } como estavam aqui

# draft
notes_sync_untag_did = tirou de { $name } as etiquetas { $tags }

# draft
notes_sync_untag_will = tirar de { $name } as etiquetas { $tags }

# draft
notes_sync_untags_did = devolveu às suas etiquetas as cores, a fixação e as categorias que tinham aqui

# draft
notes_sync_untags_will = devolver às suas etiquetas as cores, a fixação e as categorias que tinham aqui

# draft
notes_sync_untell_did = devolveu a { $name } as anotações nas suas outras máquinas

# draft
notes_sync_untell_will = devolver a { $name } as anotações nas suas outras máquinas

# draft
notes_sync_waits = { $count ->
        [one] { $count } arquivo teve anotações perdidas ou substituídas fora do Skwir: pressione Sincronizar agora para revisá-lo.
       *[other] { $count } arquivos tiveram anotações perdidas ou substituídas fora do Skwir: pressione Sincronizar agora para revisá-los.
    }

# draft
notes_sync_waits_first = { $folder } espera a sua primeira sincronização: pressione Sincronizar agora para revisá-la.

# draft
notes_sync_wrong_line = a linha { $line } não contém as anotações de um arquivo

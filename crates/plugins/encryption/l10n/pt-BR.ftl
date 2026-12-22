# Catálogo de português (Brasil) de encryption, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
encryption_already_there = { $name } já existe

# draft
encryption_ask_passphrase = Senha deste arquivo criptografado

# draft
encryption_ask_passphrase_accept = Descriptografar

# draft
encryption_cancelled_decrypt = Cancelado: nada foi descriptografado

# draft
encryption_cancelled_encrypt = Cancelado: nada foi criptografado

# draft
encryption_column_contents = Conteúdo

# draft
encryption_decrypt_agent = { $count ->
        [one] Depois de descriptografado, o agente pode ler este arquivo e enviar o que lê a quem o opera.
       *[other] Depois de descriptografados, o agente pode ler estes arquivos e enviar o que lê a quem o opera.
    }

# draft
encryption_decrypt_button = Descriptografar

# draft
encryption_decrypt_command = Descriptografar aqui

# draft
encryption_decrypt_command_description = Descriptografar cada arquivo da seleção criptografado com age ou OpenPGP, ao lado dele ou em `dest`, com as chaves daqui ou uma senha pedida na janela (plano). Um agente só pede isso onde as Configurações o permitem aos agentes

# draft
encryption_decrypt_here = Descriptografar aqui

# draft
encryption_decrypt_plan = { $count ->
        [1] descriptografar um arquivo
        [one] descriptografar { $count } arquivo
       *[other] descriptografar { $count } arquivos
    }

# draft
encryption_decrypt_step = descriptografar { $file } como { $into }, legível por quem pode ler esta pasta; Desfazer o põe na Lixeira, que o mantém legível

# draft
encryption_decrypt_verb = Descriptografar

# draft
encryption_decrypted_step = descriptografou { $file } como { $into }

# draft
encryption_detail_format = Formato

# draft
encryption_detail_key_here = Há uma chave aqui

# draft
encryption_detail_opens = Abre com

# draft
encryption_edit_changed_there = outro programa o alterou nesse meio-tempo

# draft
encryption_edit_command = Editar conteúdo

# draft
encryption_edit_command_description = Descriptografar um arquivo criptografado em uma pasta privada na memória e abri-lo, cada salvamento criptografado de novo para o que o abriu. A cópia é do usuário, nunca de um agente, que só pede isso onde as Configurações o permitem aos agentes

# draft
encryption_edit_done_command = Terminar a edição de um arquivo criptografado

# draft
encryption_edit_done_command_description = Terminar a edição de um arquivo criptografado: criptografá-lo uma última vez se mudou, depois remover sua cópia descriptografada

# draft
encryption_edit_gone = ele foi movido ou removido nesse meio-tempo

# draft
encryption_edit_left = Arquivos descriptografados da edição de { $name } foram mantidos: eles não estão criptografados

# draft
encryption_edit_left_show = Mostrar

# draft
encryption_edit_menu = Editar conteúdo

# draft
encryption_edit_refused = Este arquivo não pode ser criptografado de novo para todos que o abrem: use Descriptografar aqui e depois Criptografar

# draft
encryption_edit_save_command = Criptografar de novo o arquivo editado

# draft
encryption_edit_save_command_description = Criptografar de novo agora o que mudou em um arquivo criptografado em edição

# draft
encryption_edit_still_written = outro programa ainda está gravando nele

# draft
encryption_edit_task = Criptografar { $name }

# draft
encryption_editing = Editando { $name }: cada salvamento é criptografado de novo. Escolha Concluir depois de fechá-lo.

# draft
encryption_editing_done = Concluir

# draft
encryption_encrypt_button = Criptografar

# draft
encryption_encrypt_command = Criptografar

# draft
encryption_encrypt_command_description = Fazer uma cópia criptografada de cada arquivo da seleção, ou das entradas informadas, ao lado dele ou em `dest`, com age ou GnuPG: para uma senha pedida na janela (`passphrase`), para o usuário (`me`) ou para destinatários (`to`) (plano)

# draft
encryption_encrypt_failed = { $program } não conseguiu criptografá-lo: { $said }

# draft
encryption_encrypt_menu = Criptografar

# draft
encryption_encrypt_plan = { $count ->
        [1] criptografar um arquivo
        [one] criptografar { $count } arquivo
       *[other] criptografar { $count } arquivos
    }

# draft
encryption_encrypt_step = criptografar { $file } como { $into }

# draft
encryption_encrypt_verb = Criptografar

# draft
encryption_encrypted_step = criptografou { $file } como { $into }

# draft
encryption_for_me = Para mim

# draft
encryption_forget_password = Esquecer a senha de um cofre

# draft
encryption_forget_password_description = Remover do chaveiro a senha que o Skwir guarda para um cofre, indicado pela sua pasta, perguntando antes ao usuário na janela

# draft
encryption_forget_password_menu = Esquecer senha

# draft
encryption_format_age_armored = age, como texto

# draft
encryption_format_pgp_armored = OpenPGP, como texto

# draft
encryption_gocryptfs_not_yet = Abrir um cofre do gocryptfs ainda não está disponível em { $system }

# draft
encryption_in_a_folder = um arquivo fica em uma pasta

# draft
encryption_key_here_no = Não

# draft
encryption_key_here_yes = Sim

# draft
encryption_lock_all = Bloquear todos os cofres

# draft
encryption_lock_all_description = Bloquear todos os cofres abertos: desmontá-los, deixando abertos os que um programa está usando

# draft
encryption_lock_command = Bloquear cofre

# draft
encryption_lock_command_description = Bloquear um cofre aberto, indicado pela sua pasta: desmontá-lo, a não ser que um programa o esteja usando

# draft
encryption_name_a_vault = indique um cofre: uma pasta que contenha gocryptfs.conf ou vault.cryptomator, ou esse arquivo

# draft
encryption_name_one_file = indique um só arquivo

# draft
encryption_no_age_key = Nenhuma chave age está definida para abrir este arquivo: escolha seu arquivo de identidade em Configurações, Privacidade

# draft
encryption_no_batchpass = Não é possível dar uma senha ao age aqui: o age-plugin-batchpass, que vem com o age 1.3 e posteriores, não está instalado

# draft
encryption_no_identity_set = Nenhuma chave age sua está definida: escolha seu arquivo de identidade em Configurações, Privacidade

# draft
encryption_no_password_kept = O Skwir não guarda nenhuma senha para este cofre

# draft
encryption_no_pgp_key = Nenhuma das suas chaves OpenPGP abre este arquivo

# draft
encryption_no_recipient = indique pelo menos um destinatário

# draft
encryption_no_runtime_folder = Não há pasta de execução para abrir um cofre

# draft
encryption_no_signature = não há assinatura ao lado deste arquivo

# draft
encryption_no_tool = Nem o age nem o GnuPG está instalado

# draft
encryption_not_a_file = { $name } não é um arquivo

# draft
encryption_not_a_folder = { $path } não é uma pasta

# draft
encryption_not_asked = Nenhuma senha foi informada

# draft
encryption_not_encrypted = Este arquivo não está criptografado como seu tipo diz

# draft
encryption_not_encrypted_file = { $name } não é um arquivo criptografado com age ou OpenPGP

# draft
encryption_not_placed = { $name } não pôde ser colocado em { $folder }

# draft
encryption_nothing_decrypted = Nada é descriptografado até você escolher.

# draft
encryption_nothing_encrypted = Nada é criptografado até você escolher.

# draft
encryption_one_lock = indique só um entre `passphrase`, `me` ou `to`

# draft
encryption_only_files = { $name } não é um arquivo: por enquanto só arquivos são criptografados

# draft
encryption_opens_age_key = Uma chave age ({ $kind })

# draft
encryption_opens_passphrase = Uma senha

# draft
encryption_opens_pgp_hidden = Uma chave que o arquivo não nomeia

# draft
encryption_opens_pgp_known = A chave de { $user }, não a sua

# draft
encryption_opens_pgp_unknown = Chave { $id }, desconhecida aqui

# draft
encryption_opens_pgp_yours = Sua chave { $user }

# draft
encryption_opens_ssh = Uma chave SSH ({ $kind }) não encontrada aqui

# draft
encryption_opens_ssh_yours = Sua chave SSH { $file }

# draft
encryption_original_alone = A cópia criptografada de { $name } não está mais lá: nada foi movido

# draft
encryption_original_changed = { $name } mudou desde que foi criptografado: nada foi movido

# draft
encryption_original_readable = { $count ->
        [one] O original continua legível, também na Lixeira até que ela seja esvaziada.
       *[other] Os originais continuam legíveis, também na Lixeira até que ela seja esvaziada.
    }

# draft
encryption_originals_unknown = O que foi criptografado não é mais conhecido: mova você mesmo os originais para a Lixeira

# draft
encryption_passphrase_again = A mesma senha de novo, para ter certeza

# draft
encryption_passphrase_differed = As duas senhas diferiram: uma senha para { $name }

# draft
encryption_passphrase_new = Uma senha para { $name }

# draft
encryption_passphrase_new_empty = Uma senha para { $name }: ela não pode estar vazia

# draft
encryption_passphrase_next = Próximo

# draft
encryption_passphrase_of = Senha de { $name }

# draft
encryption_passphrase_unasked = A senha é pedida na janela do Skwir

# draft
encryption_password_forgotten = A senha do cofre foi esquecida

# draft
encryption_password_not_forgotten = A senha do cofre não foi esquecida: { $error }

# draft
encryption_plugin_description = Arquivos criptografados com age ou GnuPG: o que dizem sem uma chave, e seu conteúdo quando você os abre

# draft
encryption_plugin_title = Criptografia

# draft
encryption_refused = Nenhuma chave daqui e nenhuma senha informada abre este arquivo

# draft
encryption_remembered_setting = Os cofres cuja senha está guardada no chaveiro, por um hash de onde estão

# draft
encryption_requires_age = Abre e cria arquivos criptografados com age

# draft
encryption_requires_gpg = Abre e cria arquivos criptografados com GnuPG, e verifica assinaturas

# draft
encryption_save_again = Tentar de novo

# draft
encryption_save_failed = { $name } não foi criptografado de novo: { $error }. Suas alterações foram mantidas.

# draft
encryption_setting_age_identity = Arquivo da sua chave age

# draft
encryption_setting_age_identity_description = O arquivo que contém sua chave age, como o age-keygen o escreve: os arquivos criptografados para você abrem com ele.

# draft
encryption_setting_age_identity_description_more = Suas chaves SSH abrem sem ele os arquivos criptografados para elas.

# draft
encryption_setting_agents = Deixar agentes pedirem para descriptografar arquivos

# draft
encryption_setting_agents_description = Você permite cada pedido e digita você mesmo qualquer senha.

# draft
encryption_setting_agents_description_more = Um agente pode ler um arquivo depois de descriptografado em uma pasta, e o que ele lê pode ser enviado a quem o opera. Ele nunca vê uma senha, nem a cópia de um arquivo que você edita.

# draft
encryption_setting_tool = Criptografar arquivos com

# draft
encryption_setting_tool_description = O programa que Criptografar usa onde os dois estão instalados; onde só um está, esse.

# draft
encryption_signature_bad = Assinatura inválida de { $user }: o arquivo mudou desde que foi assinado, ou a assinatura é de outro arquivo

# draft
encryption_signature_check = Verificar

# draft
encryption_signature_checking = Verificando…

# draft
encryption_signature_command = Assinatura em Propriedades

# draft
encryption_signature_command_description = A linha de Propriedades para um arquivo com uma assinatura OpenPGP ao lado (.sig, .asc), ou para a assinatura: se é válida, e de quem

# draft
encryption_signature_good = Assinatura válida de { $user }

# draft
encryption_signature_heading = Assinatura

# draft
encryption_signature_label = OpenPGP

# draft
encryption_signature_missing_key = Assinado pela chave { $id }, que não está aqui: não pode ser verificado

# draft
encryption_signature_old_key = Assinatura válida de { $user }, cuja chave expirou ou foi revogada

# draft
encryption_signature_uncertified = Assinatura válida de { $user }, uma chave que você não certificou

# draft
encryption_signature_unchecked = Assinado, ainda não verificado

# draft
encryption_signature_unreadable = Nenhuma assinatura que o GnuPG consiga ler

# draft
encryption_title_age = Criptografado com age

# draft
encryption_title_pgp = Criptografado com OpenPGP

# draft
encryption_tool_failed = { $program } não conseguiu descriptografá-lo: { $said }

# draft
encryption_trash_originals = Mover para a Lixeira os originais dos arquivos criptografados

# draft
encryption_trash_originals_button = { $count ->
        [one] Mover original para a Lixeira
       *[other] Mover originais para a Lixeira
    }

# draft
encryption_trash_originals_description = Mover para a Lixeira os arquivos que uma ação Criptografar criptografou, enquanto forem o que ela leu e suas cópias criptografadas estiverem lá: o botão da sua notificação (plano)

# draft
encryption_unlock_command = Desbloquear cofre

# draft
encryption_unlock_command_description = Abrir um cofre do gocryptfs, com sua senha pedida na janela, e mostrá-lo; um cofre do Cryptomator é entregue ao Cryptomator. Só o usuário desbloqueia

# draft
encryption_unlock_vault = Desbloquear cofre

# draft
encryption_vault_failed = O gocryptfs não conseguiu abrir { $name }: { $said }

# draft
encryption_vault_in_use = O cofre continua aberto: um programa o está usando ({ $said })

# draft
encryption_vault_keeping = Uma vez lembrada, este cofre abre sem perguntar, para você e para qualquer programa da sua sessão, enquanto seu chaveiro estiver aberto.

# draft
encryption_vault_keyring_label = Skwir: { $name } (cofre)

# draft
encryption_vault_not_remembered = A senha do cofre não foi lembrada: { $error }

# draft
encryption_vault_password = Senha do cofre { $name }

# draft
encryption_vault_password_wrong = Senha errada para o cofre { $name }: tente de novo

# draft
encryption_vault_unasked = A senha de um cofre é pedida na janela do Skwir

# draft
encryption_vault_unlock_button = Desbloquear

# draft
encryption_vault_wrong_again = O cofre { $name } continua bloqueado: a senha estava errada cinco vezes

# draft
encryption_verify = Verificar uma assinatura

# draft
encryption_verify_description = Verificar a assinatura OpenPGP ao lado de um arquivo com as chaves daqui: respondida onde é chamada, ou a partir da janela mostrada em Propriedades quando termina. Nenhuma chave é baixada

# draft
encryption_went_missing = { $name } sumiu

# draft
encryption_with_passphrase = Com uma senha…

# draft
encryption_wrong_passphrase = Senha errada: tente de novo

# draft
encryption_remembered_group = Cofres

# draft
encryption_vault_menu = Menu de um cofre

# draft
encryption_vault_menu_description = Os itens do menu de contexto do arquivo de um cofre selecionado: Esquecer senha, onde o Skwir guarda a senha dele. Responde de memória

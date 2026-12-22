# Catálogo de português (Portugal) de encryption, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
encryption_ask_passphrase = Frase-passe deste ficheiro encriptado

# draft
encryption_ask_passphrase_accept = Desencriptar

# draft
encryption_cancelled_decrypt = Cancelado: nada foi desencriptado

# draft
encryption_cancelled_encrypt = Cancelado: nada foi encriptado

# draft
encryption_decrypt_agent = { $count ->
        [one] Depois de desencriptado, o agente pode ler este ficheiro e enviar o que lê a quem o opera.
       *[other] Depois de desencriptados, o agente pode ler estes ficheiros e enviar o que lê a quem o opera.
    }

# draft
encryption_decrypt_button = Desencriptar

# draft
encryption_decrypt_command = Desencriptar aqui

# draft
encryption_decrypt_command_description = Desencriptar cada ficheiro da seleção encriptado com age ou OpenPGP, ao lado dele ou em `dest`, com as chaves daqui ou uma frase-passe pedida na janela (plano). Um agente só pede isto onde as Definições o permitem aos agentes

# draft
encryption_decrypt_here = Desencriptar aqui

# draft
encryption_decrypt_plan = { $count ->
        [1] desencriptar um ficheiro
        [one] desencriptar { $count } ficheiro
       *[other] desencriptar { $count } ficheiros
    }

# draft
encryption_decrypt_step = desencriptar { $file } como { $into }, legível por quem pode ler esta pasta; Desfazer põe-no no Lixo, que o mantém legível

# draft
encryption_decrypt_verb = Desencriptar

# draft
encryption_decrypted_step = desencriptou { $file } como { $into }

# draft
encryption_edit_changed_there = outro programa alterou-o entretanto

# draft
encryption_edit_command_description = Desencriptar um ficheiro encriptado numa pasta privada na memória e abri-lo, cada gravação encriptada de novo para o que o abriu. A cópia é do utilizador, nunca de um agente, que só pede isto onde as Definições o permitem aos agentes

# draft
encryption_edit_done_command = Terminar a edição de um ficheiro encriptado

# draft
encryption_edit_done_command_description = Terminar a edição de um ficheiro encriptado: encriptá-lo uma última vez se mudou, depois remover a sua cópia desencriptada

# draft
encryption_edit_gone = foi movido ou removido entretanto

# draft
encryption_edit_left = Foram mantidos ficheiros desencriptados da edição de { $name }: não estão encriptados

# draft
encryption_edit_refused = Este ficheiro não pode ser encriptado de novo para todos os que o abrem: use Desencriptar aqui e depois Encriptar

# draft
encryption_edit_save_command = Encriptar de novo o ficheiro editado

# draft
encryption_edit_save_command_description = Encriptar de novo agora o que mudou num ficheiro encriptado em edição

# draft
encryption_edit_still_written = outro programa ainda está a escrevê-lo

# draft
encryption_edit_task = Encriptar { $name }

# draft
encryption_editing = A editar { $name }: cada gravação é encriptada de novo. Escolha Concluir depois de o fechar.

# draft
encryption_encrypt_button = Encriptar

# draft
encryption_encrypt_command = Encriptar

# draft
encryption_encrypt_command_description = Fazer uma cópia encriptada de cada ficheiro da seleção, ou das entradas indicadas, ao lado dele ou em `dest`, com age ou GnuPG: para uma frase-passe pedida na janela (`passphrase`), para o utilizador (`me`) ou para destinatários (`to`) (plano)

# draft
encryption_encrypt_failed = { $program } não conseguiu encriptá-lo: { $said }

# draft
encryption_encrypt_menu = Encriptar

# draft
encryption_encrypt_plan = { $count ->
        [1] encriptar um ficheiro
        [one] encriptar { $count } ficheiro
       *[other] encriptar { $count } ficheiros
    }

# draft
encryption_encrypt_step = encriptar { $file } como { $into }

# draft
encryption_encrypt_verb = Encriptar

# draft
encryption_encrypted_step = encriptou { $file } como { $into }

# draft
encryption_forget_password = Esquecer a palavra-passe de um cofre

# draft
encryption_forget_password_description = Remover do porta-chaves a palavra-passe que o Skwir guarda para um cofre, indicado pela sua pasta, perguntando antes ao utilizador na janela

# draft
encryption_forget_password_menu = Esquecer palavra-passe

# draft
encryption_in_a_folder = um ficheiro está numa pasta

# draft
encryption_lock_all_description = Bloquear todos os cofres abertos: desmontá-los, deixando abertos os que um programa está a usar

# draft
encryption_lock_command_description = Bloquear um cofre aberto, indicado pela sua pasta: desmontá-lo, a não ser que um programa o esteja a usar

# draft
encryption_name_a_vault = indique um cofre: uma pasta que contenha gocryptfs.conf ou vault.cryptomator, ou esse ficheiro

# draft
encryption_name_one_file = indique um só ficheiro

# draft
encryption_no_age_key = Nenhuma chave age está definida para abrir este ficheiro: escolha o seu ficheiro de identidade em Definições, Privacidade

# draft
encryption_no_batchpass = Não é possível dar uma frase-passe ao age aqui: o age-plugin-batchpass, que vem com o age 1.3 e posteriores, não está instalado

# draft
encryption_no_identity_set = Nenhuma chave age sua está definida: escolha o seu ficheiro de identidade em Definições, Privacidade

# draft
encryption_no_password_kept = O Skwir não guarda nenhuma palavra-passe para este cofre

# draft
encryption_no_pgp_key = Nenhuma das suas chaves OpenPGP abre este ficheiro

# draft
encryption_no_signature = não há assinatura ao lado deste ficheiro

# draft
encryption_not_a_file = { $name } não é um ficheiro

# draft
encryption_not_asked = Nenhuma frase-passe foi indicada

# draft
encryption_not_encrypted = Este ficheiro não está encriptado como o seu tipo indica

# draft
encryption_not_encrypted_file = { $name } não é um ficheiro encriptado com age ou OpenPGP

# draft
encryption_nothing_decrypted = Nada é desencriptado até escolher.

# draft
encryption_nothing_encrypted = Nada é encriptado até escolher.

# draft
encryption_only_files = { $name } não é um ficheiro: por agora só ficheiros são encriptados

# draft
encryption_opens_passphrase = Uma frase-passe

# draft
encryption_opens_pgp_hidden = Uma chave que o ficheiro não nomeia

# draft
encryption_opens_pgp_yours = A sua chave { $user }

# draft
encryption_opens_ssh_yours = A sua chave SSH { $file }

# draft
encryption_original_alone = A cópia encriptada de { $name } já não está lá: nada foi movido

# draft
encryption_original_changed = { $name } mudou desde que foi encriptado: nada foi movido

# draft
encryption_original_readable = { $count ->
        [one] O original continua legível, também no Lixo até este ser esvaziado.
       *[other] Os originais continuam legíveis, também no Lixo até este ser esvaziado.
    }

# draft
encryption_originals_unknown = O que foi encriptado já não é conhecido: mova você mesmo os originais para o Lixo

# draft
encryption_passphrase_again = A mesma frase-passe de novo, para ter a certeza

# draft
encryption_passphrase_differed = As duas frases-passe eram diferentes: uma frase-passe para { $name }

# draft
encryption_passphrase_new = Uma frase-passe para { $name }

# draft
encryption_passphrase_new_empty = Uma frase-passe para { $name }: não pode estar vazia

# draft
encryption_passphrase_next = Seguinte

# draft
encryption_passphrase_of = Frase-passe de { $name }

# draft
encryption_passphrase_unasked = A frase-passe é pedida na janela do Skwir

# draft
encryption_password_forgotten = A palavra-passe do cofre foi esquecida

# draft
encryption_password_not_forgotten = A palavra-passe do cofre não foi esquecida: { $error }

# draft
encryption_plugin_description = Ficheiros encriptados com age ou GnuPG: o que dizem sem uma chave, e o seu conteúdo quando os abre

# draft
encryption_plugin_title = Encriptação

# draft
encryption_refused = Nenhuma chave daqui e nenhuma frase-passe indicada abre este ficheiro

# draft
encryption_remembered_setting = Os cofres cuja palavra-passe está guardada no porta-chaves, por um hash de onde estão

# draft
encryption_requires_age = Abre e cria ficheiros encriptados com age

# draft
encryption_requires_gpg = Abre e cria ficheiros encriptados com GnuPG, e verifica assinaturas

# draft
encryption_save_failed = { $name } não foi encriptado de novo: { $error }. As suas alterações foram mantidas.

# draft
encryption_setting_age_identity = Ficheiro da sua chave age

# draft
encryption_setting_age_identity_description = O ficheiro que contém a sua chave age, como o age-keygen o escreve: os ficheiros encriptados para si abrem com ele.

# draft
encryption_setting_age_identity_description_more = As suas chaves SSH abrem sem ele os ficheiros encriptados para elas.

# draft
encryption_setting_agents = Deixar agentes pedirem para desencriptar ficheiros

# draft
encryption_setting_agents_description = Permite cada pedido e escreve você mesmo qualquer frase-passe.

# draft
encryption_setting_agents_description_more = Um agente pode ler um ficheiro depois de desencriptado numa pasta, e o que lê pode ser enviado a quem o opera. Nunca vê uma frase-passe, nem a cópia de um ficheiro que está a editar.

# draft
encryption_setting_tool = Encriptar ficheiros com

# draft
encryption_setting_tool_description = O programa que Encriptar usa onde os dois estão instalados; onde só um está, esse.

# draft
encryption_signature_bad = Assinatura inválida de { $user }: o ficheiro mudou desde que foi assinado, ou a assinatura é de outro ficheiro

# draft
encryption_signature_checking = A verificar…

# draft
encryption_signature_command_description = A linha de Propriedades para um ficheiro com uma assinatura OpenPGP ao lado (.sig, .asc), ou para a assinatura: se é válida, e de quem

# draft
encryption_signature_uncertified = Assinatura válida de { $user }, uma chave que não certificou

# draft
encryption_title_age = Encriptado com age

# draft
encryption_title_pgp = Encriptado com OpenPGP

# draft
encryption_tool_failed = { $program } não conseguiu desencriptá-lo: { $said }

# draft
encryption_trash_originals = Mover para o Lixo os originais dos ficheiros encriptados

# draft
encryption_trash_originals_button = { $count ->
        [one] Mover original para o Lixo
       *[other] Mover originais para o Lixo
    }

# draft
encryption_trash_originals_description = Mover para o Lixo os ficheiros que uma ação Encriptar encriptou, enquanto forem o que ela leu e as suas cópias encriptadas estiverem lá: o botão da sua notificação (plano)

# draft
encryption_unlock_command_description = Abrir um cofre do gocryptfs, com a sua palavra-passe pedida na janela, e mostrá-lo; um cofre do Cryptomator é entregue ao Cryptomator. Só o utilizador desbloqueia

# draft
encryption_vault_in_use = O cofre continua aberto: um programa está a usá-lo ({ $said })

# draft
encryption_vault_keeping = Uma vez lembrada, este cofre abre sem perguntar, para si e para qualquer programa da sua sessão, enquanto o seu porta-chaves estiver aberto.

# draft
encryption_vault_not_remembered = A palavra-passe do cofre não foi lembrada: { $error }

# draft
encryption_vault_password = Palavra-passe do cofre { $name }

# draft
encryption_vault_password_wrong = Palavra-passe errada para o cofre { $name }: tente de novo

# draft
encryption_vault_unasked = A palavra-passe de um cofre é pedida na janela do Skwir

# draft
encryption_vault_wrong_again = O cofre { $name } continua bloqueado: a palavra-passe estava errada cinco vezes

# draft
encryption_verify_description = Verificar a assinatura OpenPGP ao lado de um ficheiro com as chaves daqui: respondida onde é chamada, ou a partir da janela mostrada em Propriedades quando termina. Nenhuma chave é transferida

# draft
encryption_went_missing = { $name } desapareceu

# draft
encryption_with_passphrase = Com uma frase-passe…

# draft
encryption_wrong_passphrase = Frase-passe errada: tente de novo

# draft
encryption_vault_menu_description = Os itens do menu de contexto do ficheiro de um cofre selecionado: Esquecer palavra-passe, onde o Skwir guarda a palavra-passe dele. Responde de memória

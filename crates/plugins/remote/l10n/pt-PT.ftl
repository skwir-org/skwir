# Catálogo de português (Portugal) de remote, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
remote_address_bad_ssh_user = { $user } não é um nome de utilizador que se possa dar ao ssh

# draft
remote_address_bad_user = { $user } não é um nome de utilizador

# draft
remote_address_device_user = { $text }: o endereço de um dispositivo não nomeia utilizador

# draft
remote_address_ipv6 = { $text } não tem ] para encerrar o seu endereço IPv6

# draft
remote_address_password = um endereço não guarda palavra-passe: o servidor pede-a

# draft
remote_ask_connect = Ligar

# draft
remote_ask_password = Palavra-passe

# draft
remote_configure_add_server_description = Adicionar um servidor: um remoto do rclone (armazenamento na nuvem, S3, WebDAV, SFTP e mais setenta), num formulário que o utilizador preenche; o que toma como base pode ser dado, nunca um segredo

# draft
remote_configure_added_obscured = { $server } foi adicionado. O rclone guarda os seus segredos apenas ofuscados: encriptar a sua configuração?

# draft
remote_configure_at_login = Ligar ao iniciar a sessão

# draft
remote_configure_at_login_encrypted = { $count ->
        [1] { $remotes } liga-se ao iniciar a sessão, o que uma configuração encriptada não permite: não há ninguém para dar a sua palavra-passe. Desligue Ligar ao iniciar a sessão primeiro.
       *[other] { $remotes } ligam-se ao iniciar a sessão, o que uma configuração encriptada não permite: não há ninguém para dar a sua palavra-passe. Desligue Ligar ao iniciar a sessão primeiro.
    }

# draft
remote_configure_at_login_failed = { $server } não foi definido para se ligar ao iniciar a sessão: { $error }

# draft
remote_configure_at_login_on = Ligar ao iniciar a sessão ✓

# draft
remote_configure_at_login_which = só os remotos do rclone e os servidores SFTP se ligam ao iniciar a sessão

# draft
remote_configure_connect_at_login = Ligar ao iniciar a sessão

# draft
remote_configure_connect_at_login_description = Fazer o gestor de serviços do sistema ligar um servidor quando o utilizador entra (uma unidade de utilizador do systemd, um agente de arranque, uma tarefa de início de sessão), ou deixar de o fazer; liga-o agora também. Só o que nada pede ao iniciar a sessão: um remoto da configuração do rclone não encriptada, um servidor SFTP em que se entra por chave

# draft
remote_configure_connects_at_login = { $server } liga-se ao iniciar a sessão

# draft
remote_configure_copied_what = a ligação pública

# draft
remote_configure_copy_public_link = Copiar ligação pública

# draft
remote_configure_encrypt = Encriptar a configuração do rclone…

# draft
remote_configure_encrypt_accept = Encriptar

# draft
remote_configure_encrypt_button = Encriptar…

# draft
remote_configure_encrypt_description = Encriptar o ficheiro de configuração do rclone, que guarda os segredos dos remotos apenas ofuscados, com uma palavra-passe que o utilizador escreve e pode guardar no porta-chaves

# draft
remote_configure_encrypt_intro = O rclone guarda as chaves e as palavras-passe dos seus remotos no ficheiro de configuração, apenas ofuscadas: qualquer pessoa que leia o ficheiro pode usá-las. Encriptado, abre-se com uma palavra-passe.

# draft
remote_configure_encrypt_keep = Guardar no porta-chaves

# draft
remote_configure_encrypt_keep_help = O Skwir então abre a configuração sem perguntar. O rclone num terminal pede-a, ou lê-a de RCLONE_CONFIG_PASS.

# draft
remote_configure_encrypt_password = Palavra-passe

# draft
remote_configure_encrypt_title = Encriptar a configuração do rclone

# draft
remote_configure_encrypted = a configuração do rclone está encriptada

# draft
remote_configure_encrypted_already = a configuração do rclone já está encriptada

# draft
remote_configure_forget_password = Esquecer a palavra-passe

# draft
remote_configure_keep_as_server_description = Tornar o endereço de uma pasta remota um servidor da secção Rede, guardado na lista do Skwir ou nas pastas de rede do KDE, sob o nome do seu marcador; o marcador, se houver, é retirado

# draft
remote_configure_kept_as_server = { $server } é um servidor da secção Rede, guardado { $kept }

# draft
remote_configure_mount_options_description = Escolher como um servidor é montado da próxima vez que se ligar: só de leitura, a cache de ficheiros e a largura de banda do rclone, a compressão do sshfs

# draft
remote_configure_moved_off_login = { $server } já não se liga ao iniciar a sessão: o seu endereço mudou

# draft
remote_configure_no_longer_at_login = { $server } já não se liga ao iniciar a sessão

# draft
remote_configure_no_public_link = Não foi criada nenhuma ligação pública: { $error }

# draft
remote_configure_not_done = { $done ->
        [added] O servidor não foi adicionado: { $error }
        [saved] O servidor não foi guardado: { $error }
        [signed_in] Falha ao entrar no servidor: { $error }
        [tested] O servidor não foi testado: { $error }
        [kept] O servidor não foi mantido: { $error }
       *[removed] O servidor não foi removido: { $error }
    }

# draft
remote_configure_not_encrypted = a configuração do rclone não foi encriptada: { $error }

# draft
remote_configure_options_not_at_login = As opções de montagem foram guardadas, mas ligar ao iniciar a sessão monta como antes: { $error }

# draft
remote_configure_options_saved = { $server } será montado assim da próxima vez que se ligar

# draft
remote_configure_options_unsaved = As opções de montagem não foram guardadas: { $error }

# draft
remote_configure_password_stays = A palavra-passe que o Skwir guarda para { $server } fica no porta-chaves: { $error }

# draft
remote_configure_passwords_differ = As duas palavras-passe são diferentes

# draft
remote_configure_public_link = Copiar ligação pública

# draft
remote_configure_public_link_description = Criar uma ligação pública para um ficheiro de um remoto cujo armazenamento o permite (a ligação de partilha de uma nuvem) e pô-la na área de transferência

# draft
remote_configure_public_link_menu = Oferecer uma ligação pública no menu de contexto

# draft
remote_configure_public_link_menu_description = O Copiar ligação pública do menu de contexto, para um ficheiro de um remoto cujo armazenamento o permite. Responde de memória

# draft
remote_configure_remove_intro = O Skwir esquece o servidor, guardado { $kept }: o que ele contém fica onde está, e adicioná-lo de novo trá-lo de volta.

# draft
remote_configure_remove_intro_password = O Skwir esquece o servidor, guardado { $kept }, e a palavra-passe que guarda para ele no porta-chaves: o que ele contém fica onde está, e adicioná-lo de novo trá-lo de volta.

# draft
remote_configure_remove_server_description = Remover um servidor depois de o utilizador confirmar, onde é guardado (a configuração do rclone, a lista do Skwir, as pastas de rede do KDE), com as suas opções de montagem e a entrada que o liga ao iniciar a sessão: o que ele contém fica onde está

# draft
remote_configure_saved = { $server } foi guardado

# draft
remote_configure_server_records_description = Cada servidor como as Definições o listam: o nome, o tipo e onde é guardado, o que a sua linha faz, e se o Skwir o altera (`fixed`: outro programa fá-lo)

# draft
remote_configure_servers_description = Os servidores da secção Rede da barra lateral, cada um alterado onde é guardado.

# draft
remote_configure_setup_key_login_description = Deixar o ssh entrar num servidor SFTP por chave, sem palavra-passe: uma chave que o agente ssh tem, a predefinida do utilizador, ou uma nova, com a sua metade pública adicionada às chaves autorizadas do servidor depois de o utilizador a escolher

# draft
remote_configure_test_server_description = Listar o topo de um remoto do rclone, como ligar faria, e dizer se responde

# draft
remote_configure_window_needed = isto pergunta-se num formulário, preenchido na janela do Skwir: abra-a primeiro

# draft
remote_connect = Ligar ao servidor

# draft
remote_connecting = A ligar…

# draft
remote_connectors_description = As ferramentas que montam um endereço sftp://, smb:// ou outro, tentadas por esta ordem entre as instaladas: sshfs, kmtp (um telemóvel que o KDE mantém), gvfs, kio, rclone, fstab.

# draft
remote_device_held = { $count ->
        [1] { $programs } mantém-no
       *[other] { $programs } mantêm-no
    } aberto, e só um programa de cada vez pode usar { $device ->
        [phone] um telemóvel
       *[camera] uma câmara
    }. Feche { $count ->
        [1] { $programs }
       *[other] esses programas
    } e tente de novo.

# draft
remote_device_held_through = { $count ->
        [1] { $programs } mantém-no
       *[other] { $programs } mantêm-no
    } aberto, e só um programa de cada vez pode usar { $device ->
        [phone] um telemóvel
       *[camera] uma câmara
    }. O Skwir abri-lo-ia através de { $holder }, mas { $why }; senão, feche { $count ->
        [1] { $programs }
       *[other] esses programas
    } e tente de novo.

# draft
remote_disconnect = Desligar

# draft
remote_disconnect_description = Largar uma pasta remota: o que a mostra di-lo, e volta a mostrá-la depois de se ligar

# draft
remote_disconnected = Desligado de { $name }

# draft
remote_disconnected_kept = Desligado de { $name }: { $count ->
        [one] { $count } ficheiro ainda não enviado fica na cache do rclone, enviado quando voltar a ligar-se
       *[other] { $count } ficheiros ainda não enviados ficam na cache do rclone, enviados quando voltar a ligar-se
    }

# draft
remote_disconnecting = A desligar…

# draft
remote_forget_password = Esquecer palavra-passe

# draft
remote_forget_password_description = Remover do porta-chaves a palavra-passe que o Skwir guarda para um servidor (nunca uma que outro programa guardou), perguntando antes ao utilizador na janela

# draft
remote_forget_password_menu = Esquecer palavra-passe

# draft
remote_fstab_administrator = o sistema montou-o: só um administrador o pode largar

# draft
remote_fstab_no_entry = nenhuma entrada de /etc/fstab que possa montar o nomeia

# draft
remote_fstab_not_mounted = o sistema não montou { $folder }: pode ainda estar a tentar

# draft
remote_gvfs_camera_label = { $device } (câmara)

# draft
remote_gvfs_connect_to = Ligar a { $host }?

# draft
remote_gvfs_linux_only = o GVfs só corre no Linux

# draft
remote_gvfs_no_address = o GVfs não indica nenhum endereço para esta montagem

# draft
remote_gvfs_no_bridge = o GVfs montou { $address }, mas a sua ponte FUSE não está em execução: o gvfsd-fuse está instalado?

# draft
remote_gvfs_no_folder = o GVfs montou { $address }, mas a sua pasta não está lá

# draft
remote_gvfs_proxy_user = o GVfs pede um nome de utilizador que não é o do servidor (um proxy), e o Skwir não o consegue pedir

# draft
remote_gvfs_without_bridge = o GVfs corre sem a sua ponte FUSE (gvfsd-fuse)

# draft
remote_gvfs_you_cancelled = cancelou a pergunta

# draft
remote_half_made = { $name } não acabou de ser configurado: Concluir a configuração… no seu menu

# draft
remote_keys_form_intro = A metade pública da sua chave é adicionada às chaves autorizadas do servidor: o ssh então entra com ela, sem palavra-passe. A metade privada nunca sai desta máquina. A palavra-passe do servidor é pedida uma vez.

# draft
remote_keys_form_passphrase = Frase-passe da nova chave

# draft
remote_keys_form_passphrase_help = Encripta uma chave nova: pedida quando é usada, a menos que o agente a guarde. Vazio para nenhuma.

# draft
remote_keys_keygen_no_passphrase = o ssh-keygen não recebeu a frase-passe

# draft
remote_keys_not_added_unsaid = o servidor não conseguiu adicionar as chaves: não disse porquê

# draft
remote_keys_passphrases_differ = As duas frases-passe são diferentes

# draft
remote_kio_keeps = o KIO mantém as suas pastas até a sessão terminar

# draft
remote_kio_no_folder = o kio-fuse montou-a, mas a sua pasta não está lá

# draft
remote_kmtp_not_held = o kmtpd do KDE não mantém este telemóvel

# draft
remote_login_needs_password = o servidor quer uma palavra-passe ou a frase-passe de uma chave: na entrada, não há ninguém para a fornecer (uma chave que o agente do ssh guarda, ou uma sem frase-passe, entra sozinha)

# draft
remote_login_rclone_encrypted = a configuração do rclone está encriptada: na entrada, não há ninguém para fornecer a palavra-passe

# draft
remote_login_rclone_remotes_only = só um remoto da configuração do rclone (rclone://nome/) se liga na entrada através do rclone: não há ninguém para fornecer a palavra-passe de um servidor

# draft
remote_login_sshfs_sftp_only = o sshfs só liga endereços SFTP

# draft
remote_login_unknown_host = o ssh ainda não conhece a identidade do servidor: ligue-se a ele uma vez primeiro

# draft
remote_lost = A ligação foi perdida: abra-a para ligar de novo

# draft
remote_mounter_connected_already = já está ligado

# draft
remote_mounter_trust = Ligar a este servidor?

# draft
remote_mounter_used_by = { $count ->
        [1] { $programs } está a usá-lo
       *[other] { $programs } estão a usá-lo
    }

# draft
remote_mounter_used_by_another = outro programa está a usá-lo

# draft
remote_mounter_you_cancelled = cancelou a pergunta

# draft
remote_nearby_wsdd_ended = o wsdd terminou ao iniciar ({ $status }): pode ser demasiado antigo para descobrir

# draft
remote_needs_kmtp = Abrir um telemóvel que o kmtpd do KDE mantém

# draft
remote_no_password_kept = O Skwir não guarda nenhuma palavra-passe para { $server }

# draft
remote_not_disconnected = { $name } não foi desligado: { $error }

# draft
remote_options_bandwidth_help = do rclone: 10M, ou o de envio e o de receção como 10M:1M; vazio para nenhum

# draft
remote_options_bandwidth_refused = Uma banda é uma taxa, como 10M ou 512k, ou a de envio e a de receção, como 10M:1M

# draft
remote_options_cache = Cache de ficheiros

# draft
remote_options_cache_automatic_detail = { $cache } aqui: { $why ->
        [wraps] encripta ou envolve outros remotos, cujos ficheiros Full manteria neste disco
        [near] está na rede local
       *[far] o que é lido é lido de novo deste disco
    }

# draft
remote_options_cache_help = O que o rclone mantém dos seus ficheiros neste disco

# draft
remote_options_cache_minimal = Cada leitura pergunta ao servidor; um ficheiro escrito por inteiro está nele assim que é fechado

# draft
remote_options_cache_writes = Os ficheiros escritos ficam neste disco e são enviados depois de fechados; cada leitura pergunta ao servidor

# draft
remote_options_compression_help = o ssh comprime o que envia (sshfs): mais rápido numa rede lenta, mais lento numa rápida

# draft
remote_options_intro = Usadas quando voltar a ligar-se, pelo rclone ou pelo sshfs. O GVfs e o KIO montam como o ambiente faz.

# draft
remote_options_read_only = Só de leitura

# draft
remote_options_save = Guardar

# draft
remote_password_for = Palavra-passe de { $label }

# draft
remote_password_forgotten = A palavra-passe foi esquecida

# draft
remote_password_not_forgotten = A palavra-passe não foi esquecida: { $error }

# draft
remote_password_not_kept = A palavra-passe não foi memorizada: { $why }

# draft
remote_plugin_description = Abrir endereços SFTP, SMB, WebDAV, FTP, NFS e rclone como pastas, pelo sshfs, pelo GVfs, pelo rclone ou pelas montagens do sistema; telemóveis e câmaras pelo GVfs

# draft
remote_provider_agent_connects = Um agente pede para se ligar a { $host }

# draft
remote_provider_agent_connects_detail = Pediu para abrir { $address }. Ao ligar, o servidor fica a saber quem é.

# draft
remote_provider_agent_opens_detail = Pediu para abrir { $address }.

# draft
remote_provider_camera_on = Uma câmara mostra os seus ficheiros enquanto está ligada.

# draft
remote_provider_connecting = A ligar a { $label }…

# draft
remote_provider_not_allowed = não o permitiu

# draft
remote_provider_not_connected = Não foi possível ligar a { $label }: { $error }

# draft
remote_provider_opening = A abrir { $label }…

# draft
remote_provider_phone_unlocked = Um telemóvel mostra os seus ficheiros depois de desbloqueado.

# draft
remote_provider_quitting = O Skwir está a sair

# draft
remote_provider_window_asks = Se o servidor pedir uma palavra-passe, ou confiança da primeira vez, a janela pergunta-lhe.

# draft
remote_rclone_config_password = Palavra-passe da configuração do rclone

# draft
remote_rclone_config_unsaid = o rclone não disse onde fica a sua configuração

# draft
remote_rclone_connected_already = já está ligado

# draft
remote_rclone_connection_refused = o servidor recusou a ligação

# draft
remote_rclone_keeps_no_link = { $path }: o rclone não mantém ligações

# draft
remote_rclone_login_refused = o servidor recusou a entrada (palavra-passe errada?)

# draft
remote_rclone_next = Seguinte

# draft
remote_rclone_no_link = o rclone não criou nenhuma ligação

# draft
remote_rclone_no_log_folder = nenhuma pasta para o seu registo

# draft
remote_rclone_no_reason = nenhum motivo indicado

# draft
remote_rclone_not_asked = o Skwir não o montou, por isso não se pode perguntar ao rclone

# draft
remote_rclone_not_obscured = o rclone não ofuscou a palavra-passe

# draft
remote_rclone_not_ours = o Skwir não o montou, por isso não o pode largar

# draft
remote_rclone_not_serving = o rclone não começou a servir a sua configuração

# draft
remote_rclone_option_advanced = { $option } é uma opção avançada: o utilizador define-a na janela

# draft
remote_rclone_option_secret = { $option } é um segredo: o utilizador escreve-o na janela

# draft
remote_rclone_provider = Fornecedor

# draft
remote_rclone_remove_intro = A configuração do rclone esquece { $remote }: o que ele contém fica onde está, e adicioná-lo de novo trá-lo de volta.

# draft
remote_rclone_remove_mounted_intro = A configuração do rclone esquece { $remote }: o que ele contém fica onde está, e adicioná-lo de novo trá-lo de volta. O Skwir desliga-o primeiro.

# draft
remote_rclone_save = Guardar

# draft
remote_rclone_trash_box = o lixo do Box

# draft
remote_rclone_trash_drive = o lixo do Google Drive

# draft
remote_rclone_trash_jottacloud = o lixo do Jottacloud

# draft
remote_rclone_trash_mega = o lixo do MEGA

# draft
remote_rclone_trash_onedrive = a reciclagem do OneDrive

# draft
remote_rclone_trash_pcloud = o lixo do pCloud

# draft
remote_rclone_trash_yandex = o lixo do Yandex Disk

# draft
remote_rclone_trying = A testar { $remote }

# draft
remote_rclone_trying_what = o rclone lista o seu topo, como ligar faria.

# draft
remote_rclone_unlisted_new = o rclone não conseguiu listá-lo: { $why }. Mantenha-o como está, ou volte e mude-o. O botão Cancelar remove-o.

# draft
remote_rclone_you_cancelled = cancelou a pergunta

# draft
remote_refresh_description = Ler de novo o que está montado e que servidores as ferramentas conhecem

# draft
remote_remembered_data = Os servidores cuja palavra-passe é guardada no porta-chaves, pelo seu endereço

# draft
remote_reopen_connect = Ligar a { $name }

# draft
remote_reopen_lost = A ligação a { $name } foi perdida

# draft
remote_reopen_not_connected = { $name } não está ligado

# draft
remote_sending = A enviar { $count ->
        [one] { $count } ficheiro
       *[other] { $count } ficheiros
    } para o servidor…

# draft
remote_server_form_add_smb = Adicionar partilha do Windows

# draft
remote_server_form_afp_detail = Um volume partilhado de um Mac ou NAS mais antigo

# draft
remote_server_form_edit_intro = Guardado { $kept }. As suas opções de montagem acompanham-no para um endereço novo.

# draft
remote_server_form_folder_help = Onde abrir, no servidor: vazio para o topo (SFTP: a sua pasta pessoal)

# draft
remote_server_form_ftp_detail = Os ficheiros de um servidor por FTP

# draft
remote_server_form_ftps_detail = Os ficheiros de um servidor por FTP com TLS

# draft
remote_server_form_host_help = O nome ou endereço dele: nas.local, ficheiros.exemplo.com, 192.168.1.20

# draft
remote_server_form_intro_kde = Guardado nas pastas de rede do KDE, onde o Dolphin também o lista. A palavra-passe é pedida quando se ligar pela primeira vez.

# draft
remote_server_form_intro_skwir = Guardado na lista de servidores do Skwir. A palavra-passe é pedida quando se ligar pela primeira vez.

# draft
remote_server_form_next = Seguinte

# draft
remote_server_form_nfs_detail = Uma pasta partilhada de um servidor Unix

# draft
remote_server_form_save = Guardar

# draft
remote_server_form_share = Partilha

# draft
remote_server_form_share_help = O nome da pasta partilhada, e uma pasta dela depois de /

# draft
remote_server_form_smb = Partilha do Windows (SMB)

# draft
remote_server_form_smb_detail = Uma pasta partilhada de um NAS ou de um computador

# draft
remote_server_form_user = Utilizador

# draft
remote_server_form_user_help = O nome com que entra; vazio para o seu (SFTP: como diz a sua configuração do ssh)

# draft
remote_server_form_volume_help = O nome do volume partilhado, e uma pasta dele depois de /

# draft
remote_servers_kde_read_only = a pasta de rede do KDE é só de leitura; mude-a onde é gerida

# draft
remote_sshfs_connection_refused = o servidor recusou a ligação

# draft
remote_sshfs_identity_changed = a identidade do servidor mudou desde a última vez que foi visto: o ssh recusa-o (veja ~/.ssh/known_hosts)

# draft
remote_sshfs_login_refused = o servidor recusou a entrada (palavra-passe errada, ou nenhuma chave que aceite)

# draft
remote_sshfs_not_windows = o sshfs não corre no Windows

# draft
remote_system_shares_elsewhere = as partilhas do próprio sistema são as do Windows e do macOS: aqui o sshfs, o GVfs, o KIO ou o rclone montam-nas

# draft
remote_system_shares_no_share = { $address } não nomeia nenhuma partilha: smb://servidor/partilha

# draft
remote_thumbnails_description = Para um remoto para o qual não escolheu nada no seu menu: Automático mostra-as só na rede local, já que ler cada imagem pela internet seria lento.

# draft
remote_thumbnails_menu_small = Ficheiros pequenos

# draft
remote_thumbnails_not_saved = A escolha de quando os ficheiros do remoto mostram miniaturas não foi guardada: { $error }

# draft
remote_thumbnails_of_description = Escolher quando os ficheiros de uma pasta remota mostram miniaturas: automatic, never, small ou always

# draft
remote_thumbnails_small = Ficheiros pequenos

# draft
remote_uploads_mount_gone = a montagem do rclone de { $path } desapareceu antes de o seu servidor ter o que foi escrito

# draft
remote_uploads_no_cache_mode = o rclone não disse que cache mantém

# draft
remote_uploads_refused = o servidor recusou { $name } { $tries ->
        [one] { $tries } vez
       *[other] { $tries } vezes
    }: o rclone mantém-no neste disco e tenta de novo

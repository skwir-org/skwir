# Catálogo de português (Brasil) de remote, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
remote_address_bad_device = { $text } não é o nome de um dispositivo

# draft
remote_address_bad_port = { $port } não é uma porta

# draft
remote_address_bad_remote = { $name } não é o nome de um remoto

# draft
remote_address_bad_server = { $host } não é o nome de um servidor

# draft
remote_address_bad_ssh_user = { $user } não é um nome de usuário que se possa dar ao ssh

# draft
remote_address_bad_user = { $user } não é um nome de usuário

# draft
remote_address_device_user = { $text }: o endereço de um dispositivo não nomeia usuário

# draft
remote_address_ipv6 = { $text } não tem ] para encerrar seu endereço IPv6

# draft
remote_address_no_protocol = { $text } não nomeia nenhum protocolo

# draft
remote_address_no_server = { $text } não nomeia nenhum servidor

# draft
remote_address_no_slashes = { $text } precisa de // antes do servidor

# draft
remote_address_not_protocol = { $scheme } não é um protocolo que o Skwir abra

# draft
remote_address_password = um endereço não guarda senha: o servidor a pede

# draft
remote_ask_connect = Conectar

# draft
remote_ask_password = Senha

# draft
remote_bucket_label = { $bucket } ({ $profile })

# draft
remote_cancelled = cancelado

# draft
remote_chosen_data = As miniaturas escolhidas para cada remoto, pelo endereço dele

# draft
remote_configure_add_as_server = Adicionar como servidor…

# draft
remote_configure_add_record = Adicionar servidor

# draft
remote_configure_add_server = Adicionar servidor…

# draft
remote_configure_add_server_description = Adicionar um servidor: um remoto do rclone (armazenamento em nuvem, S3, WebDAV, SFTP e mais setenta), num formulário que o usuário preenche; o que ele toma como base pode ser dado, nunca um segredo

# draft
remote_configure_add_server_menu = Adicionar servidor…

# draft
remote_configure_added = { $server } foi adicionado

# draft
remote_configure_added_obscured = { $server } foi adicionado. O rclone guarda os segredos dele apenas ofuscados: criptografar a configuração dele?

# draft
remote_configure_answers = { $server } responde

# draft
remote_configure_at_login = Conectar ao iniciar a sessão

# draft
remote_configure_at_login_encrypted = { $count ->
        [1] { $remotes } conecta ao iniciar a sessão, o que uma configuração criptografada não permite: não há ninguém para dar a senha dela. Desligue Conectar ao iniciar a sessão primeiro.
       *[other] { $remotes } conectam ao iniciar a sessão, o que uma configuração criptografada não permite: não há ninguém para dar a senha dela. Desligue Conectar ao iniciar a sessão primeiro.
    }

# draft
remote_configure_at_login_failed = { $server } não foi definido para conectar ao iniciar a sessão: { $error }

# draft
remote_configure_at_login_on = Conectar ao iniciar a sessão ✓

# draft
remote_configure_at_login_which = só remotos do rclone e servidores SFTP conectam ao iniciar a sessão

# draft
remote_configure_bookmark_stays = o marcador dele fica: { $error }

# draft
remote_configure_connect_at_login = Conectar ao iniciar a sessão

# draft
remote_configure_connect_at_login_description = Fazer o gerenciador de serviços do sistema conectar um servidor quando o usuário entra (uma unidade de usuário do systemd, um agente de login, uma tarefa de logon), ou deixar de fazê-lo; conecta agora também. Só o que nada pede ao iniciar a sessão: um remoto da configuração do rclone não criptografada, um servidor SFTP em que se entra por chave

# draft
remote_configure_connects_at_login = { $server } conecta ao iniciar a sessão

# draft
remote_configure_copied_what = o link público

# draft
remote_configure_copy_public_link = Copiar link público

# draft
remote_configure_does_not_answer = { $server } não responde: { $error }

# draft
remote_configure_edit_server = Editar servidor…

# draft
remote_configure_edit_server_description = Mudar um servidor no formulário dele: um remoto do rclone, ou um adicionado pelo endereço

# draft
remote_configure_edit_server_menu = Editar servidor…

# draft
remote_configure_encrypt = Criptografar a configuração do rclone…

# draft
remote_configure_encrypt_accept = Criptografar

# draft
remote_configure_encrypt_again = A mesma de novo

# draft
remote_configure_encrypt_button = Criptografar…

# draft
remote_configure_encrypt_description = Criptografar o arquivo de configuração do rclone, que guarda os segredos dos remotos apenas ofuscados, com uma senha que o usuário digita e pode guardar no chaveiro

# draft
remote_configure_encrypt_intro = O rclone guarda as chaves e senhas dos remotos dele no arquivo de configuração, apenas ofuscadas: qualquer um que leia o arquivo pode usá-las. Criptografado, ele se abre com uma senha.

# draft
remote_configure_encrypt_keep = Guardar no chaveiro

# draft
remote_configure_encrypt_keep_help = O Skwir então abre a configuração sem perguntar. O rclone num terminal a pede, ou a lê de RCLONE_CONFIG_PASS.

# draft
remote_configure_encrypt_password = Senha

# draft
remote_configure_encrypt_title = Criptografar a configuração do rclone

# draft
remote_configure_encrypted = a configuração do rclone está criptografada

# draft
remote_configure_encrypted_already = a configuração do rclone já está criptografada

# draft
remote_configure_finish = Concluir a configuração…

# draft
remote_configure_forget_password = Esquecer a senha

# draft
remote_configure_keep_as_server = Manter como servidor

# draft
remote_configure_keep_as_server_description = Tornar o endereço de uma pasta remota um servidor da seção Rede, guardado na lista do Skwir ou nas pastas de rede do KDE, sob o nome do marcador dele; o marcador, se houver, é retirado

# draft
remote_configure_keep_as_server_item = Manter como servidor

# draft
remote_configure_keep_as_server_menu = Oferecer Manter como servidor no menu de um local

# draft
remote_configure_keep_as_server_menu_description = O Manter como servidor de um local da barra lateral, para o endereço de uma pasta remota que ainda não é servidor (o de um marcador). Responde de memória

# draft
remote_configure_kept_as_server = { $server } é um servidor da seção Rede, guardado { $kept }

# draft
remote_configure_kept_by_tools = { $protocol } é mantido pelo rclone ou pelas ferramentas da AWS

# draft
remote_configure_kept_elsewhere = { $server } está { $kept }: mude-o lá

# draft
remote_configure_kept_stays = O que o Skwir guardou para { $server } fica: { $error }

# draft
remote_configure_key_login = Configurar entrada por chave…

# draft
remote_configure_key_login_failed = A entrada por chave não foi configurada em { $server }: { $error }

# draft
remote_configure_key_login_sftp = a entrada por chave é do ssh: só servidores SFTP

# draft
remote_configure_mount_options = Opções de montagem…

# draft
remote_configure_mount_options_button = Opções de montagem…

# draft
remote_configure_mount_options_description = Escolher como um servidor é montado na próxima vez que conectar: somente leitura, o cache de arquivos e a largura de banda do rclone, a compressão do sshfs

# draft
remote_configure_moved_off_login = { $server } não conecta mais ao iniciar a sessão: o endereço dele mudou

# draft
remote_configure_nearby_menu = Menu de um servidor dos Dispositivos próximos

# draft
remote_configure_nearby_menu_description = Os itens do menu de contexto para o único servidor selecionado no local Dispositivos próximos: Adicionar como servidor…, com o formulário preenchido com o nome e o endereço que ele anunciou, onde nenhum servidor tem esse endereço. Responde de memória

# draft
remote_configure_no_longer_at_login = { $server } não conecta mais ao iniciar a sessão

# draft
remote_configure_no_options = nenhuma ferramenta com que o Skwir monta { $protocol } aceita opções

# draft
remote_configure_no_public_link = Nenhum link público foi feito: { $error }

# draft
remote_configure_not_done = { $done ->
        [added] O servidor não foi adicionado: { $error }
        [saved] O servidor não foi salvo: { $error }
        [signed_in] Falha ao entrar no servidor: { $error }
        [tested] O servidor não foi testado: { $error }
        [kept] O servidor não foi guardado: { $error }
       *[removed] O servidor não foi removido: { $error }
    }

# draft
remote_configure_not_encrypted = a configuração do rclone não foi criptografada: { $error }

# draft
remote_configure_not_remote = ele não está numa pasta remota

# draft
remote_configure_nothing_to_link = nada a que ligar

# draft
remote_configure_options_not_at_login = As opções de montagem foram salvas, mas conectar ao iniciar a sessão monta como antes: { $error }

# draft
remote_configure_options_saved = { $server } será montado assim na próxima vez que conectar

# draft
remote_configure_options_unsaved = As opções de montagem não foram salvas: { $error }

# draft
remote_configure_password_stays = A senha que o Skwir guarda para { $server } fica no chaveiro: { $error }

# draft
remote_configure_passwords_differ = As duas senhas são diferentes

# draft
remote_configure_public_link = Copiar link público

# draft
remote_configure_public_link_description = Criar um link público para um arquivo de um remoto cujo armazenamento permite (o link de compartilhamento de uma nuvem) e pô-lo na área de transferência

# draft
remote_configure_public_link_menu = Oferecer um link público no menu de contexto

# draft
remote_configure_public_link_menu_description = O Copiar link público do menu de contexto, para um arquivo de um remoto cujo armazenamento permite. Responde de memória

# draft
remote_configure_reconnect = Entrar de novo…

# draft
remote_configure_reconnect_description = Entrar de novo, pelo navegador, num remoto do rclone cujo acesso expirou ou foi revogado

# draft
remote_configure_record_kept = { $kind } · { $kept }

# draft
remote_configure_record_kind = Tipo

# draft
remote_configure_record_name = Nome

# draft
remote_configure_record_unfinished = { $kind } · { $kept } · configuração não concluída

# draft
remote_configure_remove = Remover

# draft
remote_configure_remove_intro = O Skwir esquece o servidor, guardado { $kept }: o que ele contém fica onde está, e adicioná-lo de novo o traz de volta.

# draft
remote_configure_remove_intro_password = O Skwir esquece o servidor, guardado { $kept }, e a senha que guarda para ele no chaveiro: o que ele contém fica onde está, e adicioná-lo de novo o traz de volta.

# draft
remote_configure_remove_server = Remover servidor…

# draft
remote_configure_remove_server_description = Remover um servidor depois que o usuário confirmar, onde ele é guardado (a configuração do rclone, a lista do Skwir, as pastas de rede do KDE), com as opções de montagem dele e a entrada que o conecta ao iniciar a sessão: o que ele contém fica onde está

# draft
remote_configure_remove_server_menu = Remover servidor…

# draft
remote_configure_remove_title = Remover { $server }?

# draft
remote_configure_removed = { $server } foi removido

# draft
remote_configure_saved = { $server } foi salvo

# draft
remote_configure_server_records = Servidores

# draft
remote_configure_server_records_description = Cada servidor como as Configurações o listam: o nome, o tipo e onde ele é guardado, o que a linha dele faz, e se o Skwir o altera (`fixed`: outro programa o faz)

# draft
remote_configure_servers = Servidores

# draft
remote_configure_servers_description = Os servidores da seção Rede da barra lateral, cada um alterado onde é guardado.

# draft
remote_configure_servers_description_more = Os adicionados pelo endereço estão na lista do Skwir ou nas pastas de rede do KDE; os remotos do rclone, na configuração do próprio rclone, onde o rclone num terminal também os encontra.

# draft
remote_configure_setup_key_login = Configurar entrada por chave…

# draft
remote_configure_setup_key_login_description = Deixar o ssh entrar num servidor SFTP por chave, sem senha: uma chave que o agente ssh tem, a padrão do usuário, ou uma nova, com a metade pública dela adicionada às chaves autorizadas do servidor depois que o usuário a escolheu

# draft
remote_configure_sign_in_again = Entrar de novo…

# draft
remote_configure_signed_in = { $server } entrou de novo

# draft
remote_configure_stays_mounted = ele fica montado: { $error }

# draft
remote_configure_test = Testar

# draft
remote_configure_test_server = Testar servidor

# draft
remote_configure_test_server_description = Listar o topo de um remoto do rclone, como conectar faria, e dizer se ele responde

# draft
remote_configure_test_server_menu = Testar servidor

# draft
remote_configure_turned_off = as pastas remotas estão desligadas

# draft
remote_configure_unknown_server = nenhum servidor é conhecido em { $address }

# draft
remote_configure_window_needed = isto se pergunta num formulário, preenchido na janela do Skwir: abra-a primeiro

# draft
remote_connect = Conectar a servidor

# draft
remote_connect_description = Abrir uma pasta remota pelo endereço (sftp://, smb://, dav://, ftp://, nfs://, afp://, rclone://)

# draft
remote_connecting = Conectando…

# draft
remote_connectors = Ferramentas que abrem endereços

# draft
remote_connectors_description = As ferramentas que montam um endereço sftp://, smb:// ou outro, tentadas nesta ordem entre as instaladas: sshfs, kmtp (um telefone que o KDE mantém), gvfs, kio, rclone, fstab.

# draft
remote_connectors_description_more = No ambiente do KDE, o kio vem antes do gvfs.

# draft
remote_device_held = { $count ->
        [1] { $programs } o mantém
       *[other] { $programs } o mantêm
    } aberto, e só um programa por vez pode usar { $device ->
        [phone] um celular
       *[camera] uma câmera
    }. Encerre { $count ->
        [1] { $programs }
       *[other] eles
    } e tente de novo.

# draft
remote_device_held_through = { $count ->
        [1] { $programs } o mantém
       *[other] { $programs } o mantêm
    } aberto, e só um programa por vez pode usar { $device ->
        [phone] um celular
       *[camera] uma câmera
    }. O Skwir o abriria por meio de { $holder }, mas { $why }; senão, encerre { $count ->
        [1] { $programs }
       *[other] eles
    } e tente de novo.

# draft
remote_device_not_mounted = Não montado. Clique para montar e abrir.

# draft
remote_disconnect = Desconectar

# draft
remote_disconnect_description = Soltar uma pasta remota: o que a mostra diz isso, e a mostra de novo depois de conectar

# draft
remote_disconnected = Desconectado de { $name }

# draft
remote_disconnected_kept = Desconectado de { $name }: { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    } ainda não enviados ficam no cache do rclone, enviados quando ele conectar de novo

# draft
remote_disconnecting = Desconectando…

# draft
remote_forget_password = Esquecer senha

# draft
remote_forget_password_description = Remover do chaveiro a senha que o Skwir guarda para um servidor (nunca uma que outro programa guardou), perguntando antes ao usuário na janela

# draft
remote_forget_password_menu = Esquecer senha

# draft
remote_fstab = as montagens do sistema

# draft
remote_fstab_administrator = o sistema o montou: só um administrador pode soltá-lo

# draft
remote_fstab_linux_only = o fstab só é lido no Linux

# draft
remote_fstab_no_entry = nenhuma entrada de /etc/fstab que você possa montar o nomeia

# draft
remote_fstab_not_mounted = o sistema não montou { $folder }: ele pode ainda estar tentando

# draft
remote_gvfs_camera_label = { $device } (câmera)

# draft
remote_gvfs_connect_to = Conectar a { $host }?

# draft
remote_gvfs_device_silent = ele não respondeu em { $seconds ->
        [one] { $seconds } segundo
       *[other] { $seconds } segundos
    }

# draft
remote_gvfs_ios_label = { $device } (iOS)

# draft
remote_gvfs_linux_only = o GVfs só roda no Linux

# draft
remote_gvfs_mtp_label = { $device } (MTP)

# draft
remote_gvfs_no_address = o GVfs não informa nenhum endereço para esta montagem

# draft
remote_gvfs_no_bridge = o GVfs montou { $address }, mas sua ponte FUSE não está rodando: o gvfsd-fuse está instalado?

# draft
remote_gvfs_no_folder = o GVfs montou { $address }, mas sua pasta não está lá

# draft
remote_gvfs_other_label = { $host } ({ $kind })

# draft
remote_gvfs_proxy_user = o GVfs pede um nome de usuário que não é o do servidor (um proxy), e o Skwir não consegue pedi-lo

# draft
remote_gvfs_server_silent = { $host } não respondeu em { $seconds ->
        [one] { $seconds } segundo
       *[other] { $seconds } segundos
    }

# draft
remote_gvfs_without_bridge = o GVfs roda sem sua ponte FUSE (gvfsd-fuse)

# draft
remote_gvfs_you_cancelled = você cancelou

# draft
remote_half_made = { $name } não terminou de ser configurado: Concluir configuração… no menu dele

# draft
remote_keys_already_there = já existe uma chave em { $path }

# draft
remote_keys_comment_line = o comentário de uma chave é uma linha

# draft
remote_keys_form_accept = Configurar

# draft
remote_keys_form_again = A mesma de novo

# draft
remote_keys_form_intro = A metade pública da sua chave é adicionada às chaves autorizadas do servidor: o ssh então entra com ela, sem senha. A metade privada nunca sai desta máquina. A senha do servidor é pedida uma vez.

# draft
remote_keys_form_key = Chave

# draft
remote_keys_form_passphrase = Senha da nova chave

# draft
remote_keys_form_passphrase_help = Criptografa uma chave nova: pedida quando ela é usada, a menos que o agente a guarde. Vazio para nenhuma.

# draft
remote_keys_form_title = Configurar entrada por chave em { $server }

# draft
remote_keys_had_it = { $server } já tinha a chave: o ssh entra com ela

# draft
remote_keys_in_agent = { $key }, no agente ssh

# draft
remote_keys_in_file = { $key }, em { $file }

# draft
remote_keys_key = { $comment } ({ $kind })

# draft
remote_keys_keygen_failed = o ssh-keygen falhou: { $said }

# draft
remote_keys_keygen_no_passphrase = o ssh-keygen não recebeu a senha

# draft
remote_keys_keygen_no_public = o ssh-keygen não gravou nenhuma chave pública

# draft
remote_keys_new = Uma chave nova

# draft
remote_keys_new_made_in = Criada em { $folder }

# draft
remote_keys_no_home = não há pasta pessoal para as chaves do ssh

# draft
remote_keys_no_runtime = não há pasta de execução

# draft
remote_keys_no_such_key = essa chave não existe

# draft
remote_keys_none_chosen = nenhuma chave foi escolhida

# draft
remote_keys_none_offered = o ssh não oferece nenhuma chave, e uma nova seria criada por cima da que está em { $path }

# draft
remote_keys_not_added = o servidor não conseguiu adicionar as chaves: { $why }

# draft
remote_keys_not_added_unsaid = o servidor não conseguiu adicionar as chaves: ele não disse por quê

# draft
remote_keys_not_taken = A chave está em { $server }, mas o ssh não entra com ela: o servidor pode não aceitar chaves

# draft
remote_keys_passphrases_differ = As duas senhas são diferentes

# draft
remote_keys_refused = o servidor recusou as chaves: { $said }

# draft
remote_keys_set_up = A entrada por chave está configurada em { $server }

# draft
remote_keys_sftp_only = a entrada por chave é configurada para servidores SFTP

# draft
remote_keys_unread = não foi possível ler as chaves autorizadas do servidor: { $said }

# draft
remote_kio_could_not = o KIO não conseguiu abri-la: { $reason }

# draft
remote_kio_could_not_open = o KIO não conseguiu abri-la

# draft
remote_kio_keeps = o KIO mantém suas pastas até a sessão terminar

# draft
remote_kio_linux_only = as pastas do KIO (kio-fuse) só existem no Linux

# draft
remote_kio_no_answer = o kio-fuse não respondeu

# draft
remote_kio_no_folder = o kio-fuse a montou, mas sua pasta não está lá

# draft
remote_kio_opens_no = o KIO não abre nenhum endereço { $protocol }

# draft
remote_kmtp_not_held = o kmtpd do KDE não mantém este celular

# draft
remote_kmtpd = o kmtpd do KDE

# draft
remote_kmtpd_linux_only = o kmtpd do KDE só é alcançado no Linux

# draft
remote_login_needs_password = o servidor quer uma senha ou a senha de uma chave: na entrada, não há ninguém para fornecê-la (uma chave que o agente do ssh guarda, ou uma sem senha, entra sozinha)

# draft
remote_login_no_folder = não há pasta onde montar

# draft
remote_login_no_runtime = não há pasta de execução onde montar

# draft
remote_login_not_reached = ele não foi alcançado, para saber se entra sozinho: { $why }

# draft
remote_login_rclone_encrypted = a configuração do rclone é criptografada: na entrada, não há ninguém para fornecer a senha

# draft
remote_login_rclone_no_remote = a configuração do rclone não nomeia nenhum remoto { $remote }

# draft
remote_login_rclone_not_yet = Montar os remotos do rclone ainda não está disponível em { $system }

# draft
remote_login_rclone_remotes_only = só um remoto da configuração do rclone (rclone://nome/) conecta na entrada por meio do rclone: não há ninguém para fornecer a senha de um servidor

# draft
remote_login_sshfs_sftp_only = o sshfs conecta apenas endereços SFTP

# draft
remote_login_unknown_host = o ssh ainda não conhece a identidade do servidor: conecte-se a ele uma vez primeiro

# draft
remote_lost = A conexão foi perdida: abra-a para conectar de novo

# draft
remote_macfuse_missing = o macFUSE ou o FUSE-T não está instalado

# draft
remote_mount_options_menu = Opções de montagem…

# draft
remote_mounter_connected_already = ele já está conectado

# draft
remote_mounter_ended = ele terminou ({ $status })

# draft
remote_mounter_no_runtime_folder = não há pasta de execução onde montar

# draft
remote_mounter_no_runtime_folder_at_all = não há pasta de execução

# draft
remote_mounter_nothing_mounted = ele disse que montou, mas nada está montado lá

# draft
remote_mounter_trust = Conectar a este servidor?

# draft
remote_mounter_used_by = { $count ->
        [1] { $programs } o está usando
       *[other] { $programs } o estão usando
    }

# draft
remote_mounter_used_by_another = outro programa o está usando

# draft
remote_mounter_you_cancelled = você cancelou

# draft
remote_nearby_browser_failed = { $finder }: { $error }

# draft
remote_nearby_empty = Nenhum servidor encontrado por perto

# draft
remote_nearby_empty_detail = Servidores que se anunciam nesta rede (um NAS, um Mac, um PC com Windows) aparecem aqui, encontrados pelo Avahi e pelo wsdd enquanto este local é mostrado.

# draft
remote_nearby_failures = { $first }; { $then }

# draft
remote_nearby_no_runtime = nenhuma pasta de execução

# draft
remote_nearby_none_answers = Servidores próximos são encontrados pelo Avahi ou pelo wsdd, e nenhum dos dois responde aqui ({ $why })

# draft
remote_nearby_not_yet = Encontrar servidores próximos ainda não está disponível em { $system }

# draft
remote_nearby_server_kind = servidor { $protocol }

# draft
remote_nearby_title = Dispositivos próximos
    .gender = masculine
    .definite = os Dispositivos próximos
    .de = dos Dispositivos próximos
    .em = nos Dispositivos próximos

# draft
remote_nearby_wsdd_ended = o wsdd terminou ao iniciar ({ $status }): ele pode ser antigo demais para descobrir

# draft
remote_nearby_wsdd_no_start = o wsdd não iniciou

# draft
remote_needs_gio = Abrir endereços pelo GVfs, os remotos do ambiente

# draft
remote_needs_kmtp = Abrir um celular que o kmtpd do KDE mantém

# draft
remote_needs_rclone = Abrir os remotos do rclone e outros endereços

# draft
remote_needs_sshfs = Abrir endereços SFTP pelo seu ssh

# draft
remote_no_password_kept = O Skwir não guarda nenhuma senha para { $server }

# draft
remote_no_tool = nenhuma ferramenta que o Skwir conhece abre endereços { $protocol }

# draft
remote_not_disconnected = { $name } não foi desconectado: { $error }

# draft
remote_not_installed = { $program } não está instalado

# draft
remote_not_mounted_there = nenhuma pasta remota está montada lá

# draft
remote_nothing_installed = nada instalado consegue abri-lo: { $why }

# draft
remote_options_bandwidth = Limite de banda

# draft
remote_options_bandwidth_help = do rclone: 10M, ou o de envio e o de recebimento como 10M:1M; vazio para nenhum

# draft
remote_options_bandwidth_refused = Uma banda é uma taxa, como 10M ou 512k, ou a de envio e a de recebimento, como 10M:1M

# draft
remote_options_cache = Cache de arquivos

# draft
remote_options_cache_automatic = automático

# draft
remote_options_cache_automatic_detail = { $cache } aqui: { $why ->
        [wraps] ele criptografa ou envolve outros remotos, cujos arquivos Full manteria neste disco
        [near] ele está na rede local
       *[far] o que é lido é lido de novo deste disco
    }

# draft
remote_options_cache_full = O que é lido e escrito fica neste disco por uma hora: lido de novo dele, enviado depois de fechado, tentado de novo

# draft
remote_options_cache_help = O que o rclone mantém de seus arquivos neste disco

# draft
remote_options_cache_minimal = Cada leitura pergunta ao servidor; um arquivo escrito por inteiro está nele assim que é fechado

# draft
remote_options_cache_off = Nada é mantido neste disco: alguns programas não conseguem escrever

# draft
remote_options_cache_writes = Os arquivos escritos ficam neste disco e são enviados depois de fechados; cada leitura pergunta ao servidor

# draft
remote_options_compression = Compressão

# draft
remote_options_compression_help = o ssh compacta o que envia (sshfs): mais rápido em uma rede lenta, mais lento em uma rápida

# draft
remote_options_data = As opções de montagem escolhidas para cada servidor, pelo endereço dele

# draft
remote_options_intro = Usadas quando ele conectar de novo, pelo rclone ou pelo sshfs. O GVfs e o KIO montam como o ambiente faz.

# draft
remote_options_read_only = Somente leitura

# draft
remote_options_read_only_help = Nada é escrito lá, por nenhum programa

# draft
remote_options_save = Salvar

# draft
remote_options_title = Opções de montagem de { $server }

# draft
remote_password_for = Senha de { $label }

# draft
remote_password_forgotten = A senha foi esquecida

# draft
remote_password_not_forgotten = A senha não foi esquecida: { $error }

# draft
remote_password_not_kept = A senha não foi lembrada: { $why }

# draft
remote_plugin_description = Abrir endereços SFTP, SMB, WebDAV, FTP, NFS e rclone como pastas, pelo sshfs, pelo GVfs, pelo rclone ou pelas montagens do sistema; celulares e câmeras pelo GVfs

# draft
remote_plugin_title = Pastas remotas

# draft
remote_provider_agent_connects = Um agente pede para conectar a { $host }

# draft
remote_provider_agent_connects_detail = Ele pediu para abrir { $address }. Conectar diz ao servidor quem você é.

# draft
remote_provider_agent_opens = Um agente pede para abrir { $label }

# draft
remote_provider_agent_opens_detail = Ele pediu para abrir { $address }.

# draft
remote_provider_camera_on = Uma câmera mostra seus arquivos enquanto está ligada.

# draft
remote_provider_connecting = Conectando a { $label }…

# draft
remote_provider_not_allowed = você não permitiu

# draft
remote_provider_not_connected = Não foi possível conectar a { $label }: { $error }

# draft
remote_provider_not_opened = Não foi possível abrir { $label }: { $error }

# draft
remote_provider_opening = Abrindo { $label }…

# draft
remote_provider_phone_unlocked = Um celular mostra seus arquivos depois de desbloqueado.

# draft
remote_provider_quitting = O Skwir está saindo

# draft
remote_provider_window_asks = Se o servidor pedir uma senha, ou confiança na primeira vez, a janela pergunta a você.

# draft
remote_rclone_add = Adicionar

# draft
remote_rclone_add_kind = Adicionar { $kind }

# draft
remote_rclone_add_server = Adicionar servidor

# draft
remote_rclone_add_server_intro = Um servidor pelo seu endereço, guardado na lista do Skwir ou nas pastas de rede do KDE, ou um remoto do rclone, guardado na configuração do próprio rclone, onde o rclone de um terminal também o encontra.

# draft
remote_rclone_answer = Resposta

# draft
remote_rclone_config_open = Abrir

# draft
remote_rclone_config_password = Senha da configuração do rclone

# draft
remote_rclone_config_unsaid = o rclone não disse onde fica sua configuração

# draft
remote_rclone_connected_already = ele já está conectado

# draft
remote_rclone_connection_refused = o servidor recusou a conexão

# draft
remote_rclone_continue = Continuar

# draft
remote_rclone_edit = Editar { $remote }

# draft
remote_rclone_include = Incluir { $remote }

# draft
remote_rclone_keep_it = Manter

# draft
remote_rclone_keeps_no_link = { $path }: o rclone não mantém links

# draft
remote_rclone_kind_detail = { $kind }: um remoto do rclone

# draft
remote_rclone_kind_field = Tipo de armazenamento

# draft
remote_rclone_login_refused = o servidor recusou a entrada (senha errada?)

# draft
remote_rclone_login_refused_rc = a entrada dele foi recusada

# draft
remote_rclone_mount_late = o rclone não o montou a tempo

# draft
remote_rclone_name = Nome

# draft
remote_rclone_name_end = O nome de um remoto termina sem espaço

# draft
remote_rclone_name_help = Como a barra lateral e o rclone o chamam: letras a–z, dígitos e _ - . +

# draft
remote_rclone_name_letters = O nome de um remoto contém apenas letras, dígitos, espaços e _ - . + @

# draft
remote_rclone_name_needed = Um remoto precisa de um nome

# draft
remote_rclone_name_start = O nome de um remoto não começa com - nem com espaço

# draft
remote_rclone_name_taken = o rclone já tem um remoto chamado { $remote }

# draft
remote_rclone_next = Próximo

# draft
remote_rclone_no_answer = { $remote } não responde

# draft
remote_rclone_no_kind = o rclone não tem o tipo de armazenamento { $kind }

# draft
remote_rclone_no_link = o rclone não criou nenhum link

# draft
remote_rclone_no_log_folder = nenhuma pasta para o log dele

# draft
remote_rclone_no_mounts_folder = não há pasta onde montar

# draft
remote_rclone_no_option = { $kind } não tem a opção { $option }

# draft
remote_rclone_no_reason = nenhum motivo informado

# draft
remote_rclone_no_remote = nenhum remoto montado

# draft
remote_rclone_no_remote_named = a configuração do rclone não nomeia nenhum remoto { $remote }

# draft
remote_rclone_no_runtime_folder = nenhuma pasta de execução

# draft
remote_rclone_no_such_host = o nome do servidor não foi encontrado

# draft
remote_rclone_no_such_name = o rclone não aceita esse nome

# draft
remote_rclone_no_such_remote = a configuração do rclone não nomeia esse remoto

# draft
remote_rclone_not_asked = o Skwir não o montou, então não dá para perguntar ao rclone

# draft
remote_rclone_not_obscured = o rclone não ocultou a senha

# draft
remote_rclone_not_ours = o Skwir não o montou, então não pode soltá-lo

# draft
remote_rclone_not_reached = o rclone não foi alcançado para soltá-lo

# draft
remote_rclone_not_serving = o rclone não começou a servir sua configuração

# draft
remote_rclone_ok = OK

# draft
remote_rclone_on_remotes = Sobre outros remotos

# draft
remote_rclone_option_advanced = { $option } é uma opção avançada: o usuário a define na janela

# draft
remote_rclone_option_secret = { $option } é um segredo: o usuário o digita na janela

# draft
remote_rclone_provider = Provedor

# draft
remote_rclone_rc_login = o rclone recusou { $method }: a entrada dele foi recusada

# draft
remote_rclone_rc_no_http = a resposta do rclone a { $method } não é HTTP

# draft
remote_rclone_rc_refused = o rclone recusou { $method }: { $why }

# draft
remote_rclone_remove = Remover

# draft
remote_rclone_remove_intro = A configuração do rclone esquece { $remote }: o que ele contém fica onde está, e adicioná-lo de novo o traz de volta.

# draft
remote_rclone_remove_mounted_intro = A configuração do rclone esquece { $remote }: o que ele contém fica onde está, e adicioná-lo de novo o traz de volta. O Skwir o desconecta primeiro.

# draft
remote_rclone_remove_title = Remover { $remote }?

# draft
remote_rclone_save = Salvar

# draft
remote_rclone_scheme = o rclone não abre endereços { $scheme }

# draft
remote_rclone_server_label = { $name } ({ $kind })

# draft
remote_rclone_set_up = Configurar { $remote }

# draft
remote_rclone_sign_in = Entrar em { $remote }

# draft
remote_rclone_sign_in_page = Abrir a página de entrada

# draft
remote_rclone_sign_in_waiting = Termine de entrar no seu navegador: o rclone espera a resposta. Se nenhuma página abriu, abra-a aqui.

# draft
remote_rclone_stopped = o rclone parou

# draft
remote_rclone_storage = Armazenamento

# draft
remote_rclone_trash_box = a lixeira do Box

# draft
remote_rclone_trash_drive = a lixeira do Google Drive

# draft
remote_rclone_trash_jottacloud = a lixeira do Jottacloud

# draft
remote_rclone_trash_mega = a lixeira do MEGA

# draft
remote_rclone_trash_onedrive = a lixeira do OneDrive

# draft
remote_rclone_trash_pcloud = a lixeira do pCloud

# draft
remote_rclone_trash_yandex = a lixeira do Yandex Disk

# draft
remote_rclone_trying = Tentando { $remote }

# draft
remote_rclone_trying_what = o rclone lista o topo dele, como conectar faria.

# draft
remote_rclone_unlisted = o rclone não conseguiu listá-lo: { $why }. Mantenha-o como está, ou volte e mude-o.

# draft
remote_rclone_unlisted_new = o rclone não conseguiu listá-lo: { $why }. Mantenha-o como está, ou volte e mude-o. O botão Cancelar o remove.

# draft
remote_rclone_unmount_late = o rclone não o soltou

# draft
remote_rclone_unsaid = { $path } não pode ser dito ao rclone

# draft
remote_rclone_you_cancelled = você cancelou

# draft
remote_refresh = Atualizar pastas remotas

# draft
remote_refresh_description = Ler de novo o que está montado e quais servidores as ferramentas conhecem

# draft
remote_remembered_data = Os servidores cuja senha é guardada no chaveiro, pelo endereço deles

# draft
remote_reopen_connect = Conectar a { $name }

# draft
remote_reopen_lost = A conexão com { $name } foi perdida

# draft
remote_reopen_not_connected = { $name } não está conectado

# draft
remote_rsync_between = o rsync copia entre esta máquina e um servidor

# draft
remote_rsync_failed = o rsync falhou ({ $status }): { $said }

# draft
remote_rsync_unnamed = { $path } tem um nome que não pode ser dado ao rsync

# draft
remote_runs_failed = { $tool } falhou ({ $status }): { $said }

# draft
remote_sending = Enviando { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    } para o servidor…

# draft
remote_server_form_add = Adicionar

# draft
remote_server_form_add_afp = Adicionar volume AFP

# draft
remote_server_form_add_dav = Adicionar servidor WebDAV

# draft
remote_server_form_add_davs = Adicionar servidor WebDAV (HTTPS)

# draft
remote_server_form_add_ftp = Adicionar servidor FTP

# draft
remote_server_form_add_ftps = Adicionar servidor FTP (TLS)

# draft
remote_server_form_add_intro = Um servidor pelo seu endereço. Com o rclone instalado, mais setenta tipos de armazenamento.

# draft
remote_server_form_add_nfs = Adicionar exportação NFS

# draft
remote_server_form_add_other = Adicionar { $kind }

# draft
remote_server_form_add_server = Adicionar servidor

# draft
remote_server_form_add_sftp = Adicionar servidor SFTP

# draft
remote_server_form_add_smb = Adicionar compartilhamento do Windows

# draft
remote_server_form_afp = Volume AFP

# draft
remote_server_form_afp_detail = Um volume compartilhado de um Mac ou NAS mais antigo

# draft
remote_server_form_already = { $server } já é um servidor, nesse endereço

# draft
remote_server_form_dav = Servidor WebDAV

# draft
remote_server_form_dav_detail = Nextcloud, ownCloud e outros, por HTTP

# draft
remote_server_form_davs = Servidor WebDAV (HTTPS)

# draft
remote_server_form_davs_detail = Nextcloud, ownCloud e outros

# draft
remote_server_form_domain = Domínio

# draft
remote_server_form_domain_help = O domínio ou grupo de trabalho do Windows, onde o servidor pede um

# draft
remote_server_form_edit = Editar { $server }

# draft
remote_server_form_edit_intro = Guardado { $kept }. Suas opções de montagem o acompanham a um endereço novo.

# draft
remote_server_form_export = Exportação

# draft
remote_server_form_export_help = O caminho da pasta exportada no servidor: /srv/fotos

# draft
remote_server_form_folder = Pasta

# draft
remote_server_form_folder_help = Onde abrir, no servidor: vazio para o topo (SFTP: sua pasta pessoal)

# draft
remote_server_form_ftp = Servidor FTP

# draft
remote_server_form_ftp_detail = Os arquivos de um servidor por FTP

# draft
remote_server_form_ftps = Servidor FTP (TLS)

# draft
remote_server_form_ftps_detail = Os arquivos de um servidor por FTP com TLS

# draft
remote_server_form_host = Servidor

# draft
remote_server_form_host_help = O nome ou endereço dele: nas.local, arquivos.exemplo.com, 192.168.1.20

# draft
remote_server_form_host_needed = Um servidor é necessário

# draft
remote_server_form_intro_kde = Guardado nas pastas de rede do KDE, onde o Dolphin também o lista. A senha é pedida quando ele conectar pela primeira vez.

# draft
remote_server_form_intro_skwir = Guardado na lista de servidores do Skwir. A senha é pedida quando ele conectar pela primeira vez.

# draft
remote_server_form_kind = Tipo de servidor

# draft
remote_server_form_name = Nome

# draft
remote_server_form_name_help = Como a barra lateral o chama; o próprio nome do endereço onde vazio

# draft
remote_server_form_next = Próximo

# draft
remote_server_form_nfs = Exportação NFS

# draft
remote_server_form_nfs_detail = Uma pasta compartilhada de um servidor Unix

# draft
remote_server_form_no_part = o endereço de um servidor não tem a parte { $key }

# draft
remote_server_form_port = Porta

# draft
remote_server_form_port_refused = Uma porta é um número de 1 a 65535

# draft
remote_server_form_save = Salvar

# draft
remote_server_form_section = Servidores, pelo endereço

# draft
remote_server_form_sftp = Servidor SFTP

# draft
remote_server_form_sftp_detail = Um computador alcançado por ssh

# draft
remote_server_form_share = Compartilhamento

# draft
remote_server_form_share_help = O nome da pasta compartilhada, e uma pasta dela depois de /

# draft
remote_server_form_smb = Compartilhamento do Windows (SMB)

# draft
remote_server_form_smb_detail = Uma pasta compartilhada de um NAS ou de um computador

# draft
remote_server_form_user = Usuário

# draft
remote_server_form_user_help = O nome com que você entra; vazio para o seu (SFTP: como sua configuração do ssh diz)

# draft
remote_server_form_volume = Volume

# draft
remote_server_form_volume_help = O nome do volume compartilhado, e uma pasta dele depois de /

# draft
remote_servers_kde_read_only = a pasta de rede do KDE é somente leitura; mude-a onde é gerenciada

# draft
remote_servers_kept_automatic = Automático

# draft
remote_servers_kept_dolphin = um dos locais do Dolphin

# draft
remote_servers_kept_fstab = no fstab do sistema

# draft
remote_servers_kept_in = Onde os servidores são guardados

# draft
remote_servers_kept_in_description = Onde um servidor adicionado pelo endereço é guardado.

# draft
remote_servers_kept_in_description_more = Automático: nas pastas de rede do KDE no ambiente do KDE, onde o Dolphin também os lista, e na lista do próprio Skwir nos demais; um tipo que o KIO não abre (FTPS, AFP) sempre na do Skwir.

# draft
remote_servers_kept_kde = nas pastas de rede do KDE

# draft
remote_servers_kept_rclone = na configuração do rclone

# draft
remote_servers_kept_skwir = na lista do Skwir

# draft
remote_servers_kio_opens_no = o KIO não abre nenhum endereço { $protocol }

# draft
remote_servers_list = Os servidores adicionados pelo endereço que o próprio Skwir guarda: o nome e o endereço de cada um

# draft
remote_servers_no_kde_folder = não há pasta de dados para as pastas de rede do KDE

# draft
remote_servers_none_kept = nenhum servidor é guardado em { $address }

# draft
remote_servers_other_there = outro servidor é guardado nesse endereço

# draft
remote_servers_taken = { $name } já é um servidor, nesse endereço

# draft
remote_sftp_from_here = o sftp copia desta máquina para um servidor, ou dentro de um

# draft
remote_sftp_onto_server = o sftp copia para um servidor

# draft
remote_sftp_unsaid = { $path } não pode ser dito ao sftp

# draft
remote_share_label = { $share } em { $server }

# draft
remote_ssh_still_there = { $path } ainda está lá

# draft
remote_sshfs_connection_refused = o servidor recusou a conexão

# draft
remote_sshfs_identity_changed = a identidade do servidor mudou desde a última vez que foi visto: o ssh o recusa (veja ~/.ssh/known_hosts)

# draft
remote_sshfs_identity_unconfirmed = a identidade do servidor não foi confirmada

# draft
remote_sshfs_login_refused = o servidor recusou a entrada (senha errada, ou nenhuma chave que ele aceite)

# draft
remote_sshfs_name_not_found = o nome do servidor não foi encontrado

# draft
remote_sshfs_no_answer = o servidor não respondeu

# draft
remote_sshfs_not_windows = o sshfs não roda no Windows

# draft
remote_system_shares_elsewhere = os compartilhamentos do próprio sistema são os do Windows e do macOS: aqui o sshfs, o GVfs, o KIO ou o rclone os montam

# draft
remote_system_shares_login_refused = o servidor recusou a entrada

# draft
remote_system_shares_no_share = { $address } não nomeia nenhum compartilhamento: smb://servidor/compartilhamento

# draft
remote_thumbnails = Miniaturas em pastas remotas

# draft
remote_thumbnails_always = Sempre

# draft
remote_thumbnails_automatic = Automático

# draft
remote_thumbnails_choice = Miniaturas

# draft
remote_thumbnails_description = Para um remoto para o qual você não escolheu nada no menu dele: Automático as mostra só na rede local, já que ler cada imagem pela internet seria lento.

# draft
remote_thumbnails_menu_always = Sempre

# draft
remote_thumbnails_menu_automatic = Automático

# draft
remote_thumbnails_menu_never = Nunca

# draft
remote_thumbnails_menu_small = Arquivos pequenos

# draft
remote_thumbnails_never = Nunca

# draft
remote_thumbnails_not_saved = A escolha de quando os arquivos do remoto mostram miniaturas não foi salva: { $error }

# draft
remote_thumbnails_of = Miniaturas de um remoto

# draft
remote_thumbnails_of_description = Escolher quando os arquivos de uma pasta remota mostram miniaturas: automatic, never, small ou always

# draft
remote_thumbnails_rule = uma regra é automatic, never, small ou always

# draft
remote_thumbnails_small = Arquivos pequenos

# draft
remote_thumbnails_submenu = Miniaturas

# draft
remote_tool_failed = { $tool }: { $error }

# draft
remote_tool_unknown = o Skwir não conhece a ferramenta que o montou

# draft
remote_tools_failed = { $failures }

# draft
remote_unfinished_data = Os remotos do rclone que o Skwir começou a configurar e não terminou, por nome

# draft
remote_uploads_mount_gone = a montagem do rclone de { $path } sumiu antes de seu servidor ter o que foi escrito

# draft
remote_uploads_never_queued = { $path } nunca chegou à fila do rclone: um programa ainda o mantém aberto lá, e o servidor não o tem

# draft
remote_uploads_no_answer = o rclone não respondeu em { $seconds } s: o servidor dele pode ter parado de responder

# draft
remote_uploads_no_cache_mode = o rclone não disse qual cache mantém

# draft
remote_uploads_refused = o servidor recusou { $name } { $tries ->
        [one] { $tries } vez
       *[other] { $tries } vezes
    }: o rclone o mantém neste disco e tenta de novo

# draft
remote_winfsp_loopback = uma montagem no Windows responde no loopback

# draft
remote_winfsp_missing = o WinFsp não está instalado: o rclone monta por meio dele no Windows

# draft
remote_winfsp_no_login_folder = nenhuma pasta para a entrada dele

# draft
remote_remembered_group = Servidores

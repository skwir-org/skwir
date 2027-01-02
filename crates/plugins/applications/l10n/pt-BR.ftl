# Catálogo de português (Brasil) do skwir-plugin-applications, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
applications_another_at_work = Nada foi alterado: outro programa está instalando ou removendo pacotes há mais de um minuto. Tente novamente quando ele terminar

# draft
applications_archive_device = { $name } contém { $file }, um dispositivo ou um pipe: nenhum aplicativo precisa disso

# draft
applications_archive_encrypted = { $name } está criptografado: extraia-o primeiro e depois instale o que ele contém

# draft
applications_archive_no_program = { $name } não contém nenhum aplicativo

# draft
applications_archive_too_large = { $name } contém mais de { $size }, mais do que um aplicativo contém

# draft
applications_archive_too_many = { $name } contém mais arquivos do que um aplicativo

# draft
applications_archive_unsafe = Não é seguro extrair { $name }: { $file } sairia da pasta dele

# draft
applications_cannot_install = O { $manager } não pode instalar { $name }: { $why }

# draft
applications_cannot_uninstall = O { $manager } não pode desinstalar { $name }: { $why }

# draft
applications_empty = Nenhum aplicativo

# draft
applications_empty_detail = Solte aqui o arquivo de um aplicativo para instalá-lo. Você vê o que isso faz antes que algo mude.

# draft
applications_empty_detail_lists = Os aplicativos que você instala são listados aqui

# draft
applications_file_changed = { $name } mudou desde que foi examinado: instale-o de novo

# draft
applications_flatpak_gone = { $name } já estava desinstalado

# draft
applications_flatpak_has = { $name } já está instalado: o flatpak o atualiza

# draft
applications_flatpak_install = instalar { $name } ({ $id }) de { $file } com flatpak

# draft
applications_flatpak_installed = { $name } instalado

# draft
applications_flatpak_no_id = { $name } não é o nome de um aplicativo Flatpak

# draft
applications_flatpak_remove = desinstalar { $name } ({ $id }) com flatpak

# draft
applications_flatpak_removed = { $name } desinstalado

# draft
applications_flatpak_there = { $name } já estava instalado

# draft
applications_flatpak_unread = { $name } não diz o que instala: pode estar danificado

# draft
applications_format_archive = Arquivo compactado

# draft
applications_format_deb = Pacote do Debian

# draft
applications_format_pacman = Pacote do Arch Linux

# draft
applications_format_rpm = Pacote RPM

# draft
applications_gone = { $name } não está mais lá

# draft
applications_in_settings = { $name } é desinstalado nas Configurações do Windows, em Aplicativos

# draft
applications_install = Instalar aplicativo

# draft
applications_install_description = Instalar os aplicativos que os arquivos selecionados contêm (plano), no Linux: uma AppImage, um arquivo compactado ou um Flatpak só para você, um pacote do sistema para todos, com a senha de um administrador. Nada é executado para examiná-los

# draft
applications_install_into = instalar { $application } em { $into }

# draft
applications_install_plan = instalar { $application }

# draft
applications_install_several = instalar { $count ->
        [one] { $count } aplicativo
       *[other] { $count } aplicativos
    }

# draft
applications_installed_into = { $application } instalado

# draft
applications_installer_silent = { $name } foi entregue ao instalador da área de trabalho, que ainda não respondeu

# draft
applications_kept_elsewhere = { $name } tem arquivos onde o Skwir não altera nada ({ $path }): use o instalador da sua área de trabalho

# draft
applications_kind = Aplicativo

# draft
applications_left = { $name } ainda está lá ({ $path }) e continua listado como instalado

# draft
applications_list = listar { $name } como instalado

# draft
applications_list_all = Listar aplicativos

# draft
applications_list_all_description = Retornar os aplicativos instalados neste computador: o identificador, o nome e o arquivo de cada um, e se ele é desinstalado daqui

# draft
applications_listed = { $name } listado como instalado

# draft
applications_menu = O menu de um aplicativo

# draft
applications_menu_description = Os itens do menu de contexto para os aplicativos selecionados, e Instalar para um arquivo que contém um. Responde da memória

# draft
applications_menu_file = Mostrar arquivo na pasta

# draft
applications_menu_install = Instalar…

# draft
applications_menu_open = Abrir

# draft
applications_needed = { $name } não pode ser desinstalado: { $count ->
        [one] { $packages } precisa dele
       *[other] { $packages } precisam dele
    }

# draft
applications_no_agent = Nada foi alterado: nenhum programa em execução pede a senha de um administrador. A maioria dos ambientes inicia um com a sessão; no Hyprland, no Sway e em outros como eles, instale um agente do polkit (hyprpolkitagent, lxqt-policykit…) e faça com que ele seja iniciado com a sessão

# draft
applications_no_application = { $name } não é um aplicativo que o Skwir possa instalar

# draft
applications_no_helper = { $name } é um pacote do sistema: para instalá-lo daqui, o Skwir também precisa ter sido instalado pelo pacote da sua distribuição, com o auxiliar de pacotes dele

# draft
applications_no_memory = Não há memória suficiente para instalar { $name }: ele está em uma unidade criptografada, então nenhuma cópia dele é feita em um disco

# draft
applications_no_room = Não há espaço no disco do sistema para instalar { $name }

# draft
applications_not_a_package = { $name } não é um nome de pacote

# draft
applications_not_a_program = { $file }, em { $name }, não é um programa

# draft
applications_not_allowed = Nada foi alterado: a senha de um administrador não foi informada, não era a correta, ou este usuário não pode fazer isso

# draft
applications_not_beside = { $name } não pode ser instalado junto com { $packages }: o { $manager } teria que remover isso para dar lugar a ele. Desinstale primeiro o que você não quer mais.

# draft
applications_not_from_here = { $name } ainda não pode ser desinstalado daqui: veio com o sistema, ou foi colocado lá manualmente

# draft
applications_not_yet = instalar { $name } daqui ainda não está disponível no { $system }: abra o arquivo em vez disso

# draft
applications_note_adds = Nos seus aplicativos ele vai se chamar: { $names }.

# draft
applications_note_arch = { $name } foi feito para processadores { $arch } e o deste computador é { $here }: provavelmente não vai abrir.

# draft
applications_note_brings = O { $manager } também baixa e instala, ou atualiza, { $packages }. Desfazer os deixa onde estão.

# draft
applications_note_brings_unknown = O { $manager } também pode baixar e instalar, ou atualizar, o que precisar. Ele não disse o quê, nem se a instalação é possível: se não for, nada é alterado. Desfazer deixa onde está o que veio junto.

# draft
applications_note_brought = O pacote { $package } também trouxe { $names }: tudo é desinstalado junto.

# draft
applications_note_brought_unknown = Tudo o que o pacote { $package } trouxe sai junto com ele, inclusive outros aplicativos, se houver.

# draft
applications_note_download = O arquivo só diz onde está o aplicativo: o flatpak o baixa de { $host }.

# draft
applications_note_download_rest = O que mais ele precisa, e as atualizações dele, o flatpak baixa de { $host }.

# draft
applications_note_files = { $format }, { $size } depois de instalado. Só você o terá, e nenhuma senha é necessária. Desfazer o remove.

# draft
applications_note_flatpak = Só você o terá, e nenhuma senha é necessária. O Skwir não sabe quais arquivos e links ele abre, nem o que ele pode usar do seu computador: quem o fez escolheu isso.

# draft
applications_note_flatpak_undo = Desfazer desinstala o aplicativo. O que o flatpak instala para ele funcionar permanece.

# draft
applications_note_flatpak_unsigned = O arquivo não traz nenhuma chave para verificar o que é baixado: continue só se você confia nesses sites.

# draft
applications_note_flatpak_update = Ele já está instalado: isto põe no lugar dele o que o arquivo contém, e Desfazer não traz o outro de volta.

# draft
applications_note_from = Ele vem de { $file }.

# draft
applications_note_from_archive = Ele vem de { $file } e inicia { $program }, que está nele.

# draft
applications_note_given = Um script ou um agente escreveu este plano. Um aplicativo, depois de aberto, roda com as suas permissões: continue só com o que você conhece.

# draft
applications_note_leaves = O arquivo está em uma unidade criptografada: depois de instalado, o aplicativo fica fora dela, sem a proteção dela.

# draft
applications_note_opens = Ele diz abrir { $kinds }: arquivos e links desses tipos abrem com ele onde você não escolheu outro aplicativo.

# draft
applications_note_package = O sistema pede a senha de um administrador. Os scripts de um pacote são executados como administrador.

# draft
applications_note_package_again = Esta versão já está instalada: ela é instalada de novo, a partir deste arquivo. Desfazer não traz de volta os arquivos que estão lá agora.

# draft
applications_note_package_older = Ele é mais antigo que { $before }, que está instalado e cujo lugar ele toma. Desfazer não traz esse de volta.

# draft
applications_note_package_remove = O sistema pede a senha de um administrador. Desfazer não o traz de volta.

# draft
applications_note_package_update = Ele toma o lugar de { $before }, e Desfazer não traz esse de volta.

# draft
applications_note_removes = O { $manager } remove { $packages } por causa dele, e Desfazer não traz isso de volta.

# draft
applications_note_signed = Este pacote é assinado por um autor em que este computador confia.

# draft
applications_note_stranger = Este pacote é assinado por alguém que este computador não conhece: nada aqui pode dizer quem o fez. Continue só se você confia no lugar de onde ele veio.

# draft
applications_note_takes_over = Isto toma o lugar de { $old }, que tem outro nome: continue só se { $new } for o novo nome de { $old }.

# draft
applications_note_uninstall = O que ele guarda na sua pasta pessoal, as configurações dele e os seus documentos, fica.

# draft
applications_note_unread = Ele também adiciona aplicativos que não puderam ser lidos: não se sabe como se chamam nem o que abrem.

# draft
applications_note_unsigned = Este pacote não é assinado: nada aqui pode dizer quem o fez, nem se foi alterado depois. Continue só se você confia no lugar de onde ele veio.

# draft
applications_note_update = { $format }, { $size } depois de instalado. Só você o terá, e nenhuma senha é necessária. A versão que ele substitui vai para a lixeira.

# draft
applications_open = Abrir aplicativo

# draft
applications_open_description = Iniciar os aplicativos selecionados no local Aplicativos, ou o indicado

# draft
applications_other_manager = { $name } não pode ser instalado daqui ({ $format }): os pacotes deste sistema são de outro tipo, ou de um gerenciador com que o Skwir ainda não trabalha

# draft
applications_other_system = { $name } é para { $system }: não pode ser instalado no { $here }

# draft
applications_others = { $count ->
        [one] mais { $count }
       *[other] mais { $count }
    }

# draft
applications_package_install_from = instalar { $application } de { $file } para todos, com { $manager }

# draft
applications_package_installed = { $application } instalado

# draft
applications_package_not_there = { $name } já estava desinstalado

# draft
applications_package_there = { $application } já estava instalado

# draft
applications_package_unclear = { $name } não diz claramente o que instala: pode estar danificado, ou ter sido feito para enganar

# draft
applications_package_uninstall = desinstalar { $name } (pacote { $package }) para todos, com { $manager }

# draft
applications_package_uninstalled = { $name } desinstalado

# draft
applications_plugin_description = Lista os aplicativos deste computador: abra um, desinstale um e, no Linux, solte ali uma AppImage, um arquivo compactado, um Flatpak ou um pacote para instalá-lo, depois de ver o que isso faz

# draft
applications_plugin_off = Instalar aplicativos precisa do plugin Aplicativos ativado

# draft
applications_plugin_title = Aplicativos

# draft
applications_read_only = { $name } não pode ser instalado daqui ({ $format }): os arquivos deste sistema só mudam com as atualizações dele. Uma AppImage ou um Flatpak do aplicativo pode ser instalado

# draft
applications_record_changed = O que está instalado mudou nesse meio-tempo: tente de novo

# draft
applications_record_held = Outro programa está alterando a lista de aplicativos instalados e não termina: tente de novo

# draft
applications_record_unread = Não é possível ler a lista de aplicativos instalados ({ $name })

# draft
applications_release = { $name } { $version }

# draft
applications_release_shown = { $shown } ({ $name }) { $version }

# draft
applications_release_shown_unknown = { $shown } ({ $name })

# draft
applications_release_unknown = { $name }

# draft
applications_requirement = A instalação de aplicativos que vêm em um arquivo compactado

# draft
applications_requirement_packages = Instalar e desinstalar os pacotes do sistema

# draft
applications_says_other = { $name } não é o que este plano diz: contém { $application }

# draft
applications_show = Ir para os aplicativos

# draft
applications_show_description = Mostrar no painel os aplicativos instalados neste computador

# draft
applications_system_package = { $name } é um pacote do sistema, instalado para todos: este tipo ainda não pode ser instalado daqui

# draft
applications_task_look = Examinar { $name }

# draft
applications_task_look_several = Examinar { $count ->
        [one] { $count } arquivo
       *[other] { $count } arquivos
    }

# draft
applications_task_uninstall = Examinar o que está instalado

# draft
applications_title = Aplicativos
    .gender = masculine
    .definite = os Aplicativos
    .de = dos Aplicativos
    .em = nos Aplicativos

# draft
applications_twice = { $name } foi dado duas vezes: instale um arquivo dele por vez

# draft
applications_uninstall = Desinstalar aplicativo

# draft
applications_uninstall_description = Desinstalar os aplicativos selecionados no local Aplicativos, ou o indicado (plano): o que foi instalado só para você vai para a lixeira, ou é removido pelo Flatpak; um pacote do sistema é removido para todos pelo gerenciador dele, com a senha de um administrador

# draft
applications_uninstall_one = desinstalar { $name }

# draft
applications_uninstall_plan = desinstalar { $name }

# draft
applications_uninstall_several = desinstalar { $count ->
        [one] { $count } aplicativo
       *[other] { $count } aplicativos
    }

# draft
applications_uninstall_verb = Desinstalar…

# draft
applications_uninstalled_one = { $name } desinstalado

# draft
applications_unknown = nenhum aplicativo assim está instalado

# draft
applications_unlist = listar { $name } como não mais instalado

# draft
applications_unlisted = { $name } listado como não mais instalado

# draft
applications_update = substituir { $before } por { $now } em { $into }

# draft
applications_updated = { $before } substituído por { $now }

# draft
applications_work_folder = Uma pasta para onde copiar o arquivo

# draft
applications_would_remove = Nada foi instalado: o { $manager } também removeria { $packages }, o que a revisão não dizia

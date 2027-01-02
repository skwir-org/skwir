# Catálogo de português (Portugal) de applications, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
applications_another_at_work = Nada foi alterado: outro programa está a instalar ou a remover pacotes há mais de um minuto. Tente novamente quando este terminar

# draft
applications_archive_device = { $name } contém { $file }, um dispositivo ou um pipe: nenhuma aplicação precisa disso

# draft
applications_archive_encrypted = { $name } está encriptado: extraia-o primeiro e depois instale o que ele contém

# draft
applications_archive_no_program = { $name } não contém nenhuma aplicação

# draft
applications_archive_too_large = { $name } contém mais de { $size }, mais do que uma aplicação contém

# draft
applications_archive_too_many = { $name } contém mais ficheiros do que uma aplicação

# draft
applications_archive_unsafe = Não é seguro extrair { $name }: { $file } sairia da sua pasta

# draft
applications_empty = Nenhuma aplicação

# draft
applications_empty_detail = Largue aqui o ficheiro de uma aplicação para a instalar. Vê o que isso faz antes de algo mudar.

# draft
applications_empty_detail_lists = As aplicações que instala são listadas aqui

# draft
applications_file_changed = { $name } mudou desde que foi examinado: volte a instalá-lo

# draft
applications_flatpak_gone = { $name } já estava desinstalada

# draft
applications_flatpak_has = { $name } já está instalada: o flatpak atualiza-a

# draft
applications_flatpak_installed = { $name } instalada

# draft
applications_flatpak_no_id = { $name } não é o nome de uma aplicação Flatpak

# draft
applications_flatpak_removed = { $name } desinstalada

# draft
applications_flatpak_there = { $name } já estava instalada

# draft
applications_format_archive = Arquivo comprimido

# draft
applications_gone = { $name } já não está lá

# draft
applications_in_settings = { $name } é desinstalado nas Definições do Windows, em Aplicações

# draft
applications_install = Instalar aplicação

# draft
applications_install_description = Instalar as aplicações que os ficheiros selecionados contêm (plano), no Linux: uma AppImage, um arquivo comprimido ou um Flatpak só para si, um pacote do sistema para todos, com a palavra-passe de um administrador. Nada é executado para os examinar

# draft
applications_install_several = instalar { $count ->
        [one] { $count } aplicação
       *[other] { $count } aplicações
    }

# draft
applications_installer_silent = { $name } foi entregue ao instalador do ambiente de trabalho, que ainda não respondeu

# draft
applications_kept_elsewhere = { $name } tem ficheiros onde o Skwir não altera nada ({ $path }): use o instalador do seu ambiente de trabalho

# draft
applications_kind = Aplicação

# draft
applications_left = { $name } ainda está lá ({ $path }) e continua listada como instalada

# draft
applications_list = listar { $name } como instalada

# draft
applications_list_all = Listar aplicações

# draft
applications_list_all_description = Devolver as aplicações instaladas neste computador: o identificador, o nome e o ficheiro de cada uma, e se é desinstalada daqui

# draft
applications_listed = { $name } listada como instalada

# draft
applications_menu = O menu de uma aplicação

# draft
applications_menu_description = Os itens do menu de contexto para as aplicações selecionadas, e Instalar para um ficheiro que contém uma. Responde da memória

# draft
applications_menu_file = Mostrar ficheiro na pasta

# draft
applications_needed = { $name } não pode ser desinstalada: { $count ->
        [one] { $packages } precisa dela
       *[other] { $packages } precisam dela
    }

# draft
applications_no_agent = Nada foi alterado: nenhum programa em execução pede a palavra-passe de um administrador. A maioria dos ambientes inicia um com a sessão; no Hyprland, no Sway e noutros como eles, instale um agente do polkit (hyprpolkitagent, lxqt-policykit…) e faça com que seja iniciado com a sessão

# draft
applications_no_application = { $name } não é uma aplicação que o Skwir possa instalar

# draft
applications_no_helper = { $name } é um pacote do sistema: para o instalar daqui, o Skwir também tem de ter sido instalado pelo pacote da sua distribuição, com o seu auxiliar de pacotes

# draft
applications_no_memory = Não há memória suficiente para instalar { $name }: está numa unidade cifrada, por isso não é feita nenhuma cópia num disco

# draft
applications_not_allowed = Nada foi alterado: a palavra-passe de um administrador não foi introduzida, não era a correta, ou este utilizador não o pode fazer

# draft
applications_not_beside = { $name } não pode ser instalado juntamente com { $packages }: o { $manager } teria de remover isso para lhe dar lugar. Desinstale primeiro o que já não quer.

# draft
applications_not_from_here = { $name } ainda não pode ser desinstalada daqui: veio com o sistema, ou foi lá colocada manualmente

# draft
applications_not_yet = instalar { $name } daqui ainda não está disponível no { $system }: abra antes o ficheiro

# draft
applications_note_adds = Nas suas aplicações vai chamar-se: { $names }.

# draft
applications_note_arch = { $name } foi feita para processadores { $arch } e o deste computador é { $here }: provavelmente não vai abrir.

# draft
applications_note_brings = O { $manager } também transfere e instala, ou atualiza, { $packages }. Desfazer deixa-os onde estão.

# draft
applications_note_brings_unknown = O { $manager } também pode transferir e instalar, ou atualizar, o que precisar. Não disse o quê, nem se a instalação é possível: se não for, nada é alterado. Desfazer deixa onde está o que veio com ele.

# draft
applications_note_brought_unknown = Tudo o que o pacote { $package } trouxe sai com ele, incluindo outras aplicações, se as houver.

# draft
applications_note_download = O ficheiro só diz onde está a aplicação: o flatpak transfere-a de { $host }.

# draft
applications_note_download_rest = O que mais lhe é necessário, e as suas atualizações, o flatpak transfere de { $host }.

# draft
applications_note_files = { $format }, { $size } depois de instalado. Fica só na sua conta, e não é necessária nenhuma palavra-passe. Desfazer remove-o.

# draft
applications_note_flatpak = Só você a terá, e não é necessária nenhuma palavra-passe. O Skwir não sabe que ficheiros e ligações ela abre, nem o que pode usar do seu computador: quem a fez escolheu isso.

# draft
applications_note_flatpak_undo = Anular desinstala a aplicação. O que o flatpak instala para ela funcionar permanece.

# draft
applications_note_flatpak_unsigned = O ficheiro não traz nenhuma chave para verificar o que é transferido: continue só se confiar nestes sites.

# draft
applications_note_flatpak_update = Já está instalada: isto põe no seu lugar o que o ficheiro contém, e Desfazer não traz a outra de volta.

# draft
applications_note_from = Vem de { $file }.

# draft
applications_note_from_archive = Vem de { $file } e inicia { $program }, que está nele.

# draft
applications_note_given = Um script ou um agente escreveu este plano. Uma aplicação, depois de aberta, é executada com as suas permissões: continue apenas com o que conhece.

# draft
applications_note_leaves = O ficheiro está numa unidade encriptada: depois de instalada, a aplicação fica fora dela e deixa de estar protegida por ela.

# draft
applications_note_opens = Diz abrir { $kinds }: ficheiros e ligações destes tipos abrem com ela onde não escolheu outra aplicação.

# draft
applications_note_package = O sistema pede a palavra-passe de um administrador. Os scripts de um pacote são executados como administrador.

# draft
applications_note_package_again = Esta versão já está instalada: é instalada de novo, a partir deste ficheiro. Desfazer não traz de volta os ficheiros que lá estão agora.

# draft
applications_note_package_remove = O sistema pede a palavra-passe de um administrador. Desfazer não o traz de volta.

# draft
applications_note_signed = Este pacote está assinado por um autor em que este computador confia.

# draft
applications_note_stranger = Este pacote está assinado por alguém que este computador não conhece: nada aqui pode dizer quem o fez. Continue apenas se confia no sítio de onde veio.

# draft
applications_note_uninstall = O que ela guarda na sua pasta pessoal, as definições dela e os seus documentos, fica.

# draft
applications_note_unread = Também adiciona aplicações que não foi possível ler: não se sabe como se chamam nem o que abrem.

# draft
applications_note_unsigned = Este pacote não está assinado: nada aqui pode dizer quem o fez, nem se foi alterado depois. Continue apenas se confia no sítio de onde veio.

# draft
applications_note_update = { $format }, { $size } depois de instalado. Fica só na sua conta, e não é necessária nenhuma palavra-passe. A versão que substitui vai para o lixo.

# draft
applications_open = Abrir aplicação

# draft
applications_open_description = Iniciar as aplicações selecionadas no local Aplicações, ou a indicada

# draft
applications_other_manager = { $name } não pode ser instalado daqui ({ $format }): os pacotes deste sistema são de outro tipo, ou de um gestor com que o Skwir ainda não trabalha

# draft
applications_package_not_there = { $name } já estava desinstalada

# draft
applications_package_uninstalled = { $name } desinstalada

# draft
applications_plugin_description = Lista as aplicações deste computador: abra uma, desinstale uma e, no Linux, largue ali uma AppImage, um arquivo comprimido, um Flatpak ou um pacote para o instalar, depois de ver o que isso faz

# draft
applications_plugin_off = Instalar aplicações precisa do plugin Aplicações ativado

# draft
applications_plugin_title = Aplicações

# draft
applications_read_only = { $name } não pode ser instalado daqui ({ $format }): os ficheiros deste sistema só mudam com as suas atualizações. Pode ser instalada uma AppImage ou um Flatpak da aplicação

# draft
applications_record_changed = O que está instalado mudou entretanto: tente novamente

# draft
applications_record_held = Outro programa está a alterar a lista de aplicações instaladas e não termina: tente novamente

# draft
applications_record_unread = Não é possível ler a lista de aplicações instaladas ({ $name })

# draft
applications_requirement = A instalação de aplicações que vêm num arquivo comprimido

# draft
applications_show = Ir para as aplicações

# draft
applications_show_description = Mostrar no painel as aplicações instaladas neste computador

# draft
applications_task_look_several = Examinar { $count ->
        [one] { $count } ficheiro
       *[other] { $count } ficheiros
    }

# draft
applications_title = Aplicações
    .gender = feminine
    .definite = as Aplicações
    .de = das Aplicações
    .em = nas Aplicações

# draft
applications_twice = { $name } foi dada duas vezes: instale um ficheiro de cada vez

# draft
applications_uninstall = Desinstalar aplicação

# draft
applications_uninstall_description = Desinstalar as aplicações selecionadas no local Aplicações, ou a indicada (plano): o que foi instalado só para si vai para o lixo, ou é removido pelo Flatpak; um pacote do sistema é removido para todos pelo seu gestor, com a palavra-passe de um administrador

# draft
applications_uninstall_several = desinstalar { $count ->
        [one] { $count } aplicação
       *[other] { $count } aplicações
    }

# draft
applications_unknown = nenhuma aplicação assim está instalada

# draft
applications_unlist = listar { $name } como já não instalada

# draft
applications_unlisted = { $name } listada como já não instalada

# draft
applications_work_folder = Uma pasta para onde copiar o ficheiro

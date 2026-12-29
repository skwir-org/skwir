# Catálogo de português (Portugal) de platform, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
access_ace_user = utilizador { $user }: { $how ->
        [deny] negado: { $rights }
       *[allow] { $rights }
    }

# draft
access_acl_default = Predefinição para novos itens

# draft
access_acl_user = utilizador { $user }: { $permissions }

# draft
access_rights_full = controlo total

# draft
apps_default_refused = o sistema não tornou { $app } a aplicação predefinida

# draft
apps_default_unanswered = o sistema não disse se { $app } é a aplicação predefinida

# draft
apps_list_read_only = a lista de aplicações predefinidas é só de leitura; mude-a onde é gerida

# draft
apps_no_command = { $app } não tem nenhum comando a executar

# draft
apps_windows_dialog_open = a caixa de diálogo Abrir com do Windows já está aberta, à espera de uma escolha

# draft
apps_windows_gone = não foi possível iniciar { $app }: o Windows já não o lista

# draft
apps_windows_no_shell = a shell do Windows não respondeu

# draft
archive_changed = O arquivo mudou desde que foi listado; selecione-o de novo

# draft
archive_gone = O arquivo desapareceu

# draft
archive_handing_failed = a entrega dos ficheiros falhou

# draft
archive_helper_exited = o auxiliar de arquivos saiu inesperadamente

# draft
archive_helper_failed = o auxiliar de arquivos falhou ({ $status })

# draft
archive_helper_not_started = o auxiliar de arquivos não conseguiu iniciar

# draft
archive_helper_timed_out = o auxiliar de arquivos expirou

# draft
archive_install = Instale { $program } para abrir arquivos

# draft
archive_member_missing = Item em falta no arquivo

# draft
archive_nowhere = Nenhum lugar para gravar o arquivo

# draft
archive_password_zip_only = Só um arquivo ZIP pode ter palavra-passe

# draft
archive_quarantine_unread = não foi possível ler a quarentena do arquivo

# draft
askpass_unsupported = pedir uma palavra-passe pelo ssh ainda não está disponível neste sistema

# draft
convert_empty_copy = o auxiliar escreveu uma cópia vazia

# draft
convert_install = Instale { $program } para converter ficheiros

# draft
convert_no_copy = o auxiliar não escreveu nenhuma cópia

# draft
convert_office_none = O LibreOffice não fez nenhuma cópia (o ficheiro pode estar protegido por palavra-passe ou danificado)

# draft
convert_unwritten = Não foi possível escrever { $path }

# draft
diagram_too_long = O diagrama é demasiado longo para ser desenhado

# draft
exec_backslash = uma barra invertida fora de aspas mantém o carácter seguinte como está: ponha um caminho com barras invertidas entre aspas, ou escreva cada barra invertida como \\

# draft
exec_code_alone = `{ $code }` representa vários ficheiros, por isso é um argumento próprio

# draft
exec_empty = a linha está vazia: começa com o programa a executar

# draft
exec_lone_percent = um sinal de percentagem escreve-se %%

# draft
exec_one_code = uma linha nomeia os seus ficheiros uma vez, com um de %f, %u, %F ou %U

# draft
exec_program_first = a linha começa com o programa a executar

# draft
exec_shell_character = `{ $character }` significa algo para um shell, e nenhum shell lê esta linha: ponha-o entre aspas, ou execute a linha como sh -c "…" sh %F

# draft
exec_unknown_code = `{ $code }` não é um código de campo aqui: %f, %u, %F e %U nomeiam os ficheiros, e %% é um sinal de percentagem

# draft
exif_camera = Câmara

# draft
exif_copyright = Direitos de autor

# draft
git_bare = Um repositório nu não tem ficheiros extraídos

# draft
git_install_status = Instale { $program } para mostrar o estado dos ficheiros no Git

# draft
git_status_failed = O estado dos ficheiros no Git não pode ser lido: { $said }

# draft
grammars_config_invalid = a sua configuração não é JSON válido ({ $error }), por isso nenhum dos diretórios de analisadores que nomeia é lido

# draft
grammars_config_unreadable = a sua configuração não pode ser lida, por isso nenhum dos diretórios de analisadores que nomeia é lido

# draft
grammars_emacs_no_colors = o Emacs não guarda cores com as suas gramáticas: ponha o repositório da gramática na pasta de gramáticas do Skwir (não precisa de ser compilado)

# draft
grammars_library_outside = a sua biblioteca { $library } está fora da sua pasta

# draft
grammars_no_highlights = nenhuma consulta de realce encontrada para a sua linguagem: ponha o repositório da gramática na pasta de gramáticas do Skwir (não precisa de ser compilado)

# draft
grammars_queries_not_lent = nenhuma consulta instalada com ela, e as { $editor ->
        [zed] do Zed
        [helix] do Helix
        [emacs] do Emacs
       *[neovim] do Neovim
    } não são emprestadas à biblioteca de outra: ponha o repositório da gramática na pasta de gramáticas do Skwir (não precisa de ser compilado)

# draft
grammars_repository_queries_refused = as consultas do seu repositório não servem para { $source ->
        [skwir] uma biblioteca na pasta do Skwir
        [tree-sitter] a biblioteca da CLI do tree-sitter
        [zed] a biblioteca do Zed
        [helix] a biblioteca do Helix
        [neovim] a biblioteca do Neovim
        [emacs] a biblioteca do Emacs
       *[system] a biblioteca do sistema
    } ({ $why }): faça o checkout do repositório na revisão a partir da qual a sua biblioteca foi compilada

# draft
grammars_system_queries_refused = as consultas do sistema não servem para { $source ->
        [skwir] uma biblioteca na pasta do Skwir
        [tree-sitter] a biblioteca da CLI do tree-sitter
        [zed] a biblioteca do Zed
        [helix] a biblioteca do Helix
        [neovim] a biblioteca do Neovim
        [emacs] a biblioteca do Emacs
       *[system] a biblioteca do sistema
    } ({ $why }): ponha o repositório da gramática, na revisão a partir da qual a sua biblioteca foi compilada, na pasta de gramáticas do Skwir

# draft
grammars_too_deep_cli = uma pasta demasiado profunda: só lê as pastas diretamente em { $folder }; acrescente { $inner } aos seus parser-directories, ou crie uma ligação para o repositório na pasta de gramáticas do Skwir

# draft
grammars_too_deep_skwir = uma pasta demasiado profunda: o Skwir só lê as pastas diretamente nela ({ $folder }); mova o repositório para lá, ou crie lá uma ligação para ele

# draft
highlight_default = Predefinido

# draft
http_bad_redirect = o servidor redirecionou o pedido para outro lugar, onde não é seguido

# draft
http_broke_off = a ligação ao servidor caiu

# draft
http_cancelled = a transferência foi interrompida

# draft
http_not_secure = não foi possível estabelecer uma ligação segura ao servidor

# draft
http_proxy_unspoken = o proxy definido é acedido por TLS, que o Skwir não suporta

# draft
http_refused = o servidor recusou a ligação

# draft
http_stopped = os pedidos pararam

# draft
inspection_drawing_inflated = O desenho é demasiado grande para ser lido

# draft
inspection_not_regular = a pré-visualização precisa de um ficheiro comum

# draft
inspection_xml_entities = as entidades que o seu tipo de documento declara expandem-no além de { $size }

# draft
inspection_xml_too_deep = aninha os seus elementos a mais de { $count ->
        [one] { $count } nível
       *[other] { $count } níveis
    } de profundidade

# draft
line_channel_closed = o auxiliar fechou os seus pedidos

# draft
line_channel_not_reading = o auxiliar não está a ler os seus pedidos

# draft
media_control_refused = O leitor não conseguiu fazer isso: { $why }

# draft
media_controls_busy = os controlos do vídeo estão ocupados, ou a sessão está fechada

# draft
media_missing_plugin = Para reproduzir isto é preciso um plugin do GStreamer que não está instalado: { $what }. Os conjuntos de plugins bad e ugly do GStreamer trazem a maioria dos formatos.

# draft
media_missing_plugin_carried = O Skwir não consegue reproduzir isto: o GStreamer que traz não tem { $what }.

# draft
media_missing_plugin_elsewhere = Para reproduzir isto é preciso um plugin do GStreamer que não está instalado: { $what }. Nenhum dos conjuntos de plugins do GStreamer instalados aqui o tem.

# draft
media_missing_plugin_full = Para reproduzir isto é preciso um plugin do GStreamer que não está instalado: { $what }. Os conjuntos de plugins bad e ugly do GStreamer trazem a maioria dos formatos; { $package } instala-os.

# draft
media_missing_plugin_nix = Para reproduzir isto é preciso um plugin do GStreamer que não está instalado: { $what }. Os conjuntos de plugins bad e ugly do GStreamer trazem a maioria dos formatos; a variante full do pacote Nix do Skwir tem-nos, ou nomeie-os em gstPlugins.

# draft
mime_kind_archives = Arquivos

# draft
mime_kind_fonts = Tipos de letra

# draft
mime_kind_spreadsheets = Folhas de cálculo

# draft
mime_own_age = Ficheiro encriptado (age)

# draft
mime_unnamed = Ficheiro

# draft
mime_unnamed_extension = ficheiro { $extension }

# draft
open_no_command = nenhum comando a executar

# draft
open_not_web_or_mail = só as ligações da web e de e-mail se abrem daqui

# draft
open_terminal_never_ran = o terminal não executou o comando

# draft
open_with_package_not_an_application = { $app } não é uma aplicação

# draft
open_with_package_not_yet = Abrir ficheiros com um pacote de aplicação ainda não está disponível em { $system }

# draft
packs_cancelled = a transferência do modelo foi interrompida

# draft
packs_fetch_removing = o modelo está a ser removido: transfira-o quando a remoção terminar

# draft
packs_fetch_under_way = o modelo já está a ser transferido

# draft
packs_file_altered = { $file } não é o ficheiro que o modelo indica

# draft
packs_line_system = { $task } · { $size } · instalado para todos os utilizadores deste computador

# draft
packs_not_own = este modelo foi instalado pelo sistema ou por um pacote, não por si

# draft
packs_remove_fetching = o modelo está a ser transferido: remova-o quando a transferência terminar

# draft
places_bitlocker_asks = O Windows pede a palavra-passe de uma unidade BitLocker por conta própria: abra a unidade

# draft
places_bookmarks_read_only = o ficheiro de marcadores é só de leitura; mude-o onde é gerido

# draft
places_device_gone = { $device } já não está lá

# draft
places_diskutil_unrun = o diskutil não pôde ser executado: { $error }

# draft
places_kept_by_quick_access = O Explorador de Ficheiros dá nome e ordem às pastas do Acesso rápido: altere { $name } lá

# draft
places_no_filesystem = não contém nenhum sistema de ficheiros que este sistema conheça

# draft
places_passphrase_refused = A frase-passe não foi aceite

# draft
places_password_unasked = é precisa uma palavra-passe, e nenhum programa está em execução para a pedir (um agente de autenticação do polkit)

# draft
places_system_asks_not = Este sistema não pede a frase-passe de um volume por conta própria

# draft
places_udisks_unreached = não foi possível contactar o udisks: { $error }

# draft
portals_changed_since = o ficheiro mudou desde que o Skwir o gravou, e fica como está

# draft
portals_linked = é uma ligação para { $target }, que outro programa mantém: escolha lá

# draft
preview_changed = o ficheiro mudou durante a pré-visualização

# draft
preview_changed_converting = o ficheiro mudou durante a conversão

# draft
preview_changed_opening = o ficheiro mudou durante a abertura do documento

# draft
preview_install_audio = Instale { $program } e os plugins de reprodução do GStreamer para reproduzir isto

# draft
preview_install_audio_nix = Ative { $flag } no pacote Nix do Skwir para reproduzir isto

# draft
preview_install_audio_package = Instale { $package } para reproduzir isto

# draft
preview_install_engine = Instale { $program } e a sua biblioteca para ler documentos com { $engine }

# draft
preview_install_video = Instale { $program } e os plugins de reprodução do GStreamer para reproduzir isto, ou escolha Imagens fixas como mecanismo de vídeo

# draft
preview_install_video_nix = Ative { $flag } no pacote Nix do Skwir para reproduzir isto, ou escolha Imagens fixas como mecanismo de vídeo

# draft
preview_install_video_package = Instale { $package } para reproduzir isto, ou escolha Imagens fixas como mecanismo de vídeo

# draft
preview_office_no_pdf = o LibreOffice não produziu um PDF (o ficheiro pode estar encriptado ou não ser suportado)

# draft
preview_output_too_large = a saída da pré-visualização é demasiado grande

# draft
preview_pdfium_library_missing = a biblioteca do PDFium não está em { $path }, onde as definições dizem que está (Definições › Leitura › Documentos › Biblioteca do PDFium)

# draft
print_refused = a impressora recusou-o: { $error }

# draft
print_settings_short = as definições da impressora não estão completas

# draft
process_crashed = foi abaixo ({ $signal })

# draft
process_ended_status = terminou com o estado { $status }

# draft
process_interpreter_cannot_start = a sua primeira linha indica { $interpreter } para o executar, que não consegue arrancar: { $why }

# draft
process_interpreter_missing = a sua primeira linha indica { $interpreter } para o executar, que não foi encontrado

# draft
process_interpreter_windows_lines = as suas linhas terminam como no Windows, por isso o sistema procura { $interpreter } seguido de um retorno de carro

# draft
process_secret_descriptor_not_yet = Dar uma frase-passe ao { $program } ainda não está disponível em { $system }

# draft
process_stalled_minutes = { $program } parou: não disse nada do seu progresso durante { $count ->
        [one] { $count } minuto
       *[other] { $count } minutos
    }

# draft
process_stalled_seconds = { $program } parou: não disse nada do seu progresso durante { $count ->
        [one] { $count } segundo
       *[other] { $count } segundos
    }

# draft
process_too_much_input = { $program }: entrada demasiado grande

# draft
recent_read_only = A lista de ficheiros usados recentemente é só de leitura; mude-a onde é gerida

# draft
sandbox_converter_not_yet = Executar um conversor isolado dos seus ficheiros ainda não está disponível em { $system }

# draft
sandbox_needs_bubblewrap = Isto precisa do bubblewrap, para ser executado isolado dos seus ficheiros

# draft
sandbox_needs_sandbox = Isto precisa da sandbox do sistema, para ser executado isolado dos seus ficheiros

# draft
sandbox_plugin_not_yet = Executar o programa de um plugin isolado dos seus ficheiros ainda não está disponível em { $system }

# draft
secrets_no_keyring = Nenhum porta-chaves respondeu: { $error }

# draft
secrets_not_text = O segredo do porta-chaves não é texto

# draft
secrets_unsupported = Nenhum porta-chaves é ainda suportado neste sistema

# draft
service_entry_control_character = { $part } contém um carácter que um gestor de serviços não lê

# draft
service_entry_ended = terminou ({ $status })

# draft
service_entry_journal = { $error } (journalctl --user -u { $unit } diz porquê)

# draft
service_entry_no_schtasks = o schtasks do Agendador de Tarefas está em falta

# draft
service_entry_no_user = o Windows não diz quem é o utilizador (USERNAME)

# draft
service_entry_not_text = { $part } não é texto que um gestor de serviços leia

# draft
service_entry_not_yet = Executar um programa pelo gestor de serviços do sistema ainda não está disponível em { $system }

# draft
service_entry_read_only = { $file } é só de leitura; mude-o onde é gerido

# draft
shares_netfs_not_yet = Montar uma partilha pelo NetFS ainda não está disponível em { $system }

# draft
shares_windows_not_yet = Uma partilha do Windows ainda não está disponível em { $system }

# draft
shrink_no_smaller = o auxiliar de redução gravou uma cópia não menor que o ficheiro

# draft
windows_no_user = o Windows não diz quem é o utilizador

# draft
recent_list_unread = Não foi possível ler a lista de ficheiros recentes do ambiente: { $error }

# draft
recent_list_unreadable = A lista de ficheiros recentes do ambiente não é uma que o Skwir consiga ler

# draft
recent_spotlight_refused = O Spotlight recusou-se a listar os ficheiros recentes

# draft
recent_spotlight_slow = O Spotlight não respondeu a tempo: não foi possível listar os ficheiros recentes

# draft
recent_windows_no_folder = O Windows não indicou onde fica a sua pasta de itens recentes

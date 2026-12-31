# Catálogo de português (Brasil) de platform, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
access_ace_group = grupo { $group }: { $how ->
        [deny] negado: { $rights }
       *[allow] { $rights }
    }

# draft
access_ace_user = usuário { $user }: { $how ->
        [deny] negado: { $rights }
       *[allow] { $rights }
    }

# draft
access_acl = Lista de acesso

# draft
access_acl_default = Padrão para novos itens

# draft
access_acl_group = grupo { $group }: { $permissions }

# draft
access_acl_mask = no máximo { $permissions }

# draft
access_acl_others = outros: { $permissions }

# draft
access_acl_owner = dono: { $permissions }

# draft
access_acl_owning_group = grupo: { $permissions }

# draft
access_acl_user = usuário { $user }: { $permissions }

# draft
access_capabilities = Capacidades

# draft
access_rights_full = controle total

# draft
access_rights_modify = modificar

# draft
access_rights_read = leitura

# draft
access_rights_read_run = ler e executar

# draft
access_rights_special = permissões especiais

# draft
access_rights_write = gravação

# draft
apps_default_refused = o sistema não tornou { $app } o aplicativo padrão

# draft
apps_default_unanswered = o sistema não disse se { $app } é o aplicativo padrão

# draft
apps_ended = { $app } falhou: { $why }

# draft
apps_launch_failed = iniciar { $app }: { $error }

# draft
apps_list_read_only = a lista de aplicativos padrão é somente leitura; mude-a onde é gerenciada

# draft
apps_no_command = { $app } não tem nenhum comando a rodar

# draft
apps_no_config_dir = nenhum diretório de configuração

# draft
apps_windows_dialog_open = a caixa de diálogo Abrir com do Windows já está aberta, aguardando uma escolha

# draft
apps_windows_gone = não foi possível iniciar { $app }: o Windows não o lista mais

# draft
apps_windows_no_shell = o shell do Windows não respondeu

# draft
archive_changed = O arquivo compactado mudou desde que foi listado; selecione-o de novo

# draft
archive_gone = O arquivo compactado sumiu

# draft
archive_handing_failed = entregar os arquivos falhou

# draft
archive_helper_exited = o auxiliar de arquivos compactados saiu inesperadamente

# draft
archive_helper_failed = o auxiliar de arquivos compactados falhou ({ $status })

# draft
archive_helper_not_started = o auxiliar de arquivos compactados não conseguiu iniciar

# draft
archive_helper_timed_out = o auxiliar de arquivos compactados expirou

# draft
archive_install = Instale { $program } para abrir arquivos compactados

# draft
archive_member_missing = Item ausente no arquivo compactado

# draft
archive_member_nowhere = Nenhum lugar para gravar o item

# draft
archive_member_too_large = A pré-visualização do item passa do limite de { $size }

# draft
archive_nowhere = Nenhum lugar para gravar o arquivo compactado

# draft
archive_part_changed = { $name } mudou enquanto era lido

# draft
archive_part_unread = não foi possível ler { $name }

# draft
archive_password_zip_only = Só um arquivo ZIP pode ter senha

# draft
archive_quarantine_unheld = não foi possível manter { $name } em quarentena

# draft
archive_quarantine_unread = não foi possível ler a quarentena do arquivo compactado

# draft
ark_not_asked = O Ark não conseguiu extrair em { $folder }: { $error }

# draft
ark_not_yet = Extrair o que é arrastado para fora do Ark ainda não está disponível no { $system }

# draft
askpass_unsupported = pedir uma senha pelo ssh ainda não está disponível neste sistema

# draft
convert_calibre_empty = O calibre fez uma cópia vazia

# draft
convert_calibre_none = O calibre não fez nenhuma cópia (o livro pode estar protegido)

# draft
convert_copy_unread = não foi possível ler a cópia do auxiliar

# draft
convert_empty_copy = o auxiliar gravou uma cópia vazia

# draft
convert_failed = Não foi possível criar uma cópia nesse formato ({ $status }): { $said }

# draft
convert_install = Instale { $program } para converter arquivos

# draft
convert_media_empty = O ffmpeg fez uma cópia vazia

# draft
convert_media_cut_short = O ffmpeg não conseguiu ler tudo: { $said }

# draft
convert_media_failed = O ffmpeg não conseguiu fazer a cópia ({ $status }): { $said }

# draft
convert_media_none = O ffmpeg não fez nenhuma cópia

# draft
convert_media_unread = O ffmpeg não conseguiu lê-lo

# draft
convert_no_copy = o auxiliar não gravou nenhuma cópia

# draft
convert_no_pages = Nenhuma página foi desenhada

# draft
convert_no_sound = Não tem som

# draft
convert_office_empty = O LibreOffice fez uma cópia vazia

# draft
convert_office_none = O LibreOffice não fez nenhuma cópia (o arquivo pode estar protegido por senha ou danificado)

# draft
convert_pages_empty = A cópia feita está vazia

# draft
convert_pages_none = Nenhuma cópia foi feita

# draft
convert_pandoc_empty = O Pandoc fez uma cópia vazia

# draft
convert_pandoc_none = O Pandoc não fez nenhuma cópia

# draft
convert_silent = o auxiliar de conversão não disse nada

# draft
convert_system_none = O sistema não fez nenhuma cópia

# draft
convert_system_not_yet = Escrever { $format } pelo sistema ainda não está disponível no { $system }

# draft
convert_unwritten = Não foi possível gravar { $path }

# draft
desktop_dock_percent = { $percent }%

# draft
desktop_notice_show = Mostrar

# draft
desktop_notice_stop = Interromper tudo

# draft
desktop_open = Abrir o Skwir

# draft
desktop_style_portal = o portal

# draft
desktop_tray_go_on = Continuar

# draft
desktop_tray_open = Abrir o Skwir

# draft
desktop_tray_pause = Pausar tudo

# draft
desktop_tray_stop = Interromper tudo e sair

# draft
diagram_failed = O diagrama não pode ser desenhado: { $said }

# draft
diagram_install = Instale { $program } para desenhar diagramas

# draft
diagram_install_nix = Ative { $flag } no pacote Nix do Skwir para desenhar diagramas

# draft
diagram_too_long = O diagrama é longo demais para ser desenhado

# draft
document_changed = o documento mudou; reabra a pré-visualização

# draft
document_compose_folder = uma pasta onde compor o documento

# draft
document_compose_keep = manter o documento composto

# draft
document_locate_too_long = o texto a localizar passa do limite

# draft
document_reopen = o auxiliar de documentos foi iniciado de novo, mas não abriu o documento

# draft
document_search_too_long = a pesquisa passa do limite

# draft
document_worker_exited = o auxiliar de documentos saiu inesperadamente

# draft
document_worker_stopped = o auxiliar de documentos parou durante a inicialização

# draft
document_worker_timed_out = o auxiliar de documentos expirou

# draft
exec_backslash = uma barra invertida fora de aspas mantém o caractere seguinte como está: ponha um caminho com barras invertidas entre aspas, ou escreva cada barra invertida como \\

# draft
exec_code_alone = `{ $code }` representa vários arquivos, então é um argumento próprio

# draft
exec_code_in_quotes = `{ $code }` não é substituído dentro de aspas: tire-o delas

# draft
exec_empty = a linha está vazia: ela começa com o programa a rodar

# draft
exec_lone_percent = um sinal de porcentagem é escrito %%

# draft
exec_one_code = uma linha nomeia seus arquivos uma vez, com um de %f, %u, %F ou %U

# draft
exec_open_quote = uma aspa é aberta e nunca fechada

# draft
exec_program_first = a linha começa com o programa a rodar

# draft
exec_shell_character = `{ $character }` significa algo para um shell, e nenhum shell lê esta linha: ponha-o entre aspas, ou rode a linha como sh -c "…" sh %F

# draft
exec_unknown_code = `{ $code }` não é um código de campo aqui: %f, %u, %F e %U nomeiam os arquivos, e %% é um sinal de porcentagem

# draft
exif_aperture = Abertura

# draft
exif_aperture_value = f/{ $f }

# draft
exif_artist = Autor

# draft
exif_camera = Câmera

# draft
exif_copyright = Direitos autorais

# draft
exif_exposure = Exposição

# draft
exif_exposure_fraction = 1/{ $denominator } s

# draft
exif_exposure_seconds = { $seconds } s

# draft
exif_flash = Flash

# draft
exif_focal_length = Distância focal

# draft
exif_focal_length_value = { $mm } mm

# draft
exif_iso = ISO

# draft
exif_latitude_longitude = { $latitude }; { $longitude }

# draft
exif_lens = Lente

# draft
exif_orientation = Orientação

# draft
exif_position = Posição

# draft
exif_software = Software

# draft
exif_taken = Capturado

# draft
file_manager_not_yet = Responder a outros programas ainda não está disponível em { $system }

# draft
file_no_folder = { $path } não tem pasta

# draft
git_bare = Um repositório nu não tem arquivos extraídos

# draft
git_history_failed = O histórico não pode ser lido: { $said }

# draft
git_install_history = Instale { $program } para mostrar um histórico de commits

# draft
git_install_status = Instale { $program } para mostrar o estado dos arquivos no Git

# draft
git_not_commit = Não é um commit: { $id }

# draft
git_patch_not_written = O patch não foi gravado

# draft
git_status_failed = O estado dos arquivos no Git não pode ser lido: { $said }

# draft
grammars_config_invalid = a configuração dela não é JSON válido ({ $error }), então nenhum dos diretórios de analisadores que ela nomeia é lido

# draft
grammars_config_unreadable = a configuração dela não pode ser lida, então nenhum dos diretórios de analisadores que ela nomeia é lido

# draft
grammars_emacs_no_colors = o Emacs não guarda cores com suas gramáticas: ponha o repositório da gramática na pasta de gramáticas do Skwir (não precisa ser compilado)

# draft
grammars_library_outside = a biblioteca dela { $library } está fora de sua pasta

# draft
grammars_library_refused = { $source ->
        [skwir] uma biblioteca na pasta do Skwir
        [tree-sitter] a biblioteca da CLI do tree-sitter
        [zed] a biblioteca do Zed
        [helix] a biblioteca do Helix
        [neovim] a biblioteca do Neovim
        [emacs] a biblioteca do Emacs
       *[system] a biblioteca do sistema
    } não pode ser usada ({ $why })

# draft
grammars_no_highlights = nenhuma consulta de realce encontrada para a linguagem dela: ponha o repositório da gramática na pasta de gramáticas do Skwir (não precisa ser compilado)

# draft
grammars_no_highlights_repository = nenhuma consulta de realce no repositório dela, nem no do sistema

# draft
grammars_no_library = nenhuma biblioteca: compile a gramática (`tree-sitter build`)

# draft
grammars_parser_dir_missing = a configuração dela nomeia este diretório de analisadores, que não existe

# draft
grammars_queries_not_lent = nenhuma consulta instalada com ela, e as { $editor ->
        [zed] do Zed
        [helix] do Helix
        [emacs] do Emacs
       *[neovim] do Neovim
    } não são emprestadas à biblioteca de outra: ponha o repositório da gramática na pasta de gramáticas do Skwir (não precisa ser compilado)

# draft
grammars_repository_queries_refused = as consultas do repositório dela não servem para { $source ->
        [skwir] uma biblioteca na pasta do Skwir
        [tree-sitter] a biblioteca da CLI do tree-sitter
        [zed] a biblioteca do Zed
        [helix] a biblioteca do Helix
        [neovim] a biblioteca do Neovim
        [emacs] a biblioteca do Emacs
       *[system] a biblioteca do sistema
    } ({ $why }): confira o repositório na revisão com que sua biblioteca foi compilada

# draft
grammars_source_label = { $source ->
        [skwir] Skwir
        [tree-sitter] a CLI do tree-sitter
        [zed] Zed
        [helix] Helix
        [neovim] Neovim
        [emacs] Emacs
       *[system] o sistema
    }

# draft
grammars_source_short = { $source ->
        [skwir] pasta do Skwir
        [tree-sitter] CLI do tree-sitter
        [zed] Zed
        [helix] Helix
        [neovim] Neovim
        [emacs] Emacs
       *[system] Sistema
    }

# draft
grammars_system_queries_refused = as consultas do sistema não servem para { $source ->
        [skwir] uma biblioteca na pasta do Skwir
        [tree-sitter] a biblioteca da CLI do tree-sitter
        [zed] a biblioteca do Zed
        [helix] a biblioteca do Helix
        [neovim] a biblioteca do Neovim
        [emacs] a biblioteca do Emacs
       *[system] a biblioteca do sistema
    } ({ $why }): ponha o repositório da gramática, na revisão com que sua biblioteca foi compilada, na pasta de gramáticas do Skwir

# draft
grammars_too_deep_cli = uma pasta funda demais: ela lê só as pastas diretamente em { $folder }; acrescente { $inner } aos parser-directories dela, ou linke o repositório na pasta de gramáticas do Skwir

# draft
grammars_too_deep_skwir = uma pasta funda demais: o Skwir lê só as pastas diretamente nela ({ $folder }); mova ou linke o repositório para lá

# draft
highlight_bat_first = bat primeiro

# draft
highlight_block_too_long = um bloco maior que { $size }

# draft
highlight_default = Padrão

# draft
highlight_not_found = { $theme } (não encontrado)

# draft
highlight_tree_sitter_first = Tree-sitter primeiro

# draft
http_bad_redirect = o servidor redirecionou a requisição para outro lugar, onde ela não é seguida

# draft
http_broke_off = a conexão com o servidor caiu

# draft
http_cancelled = o download foi interrompido

# draft
http_no_route = a rede não alcança o servidor

# draft
http_not_address = não é um endereço

# draft
http_not_secure = não foi possível fazer uma conexão segura com o servidor

# draft
http_proxy_unspoken = o proxy definido é acessado por TLS, que o Skwir não suporta

# draft
http_refused = o servidor recusou a conexão

# draft
http_stalled = o servidor parou de enviar

# draft
http_status = o servidor respondeu { $status }

# draft
http_stopped = as requisições pararam

# draft
http_timed_out = o servidor não respondeu a tempo

# draft
http_too_large = a resposta do servidor é maior que o esperado

# draft
http_unreachable = o servidor não pôde ser alcançado

# draft
inspection_blocks_notice = { $count ->
        [1] Só o primeiro bloco é mostrado · Origem mostra o resto
       *[other] Só os primeiros { $count } blocos são mostrados · Origem mostra o resto
    }

# draft
inspection_count = { $count }

# draft
inspection_drawing_inflated = O desenho é grande demais para ser lido

# draft
inspection_drawing_too_large = O desenho passa do limite de { $size } da pré-visualização

# draft
inspection_embedded_image_limit = Uma imagem embutida passa do limite de { $size } da pré-visualização

# draft
inspection_hex_offset = Deslocamento

# draft
inspection_image_too_large = A imagem embutida passa de { $size }

# draft
inspection_lines = { $count ->
        [one] { $count } linha
       *[other] { $count } linhas
    }

# draft
inspection_not_regular = a pré-visualização precisa de um arquivo comum

# draft
inspection_read_as = Lido como { $encoding }

# draft
inspection_show_on_map = Mostrar no mapa

# draft
inspection_svg_no_size = A imagem SVG não tem tamanho

# draft
inspection_text_too_large = O texto passa do limite de { $size } da pré-visualização

# draft
inspection_xml_doctype = o tipo de documento dele não é lido

# draft
inspection_xml_entities = as entidades que seu tipo de documento declara o expandem além de { $size }

# draft
inspection_xml_too_deep = ele aninha seus elementos mais fundo que { $count ->
        [one] { $count } nível
       *[other] { $count } níveis
    }

# draft
line_channel_closed = o auxiliar fechou suas requisições

# draft
line_channel_not_reading = o auxiliar não está lendo suas requisições

# draft
line_channel_start = iniciar { $program }

# draft
math_failed = As fórmulas não podem ser compostas: { $said }

# draft
math_install = Instale { $program } para compor fórmulas

# draft
math_install_nix = Ative { $flag } no pacote Nix do Skwir para compor fórmulas

# draft
media_control_refused = O reprodutor não conseguiu fazer isso: { $why }

# draft
media_controls_busy = os controles do vídeo ocupados, ou a sessão fechada

# draft
media_frame_slot = criar o espaço de quadro de vídeo

# draft
media_missing_plugin = Tocar isto precisa de um plugin do GStreamer que não está instalado: { $what }. Os conjuntos de plugins bad e ugly do GStreamer trazem a maioria dos formatos.

# draft
media_missing_plugin_carried = O Skwir não consegue tocar isto: o GStreamer que ele traz não tem { $what }.

# draft
media_missing_plugin_elsewhere = Tocar isto precisa de um plugin do GStreamer que não está instalado: { $what }. Nenhum dos conjuntos de plugins do GStreamer instalados aqui o tem.

# draft
media_missing_plugin_full = Tocar isto precisa de um plugin do GStreamer que não está instalado: { $what }. Os conjuntos de plugins bad e ugly do GStreamer trazem a maioria dos formatos; { $package } os instala.

# draft
media_missing_plugin_nix = Tocar isto precisa de um plugin do GStreamer que não está instalado: { $what }. Os conjuntos de plugins bad e ugly do GStreamer trazem a maioria dos formatos; a variante full do pacote Nix do Skwir os tem, ou nomeie-os em gstPlugins.

# draft
media_worker_exited = o auxiliar de vídeo saiu

# draft
media_worker_stopped = o auxiliar de vídeo parou durante a inicialização

# draft
media_worker_timed_out = o auxiliar de vídeo expirou

# draft
mime_kind_archives = Arquivos compactados

# draft
mime_kind_audio = Música e áudio

# draft
mime_kind_documents = Documentos

# draft
mime_kind_folders = Pastas

# draft
mime_kind_fonts = Fontes

# draft
mime_kind_images = Imagens

# draft
mime_kind_presentations = Apresentações

# draft
mime_kind_programs = Programas

# draft
mime_kind_spreadsheets = Planilhas

# draft
mime_kind_text = Texto e código

# draft
mime_kind_videos = Vídeos

# draft
mime_own_age = Arquivo criptografado (age)

# draft
mime_own_cryptomator = Cofre do Cryptomator

# draft
mime_own_gocryptfs = Cofre do gocryptfs

# draft
mime_own_veracrypt = Volume do VeraCrypt

# draft
mime_unnamed = Arquivo

# draft
mime_unnamed_extension = arquivo { $extension }

# draft
model_failed = O modelo não pode ser desenhado: { $said }

# draft
model_install = Instale { $program } para desenhar modelos 3D

# draft
mp4_position = Posição

# draft
open_launch_failed = iniciar { $program }: { $error }

# draft
open_no_command = nenhum comando a rodar

# draft
open_no_terminal = nenhum emulador de terminal encontrado (defina $TERMINAL)

# draft
open_not_geo = não é um local do mapa

# draft
open_not_web_or_mail = só links web e de e-mail abrem daqui

# draft
open_opener_failed = { $opener }: { $ending }

# draft
open_path_failed = abrir { $path }: { $error }

# draft
open_terminal_never_ran = o terminal não rodou o comando

# draft
open_with_package_failed = abrir com { $app }: { $error }

# draft
open_with_package_not_an_application = { $app } não é um aplicativo

# draft
open_with_package_not_yet = Abrir arquivos com um pacote de aplicativo ainda não está disponível em { $system }

# draft
packs_cancelled = o download do modelo foi interrompido

# draft
packs_fetch_removing = o modelo está sendo removido: baixe-o quando a remoção terminar

# draft
packs_fetch_under_way = o modelo já está sendo baixado

# draft
packs_file_altered = { $file } não é o arquivo que o modelo indica

# draft
packs_line_carried = { $task } · { $size } · incluído no pacote do Skwir

# draft
packs_line_own = { $task } · { $size } · na sua pasta de dados

# draft
packs_line_system = { $task } · { $size } · instalado para todos os usuários deste computador

# draft
packs_manifest_broken = a descrição do modelo não é coerente

# draft
packs_not_own = este modelo foi instalado pelo sistema ou por um pacote, não por você

# draft
packs_original_not_static = o Skwir não consegue reduzir a matriz do modelo original

# draft
packs_remove_fetching = o modelo está sendo baixado: remova-o quando o download terminar

# draft
packs_task_text_embedding = Lê o significado dos textos

# draft
packs_task_unknown = Para uma tarefa que esta versão do Skwir não conhece

# draft
places_bitlocker_asks = O Windows pede a senha de uma unidade BitLocker por conta própria: abra a unidade

# draft
places_bookmarks_read_only = o arquivo de marcadores é somente leitura; mude-o onde é gerenciado

# draft
places_device_gone = { $device } não está mais lá

# draft
places_diskutil_no_mount_point = o diskutil não disse onde montou o volume

# draft
places_diskutil_unrun = o diskutil não pôde ser rodado: { $error }

# draft
places_drive = { $label } ({ $letter })

# draft
places_image_partitions = Esta imagem contém partições, como um disco inteiro: o Skwir ainda não as abre

# draft
places_kept_by_finder = O Finder guarda { $name } na barra lateral dele: altere-o no Finder

# draft
places_kept_by_quick_access = O Explorador de Arquivos nomeia e ordena as pastas do Acesso rápido: altere { $name } lá

# draft
places_local_disk = Disco local ({ $letter })

# draft
places_mount_not_yet = Montar um volume ainda não está disponível em { $system }

# draft
places_no_config_dir = nenhum diretório de configuração

# draft
places_no_filesystem = não contém nenhum sistema de arquivos que este sistema conheça

# draft
places_not_pinned = O Acesso rápido não fixou { $name }

# draft
places_not_unpinned = O Acesso rápido não desafixou { $name }

# draft
places_passphrase_refused = A frase secreta não foi aceita

# draft
places_password_unasked = é preciso uma senha, e nenhum programa está rodando para pedi-la (um agente de autenticação do polkit)

# draft
places_pin_unanswered = O Acesso rápido ainda não respondeu: { $name } fica nos marcadores assim que ele o fixar

# draft
places_root = Raiz
    .gender = feminine
    .definite = a Raiz
    .de = da Raiz
    .em = na Raiz

# draft
places_system_asks_not = Este sistema não pede a frase secreta de um volume por conta própria

# draft
places_udisks_silent = o udisks não respondeu a tempo

# draft
places_udisks_unreached = não foi possível falar com o udisks: { $error }

# draft
places_unmount_not_yet = Desmontar um volume ainda não está disponível em { $system }

# draft
places_unpin_unanswered = O Acesso rápido ainda não respondeu: { $name } sai dos marcadores assim que ele o desafixar

# draft
portals_changed_since = o arquivo mudou desde que o Skwir o gravou, e fica como está

# draft
portals_linked = é um link para { $target }, que outro programa mantém: escolha lá

# draft
portals_no_config_folder = Não há pasta de configuração onde gravar a escolha

# draft
portals_not_utf8 = não está escrito em UTF-8

# draft
preview_changed = o arquivo mudou durante a pré-visualização

# draft
preview_changed_converting = o arquivo mudou durante a conversão

# draft
preview_changed_opening = o arquivo mudou durante a abertura do documento

# draft
preview_install_audio = Instale { $program } e os plugins de reprodução do GStreamer para tocar isto

# draft
preview_install_audio_nix = Ative { $flag } no pacote Nix do Skwir para tocar isto

# draft
preview_install_audio_package = Instale { $package } para tocar isto

# draft
preview_install_engine = Instale { $program } e sua biblioteca para ler documentos com { $engine }

# draft
preview_install_engine_nix = Ative { $flag } no pacote Nix do Skwir para ler documentos com { $engine }

# draft
preview_install_engine_package = Instale { $package } para ler documentos com { $engine }

# draft
preview_install_video = Instale { $program } e os plugins de reprodução do GStreamer para tocar isto, ou escolha Quadros parados como mecanismo de vídeo

# draft
preview_install_video_nix = Ative { $flag } no pacote Nix do Skwir para tocar isto, ou escolha Quadros parados como mecanismo de vídeo

# draft
preview_install_video_package = Instale { $package } para tocar isto, ou escolha Quadros parados como mecanismo de vídeo

# draft
preview_no_pages = o PDF não tem páginas legíveis

# draft
preview_office_no_pdf = o LibreOffice não produziu um PDF (o arquivo pode estar criptografado ou não ter suporte)

# draft
preview_office_not_pdf = a conversão não produziu um PDF

# draft
preview_output_too_large = a saída da pré-visualização é grande demais

# draft
preview_pdfium_library_missing = a biblioteca do PDFium não está em { $path }, onde as configurações dizem que está (Configurações › Leitura › Documentos › Biblioteca do PDFium)

# draft
preview_too_wide = as dimensões da pré-visualização passam do limite

# draft
preview_unknown_backend = mecanismo de PDF desconhecido; escolha auto, pdfium, poppler ou mupdf

# draft
print_accept = Imprimir

# draft
print_dialog_ended = a caixa de impressão terminou ({ $code })

# draft
print_dialog_pages = as páginas da caixa de impressão { $ranges }: { $refused }

# draft
print_dialog_stopped = a caixa de impressão parou

# draft
print_job_empty_pdf = o auxiliar de impressão gravou um PDF vazio

# draft
print_job_failed = O PDF não pôde ser feito ({ $status }): { $said }

# draft
print_job_install = Instale { $program } para imprimir

# draft
print_job_lines_cut = { $count ->
        [1] Só a primeira linha é impressa
       *[other] Só as primeiras { $count } linhas são impressas
    }

# draft
print_job_no_pdf = o auxiliar de impressão não gravou nenhum PDF

# draft
print_job_silent = o auxiliar de impressão não disse nada

# draft
print_job_unwritten = não foi possível gravar { $path }

# draft
print_needs_pdfium = imprimir precisa do PDFium, que não está aqui

# draft
print_no_dialog = este ambiente não mostra caixa de impressão (o portal de impressão dele: { $error })

# draft
print_no_token = a caixa de impressão não deu nenhum token

# draft
print_not_taken = a impressão do ambiente não o aceitou ({ $code })

# draft
print_not_yet = Imprimir ainda não está disponível em { $system }

# draft
print_portal_silent = o portal de impressão parou de responder

# draft
print_portal_stopped = o portal de impressão parou

# draft
print_portal_unheard = não é possível escutar o portal de impressão

# draft
print_refused = a impressora o recusou: { $error }

# draft
print_settings_short = as configurações da impressora não estão inteiras

# draft
process_crashed = travou ({ $signal })

# draft
process_ended_by_signal = foi interrompido pelo sinal { $signal }

# draft
process_ended_saying = { $ending }: { $errors }

# draft
process_ended_status = terminou com status { $status }

# draft
process_failed = { $program } falhou ({ $status }): { $said }

# draft
process_interpreter_cannot_start = sua primeira linha indica { $interpreter } para executá-lo, que não consegue iniciar: { $why }

# draft
process_interpreter_missing = sua primeira linha indica { $interpreter } para executá-lo, que não foi encontrado

# draft
process_interpreter_windows_lines = suas linhas terminam como no Windows, então o sistema procura { $interpreter } seguido de um retorno de carro

# draft
process_loader_missing = foi compilado para um sistema que tem { $loader }, que este não tem

# draft
process_not_installed = { $program } não está instalado

# draft
process_older_build = { $error }. { $program } é de uma compilação mais antiga do Skwir, o que pode ser o motivo: recompile ou reinstale-o

# draft
process_other_build = { $error }. { $program } é de outra compilação do Skwir ({ $theirs }; o Skwir é { $ours }), o que pode ser o motivo: recompile ou reinstale-o

# draft
process_secret_descriptor_not_yet = Dar uma senha ao { $program } ainda não está disponível em { $system }

# draft
process_stalled_minutes = { $program } parou: ele não disse nada do progresso por { $count ->
        [one] { $count } minuto
       *[other] { $count } minutos
    }

# draft
process_stalled_seconds = { $program } parou: ele não disse nada do progresso por { $count ->
        [one] { $count } segundo
       *[other] { $count } segundos
    }

# draft
process_start = iniciar { $program }

# draft
process_timed_out = { $program } expirou

# draft
process_too_much_input = { $program }: entrada grande demais

# draft
process_too_much_output = { $program }: saída excessiva

# draft
process_updated_build = { $error }. O Skwir foi atualizado para { $version } enquanto estava aberto: reinicie-o para concluir a atualização

# draft
recent_read_only = A lista de arquivos usados recentemente é somente leitura; mude-a onde é gerenciada

# draft
rich_preview_page_no_size = a página não tem tamanho

# draft
rich_preview_stylesheet_limit = Uma folha de estilos passa do limite de { $size } da pré-visualização

# draft
sandbox_converter_not_yet = Rodar um conversor isolado dos seus arquivos ainda não está disponível em { $system }

# draft
sandbox_needs_bubblewrap = Isto precisa do bubblewrap, para rodar isolado dos seus arquivos

# draft
sandbox_needs_sandbox = Isto precisa da sandbox do sistema, para rodar isolado dos seus arquivos

# draft
sandbox_plugin_not_yet = Rodar o programa de um plugin isolado dos seus arquivos ainda não está disponível em { $system }

# draft
secrets_no_keyring = Nenhum chaveiro respondeu: { $error }

# draft
secrets_not_text = O segredo do chaveiro não é texto

# draft
secrets_unsupported = Nenhum chaveiro tem suporte neste sistema ainda

# draft
service_entry_control_character = { $part } contém um caractere que um gerenciador de serviços não lê

# draft
service_entry_ended = ele terminou ({ $status })

# draft
service_entry_journal = { $error } (journalctl --user -u { $unit } diz por quê)

# draft
service_entry_no_config = não há pasta de configuração

# draft
service_entry_no_home = não há pasta pessoal

# draft
service_entry_no_schtasks = o schtasks do Agendador de Tarefas está faltando

# draft
service_entry_no_systemd = o systemd não está aqui (nenhum systemctl)

# draft
service_entry_no_user = o Windows não diz quem é o usuário (USERNAME)

# draft
service_entry_not_text = { $part } não é texto que um gerenciador de serviços lê

# draft
service_entry_not_yet = Rodar um programa pelo gerenciador de serviços do sistema ainda não está disponível em { $system }

# draft
service_entry_read_only = { $file } é somente leitura; mude-o onde é gerenciado

# draft
shares_login_refused = o servidor recusou a entrada

# draft
shares_netfs_not_yet = Montar um compartilhamento pelo NetFS ainda não está disponível em { $system }

# draft
shares_no_address = { $address } não é um endereço que o sistema lê

# draft
shares_no_mount_point = o NetFS não disse nenhum ponto de montagem

# draft
shares_windows_not_yet = Um compartilhamento do Windows ainda não está disponível em { $system }

# draft
shell_environment_failed = { $shell } terminou com { $status }

# draft
shrink_copy_unread = não foi possível ler a cópia do auxiliar de redução

# draft
shrink_empty_copy = o auxiliar de redução gravou uma cópia vazia

# draft
shrink_failed = Não foi possível criar uma cópia menor ({ $status }): { $said }

# draft
shrink_gone = { $path } não está lá

# draft
shrink_install = Instale { $program } para criar cópias menores

# draft
shrink_no_copy = o auxiliar de redução não gravou nenhuma cópia

# draft
shrink_no_smaller = o auxiliar de redução gravou uma cópia não menor que o arquivo

# draft
shrink_silent = o auxiliar de redução não disse nada

# draft
shrink_unread = não foi possível ler { $path }

# draft
shrink_unwritten = não foi possível gravar { $path }

# draft
tree_sitter_ended = o auxiliar do tree-sitter terminou

# draft
tree_sitter_ended_why = o auxiliar do tree-sitter terminou: { $why }

# draft
tree_sitter_exited = o auxiliar do tree-sitter saiu inesperadamente

# draft
tree_sitter_install = Instale { $program } para colorir código com gramáticas do tree-sitter

# draft
tree_sitter_no_answer = o auxiliar do tree-sitter não respondeu em { $count ->
        [one] { $count } segundo
       *[other] { $count } segundos
    }

# draft
tree_sitter_not_started = o auxiliar do tree-sitter não iniciou em { $count ->
        [one] { $count } segundo
       *[other] { $count } segundos
    }

# draft
tree_sitter_timed_out = o auxiliar do tree-sitter expirou

# draft
tree_sitter_too_large = o texto passa de { $size }

# draft
tree_sitter_too_many = as gramáticas encontradas são mais do que o auxiliar do tree-sitter recebe de uma vez

# draft
windows_no_user = o Windows não diz quem é o usuário

# draft
windows_unlock_silent = a caixa de desbloqueio do Windows não respondeu

# draft
windows_unlock_unopened = a caixa de desbloqueio do Windows não pôde ser aberta: { $error }

# draft
recent_list_unread = Não foi possível ler a lista de arquivos recentes do ambiente: { $error }

# draft
recent_list_unreadable = A lista de arquivos recentes do ambiente não é uma que o Skwir consiga ler

# draft
recent_spotlight_refused = O Spotlight se recusou a listar os arquivos recentes

# draft
recent_spotlight_slow = O Spotlight não respondeu a tempo: não foi possível listar os arquivos recentes

# draft
recent_windows_no_folder = O Windows não informou onde fica sua pasta de itens recentes

# draft
recent_windows_unread = Não foi possível ler a pasta de itens recentes do Windows: { $error }

# draft
open_not_launcher = não é o endereço de um iniciador de jogos

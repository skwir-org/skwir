# Catálogo de português (Brasil) de open-with, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
open_with_already_opens = { $app } já abre { $kind ->
        [folder] pastas
        [unnamed] arquivos deste tipo
       *[file] arquivos { $description }
    }

# draft
open_with_always_use = Sempre usar para { $kind ->
        [folder] pastas
        [unnamed] arquivos deste tipo
       *[file] arquivos { $description }
    }

# draft
open_with_cancelled = abertura cancelada

# draft
open_with_change = Alterar…

# draft
open_with_choices = Listar aplicativos para a seleção

# draft
open_with_choices_description = Lista os aplicativos que abrem os itens selecionados (ou a pasta do painel com `here`), os recomendados primeiro, cada um com a chamada `open_with` que os abre; com `defaults`, cada um com o `open_with.set_default` que o torna o padrão para o tipo deles

# draft
open_with_chooser = Abrir com

# draft
open_with_chooser_title = { $count ->
        [1] Abrir { $name } com
       *[other] Abrir { $count } itens com
    }

# draft
open_with_default = Padrão

# draft
open_with_default_generic = Padrão · { $generic }

# draft
open_with_does_not_exist = { $path } não existe

# draft
open_with_edit_associations = Reescrever as linhas de aplicativo padrão de um tipo

# draft
open_with_edit_associations_description = Define as linhas que um tipo MIME tem em um mimeapps.list (associações padrão, adicionadas e removidas); o que Desfazer e Refazer de um padrão executam

# draft
open_with_file_manager = Gerenciador de arquivos padrão

# draft
open_with_file_manager_another = Outro programa

# draft
open_with_file_manager_description = Qual aplicativo abre pastas para todos os programas: a mesma escolha que o Sempre usar do Abrir com em uma pasta, e que as configurações do próprio ambiente.

# draft
open_with_file_manager_description_more = Com o Skwir escolhido, o Mostrar na pasta de outro programa abre a pasta no Skwir com seus arquivos selecionados, mesmo quando o Skwir não está em execução.

# draft
open_with_file_manager_held = { $program } ainda mostra os arquivos que outros programas mostram na pasta dele, até terminar

# draft
open_with_file_manager_list = O gerenciador de arquivos padrão

# draft
open_with_file_manager_list_description = O aplicativo que abre pastas para todos os programas, como as Configurações o listam: os aplicativos que abrem pastas para escolher, cada um com o `open_with.set_default` que o torna o padrão, e se o Skwir mostra os arquivos que outros programas mostram na pasta deles. Responde de memória

# draft
open_with_file_manager_not_installed = O Skwir não pode ser escolhido aqui: sua entrada de área de trabalho não está instalada

# draft
open_with_file_manager_offer = Escolhido, o Skwir também mostra os arquivos que outros programas mostram na pasta deles

# draft
open_with_file_manager_reading = Lendo os aplicativos que abrem pastas…

# draft
open_with_file_manager_shows = O Skwir também mostra os arquivos que outros programas mostram na pasta deles

# draft
open_with_file_manager_unchosen = Não escolhido

# draft
open_with_file_manager_unchosen_opens = Não escolhido ({ $app })

# draft
open_with_is_a_program = { $name } é um programa

# draft
open_with_is_a_program_not_runnable = { $name } é um programa, mas o arquivo dele não está marcado como um programa que você possa executar

# draft
open_with_menu = Nomear o aplicativo padrão em um menu

# draft
open_with_menu_description = O Abrir de um menu para a seleção, ou para os arquivos nomeados (o da pré-visualização: `entries`, como o painel os lista), nomeando o aplicativo padrão que eles compartilham, e os outros aplicativos para os tipos deles no submenu Abrir com; sem itens quando os tipos deles ou os aplicativos ainda não são conhecidos. Responde de memória

# draft
open_with_no_application = Nenhum aplicativo

# draft
open_with_no_applications = Nenhum aplicativo encontrado

# draft
open_with_no_location = o painel não tem local

# draft
open_with_no_such_pane = não existe esse painel

# draft
open_with_none_opens = Nenhum aplicativo abre { $kind ->
        [folder] pastas
        [unnamed] arquivos deste tipo
       *[file] arquivos { $description }
    }

# draft
open_with_not_a_file = { $name } não é um arquivo: o Skwir não o abre

# draft
open_with_not_a_program = { $name } não é um programa que você possa executar

# draft
open_with_not_changed = O aplicativo padrão não foi alterado: { $error }

# draft
open_with_not_installed = nenhum aplicativo { $id } está instalado

# draft
open_with_not_your_list = { $path } não é uma das suas listas de aplicativos padrão

# draft
open_with_nothing_to_open = nada para abrir

# draft
open_with_now = Agora

# draft
open_with_now_opens = { $app } agora abre { $kind ->
        [folder] pastas
        [unnamed] arquivos deste tipo
       *[file] arquivos { $description }
    }

# draft
open_with_one_package = selecione um pacote para mostrar o que ele contém

# draft
open_with_one_program = Selecione um único programa para executar

# draft
open_with_one_type_at_a_time = Um aplicativo padrão é escolhido para um tipo de arquivo de cada vez

# draft
open_with_open = Abrir

# draft
open_with_open_description = Entrar no diretório selecionado, ou abrir os arquivos selecionados com o aplicativo padrão do tipo deles, como as listas do ambiente escolhem (o que o menu de contexto nomeia)

# draft
open_with_open_files_with = Abrir { $kind ->
        [folder] pastas
        [unnamed] arquivos deste tipo
       *[file] arquivos { $description }
    } com

# draft
open_with_open_in_button = Abrir em { $app }

# draft
open_with_open_terminal = Abrir o terminal aqui

# draft
open_with_open_terminal_description = Abrir um terminal na pasta selecionada, senão na pasta mostrada, senão (em uma pesquisa) na pasta que contém a seleção

# draft
open_with_open_terminal_menu = Abrir o terminal aqui

# draft
open_with_open_with = Abrir com um aplicativo pela ID da área de trabalho

# draft
open_with_open_with_app = Abrir com { $app }

# draft
open_with_open_with_description = Abrir os itens selecionados (ou a pasta do painel com `here`) com o aplicativo cuja ID de arquivo de área de trabalho é `app`

# draft
open_with_opens_with = Abre com

# draft
open_with_other_application = Outro aplicativo…

# draft
open_with_other_applications = Outros aplicativos

# draft
open_with_plugin_description = Abrir arquivos com o aplicativo padrão deles ou com um que você escolher, e abrir um terminal aqui

# draft
open_with_plugin_title = Abrir com

# draft
open_with_programs = Abrir um programa

# draft
open_with_programs_ask = Perguntar sempre

# draft
open_with_programs_description = O que um clique duplo ou Enter faz com um programa que você pode executar: um programa compilado, um script, uma AppImage.

# draft
open_with_programs_description_more = Só conta um arquivo aberto sozinho, que é um programa pelo nome e pelo conteúdo: uma foto marcada como executável, ou um programa com nome de documento, nunca é executado. Aberto, um script aparece no aplicativo que abre esse tipo de arquivo, e um programa que nada abre oferece executá-lo.

# draft
open_with_programs_open = Abrir

# draft
open_with_programs_run = Executar

# draft
open_with_properties = Nomear o aplicativo padrão nas Propriedades

# draft
open_with_properties_description = A linha Abre com das Propriedades para um arquivo: o aplicativo com que o tipo dele abre, e como alterá-lo

# draft
open_with_recommended = Recomendados

# draft
open_with_related = Relacionados

# draft
open_with_run = Executar

# draft
open_with_run_button = Executar

# draft
open_with_run_description = Executar o único programa selecionado (um arquivo que o usuário pode executar e cujo nome diz que é um programa, um script, uma AppImage, ou não diz nada), ou aquele que `path` nomeia (da mesma forma), na pasta dele, em segundo plano: o que ele escreve não vai para lugar nenhum

# draft
open_with_run_ended = { $name } falhou: { $why }

# draft
open_with_run_failed = executar { $name }: { $error }

# draft
open_with_run_in_terminal = Executar no terminal

# draft
open_with_run_in_terminal_button = Executar no terminal

# draft
open_with_run_in_terminal_description = Executar o único programa selecionado ou aquele que `path` nomeia, como Executar faz, em um terminal na pasta dele, que continua aberto no shell do usuário quando ele termina

# draft
open_with_run_in_terminal_menu = Executar no terminal

# draft
open_with_run_menu = Executar

# draft
open_with_run_program = Executar { $name }?

# draft
open_with_search_applications = Pesquisar aplicativos

# draft
open_with_section_opening = Abertura de arquivos

# draft
open_with_set_default = Definir o aplicativo padrão para um tipo

# draft
open_with_set_default_description = Tornar o aplicativo cuja ID de arquivo de área de trabalho é `app` o padrão para o tipo MIME `mime`, no mimeapps.list do usuário; a notificação oferece Desfazer. No Windows, que não deixa nenhum programa escolhê-lo, abre-se a própria caixa de diálogo Abrir com para o arquivo indicado em `entries`, onde o usuário escolhe

# draft
open_with_show_package_contents = Mostrar conteúdo do pacote

# draft
open_with_show_package_contents_description = Mostrar o que o pacote selecionado contém (uma pasta que o macOS mostra como um arquivo: um aplicativo, um documento .rtfd), como uma pasta, em vez de abri-lo

# draft
open_with_windows_names_a_file = No Windows, o aplicativo padrão é escolhido na caixa de diálogo Abrir com, para um arquivo: indique um (entries)

# draft
open_with_windows_others_left = { $count ->
        [one] O outro arquivo não foi aberto: o Windows não diz qual aplicativo foi escolhido
       *[other] Os outros { $count } arquivos não foram abertos: o Windows não diz qual aplicativo foi escolhido
    }

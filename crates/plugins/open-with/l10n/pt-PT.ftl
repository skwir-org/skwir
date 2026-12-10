# Catálogo de português (Portugal) de open-with, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
open_with_already_opens = { $app } já abre { $kind ->
        [folder] pastas
        [unnamed] ficheiros deste tipo
       *[file] ficheiros { $description }
    }

# draft
open_with_always_use = Usar sempre para { $kind ->
        [folder] pastas
        [unnamed] ficheiros deste tipo
       *[file] ficheiros { $description }
    }

# draft
open_with_choices = Listar aplicações para a seleção

# draft
open_with_choices_description = Lista as aplicações que abrem os itens selecionados (ou a pasta do painel com `here`), as recomendadas primeiro, cada uma com a chamada `open_with` que os abre; com `defaults`, cada uma com o `open_with.set_default` que a torna a predefinida para o tipo deles

# draft
open_with_default = Predefinida

# draft
open_with_default_generic = Predefinida · { $generic }

# draft
open_with_edit_associations = Reescrever as linhas de aplicação predefinida de um tipo

# draft
open_with_edit_associations_description = Define as linhas que um tipo MIME tem num mimeapps.list (associações predefinidas, adicionadas e removidas); o que Desfazer e Refazer de uma predefinição executam

# draft
open_with_file_manager = Gestor de ficheiros predefinido

# draft
open_with_file_manager_description = Que aplicação abre pastas para todos os programas: a mesma escolha que o Usar sempre do Abrir com numa pasta, e que as definições do próprio ambiente.

# draft
open_with_file_manager_description_more = Com o Skwir escolhido, o Mostrar na pasta de outro programa abre a pasta no Skwir com os seus ficheiros selecionados, mesmo quando o Skwir não está em execução.

# draft
open_with_file_manager_held = { $program } ainda mostra os ficheiros que outros programas mostram na pasta deles, até terminar

# draft
open_with_file_manager_list = O gestor de ficheiros predefinido

# draft
open_with_file_manager_list_description = A aplicação que abre pastas para todos os programas, como as Definições a listam: as aplicações que abrem pastas para escolher, cada uma com o `open_with.set_default` que a torna a predefinida, e se o Skwir mostra os ficheiros que outros programas mostram na pasta deles. Responde de memória

# draft
open_with_file_manager_not_installed = O Skwir não pode ser escolhido aqui: a sua entrada .desktop não está instalada

# draft
open_with_file_manager_offer = Escolhido, o Skwir também mostra os ficheiros que outros programas mostram na pasta deles

# draft
open_with_file_manager_reading = A ler as aplicações que abrem pastas…

# draft
open_with_file_manager_shows = O Skwir também mostra os ficheiros que outros programas mostram na pasta deles

# draft
open_with_is_a_program_not_runnable = { $name } é um programa, mas o ficheiro dele não está marcado como um programa que possa executar

# draft
open_with_menu = Nomear a aplicação predefinida num menu

# draft
open_with_menu_description = O Abrir de um menu para a seleção, ou para os ficheiros nomeados (o da pré-visualização: `entries`, como o painel os lista), nomeando a aplicação predefinida que partilham, e as outras aplicações para os tipos deles no submenu Abrir com; sem itens quando os tipos deles ou as aplicações ainda não são conhecidos. Responde de memória

# draft
open_with_no_application = Nenhuma aplicação

# draft
open_with_no_applications = Nenhuma aplicação encontrada

# draft
open_with_none_opens = Nenhuma aplicação abre { $kind ->
        [folder] pastas
        [unnamed] ficheiros deste tipo
       *[file] ficheiros { $description }
    }

# draft
open_with_not_a_file = { $name } não é um ficheiro: o Skwir não o abre

# draft
open_with_not_a_program = { $name } não é um programa que possa executar

# draft
open_with_not_changed = A aplicação predefinida não foi alterada: { $error }

# draft
open_with_not_installed = nenhuma aplicação { $id } está instalada

# draft
open_with_not_your_list = { $path } não é uma das suas listas de aplicações predefinidas

# draft
open_with_now_opens = { $app } agora abre { $kind ->
        [folder] pastas
        [unnamed] ficheiros deste tipo
       *[file] ficheiros { $description }
    }

# draft
open_with_one_package = selecione um pacote para mostrar o que contém

# draft
open_with_one_type_at_a_time = Uma aplicação predefinida é escolhida para um tipo de ficheiro de cada vez

# draft
open_with_open_description = Entrar no diretório selecionado, ou abrir os ficheiros selecionados com a aplicação predefinida do tipo deles, como as listas do ambiente a escolhem (a que o menu de contexto nomeia)

# draft
open_with_open_files_with = Abrir { $kind ->
        [folder] pastas
        [unnamed] ficheiros deste tipo
       *[file] ficheiros { $description }
    } com

# draft
open_with_open_terminal_description = Abrir um terminal na pasta selecionada, senão na pasta mostrada, senão (numa pesquisa) na pasta que contém a seleção

# draft
open_with_open_with = Abrir com uma aplicação pelo ID .desktop

# draft
open_with_open_with_description = Abrir os itens selecionados (ou a pasta do painel com `here`) com a aplicação cujo ID de ficheiro .desktop é `app`

# draft
open_with_other_application = Outra aplicação…

# draft
open_with_other_applications = Outras aplicações

# draft
open_with_plugin_description = Abrir ficheiros com a aplicação predefinida deles ou com uma que escolher, e abrir um terminal aqui

# draft
open_with_programs_description = O que um duplo clique ou Enter faz com um programa que pode executar: um programa compilado, um script, uma AppImage.

# draft
open_with_programs_description_more = Só conta um ficheiro aberto sozinho, que é um programa pelo nome e pelo conteúdo: uma fotografia marcada como executável, ou um programa com nome de documento, nunca é executado. Aberto, um script aparece na aplicação que abre esse tipo de ficheiro, e um programa que nada abre oferece executá-lo.

# draft
open_with_properties = Nomear a aplicação predefinida nas Propriedades

# draft
open_with_properties_description = A linha Abre com das Propriedades para um ficheiro: a aplicação com que o tipo dele abre, e como a alterar

# draft
open_with_recommended = Recomendadas

# draft
open_with_related = Relacionadas

# draft
open_with_run_description = Executar o único programa selecionado (um ficheiro que o utilizador pode executar e cujo nome diz que é um programa, um script, uma AppImage, ou não diz nada), ou aquele que `path` nomeia (da mesma forma), na pasta dele, em segundo plano: o que escreve não vai para lado nenhum

# draft
open_with_run_in_terminal_description = Executar o único programa selecionado ou aquele que `path` nomeia, como Executar faz, num terminal na pasta dele, que continua aberto no shell do utilizador quando o programa termina

# draft
open_with_search_applications = Pesquisar aplicações

# draft
open_with_section_opening = Abertura de ficheiros

# draft
open_with_set_default = Definir a aplicação predefinida para um tipo

# draft
open_with_set_default_description = Tornar a aplicação cujo ID de ficheiro .desktop é `app` a predefinida para o tipo MIME `mime`, no mimeapps.list do utilizador; a notificação oferece Desfazer. No Windows, que não deixa nenhum programa escolhê-la, abre-se a própria caixa de diálogo Abrir com para o ficheiro indicado em `entries`, onde o utilizador escolhe

# draft
open_with_show_package_contents_description = Mostrar o que o pacote selecionado contém (uma pasta que o macOS mostra como um ficheiro: uma aplicação, um documento .rtfd), como uma pasta, em vez de o abrir

# draft
open_with_windows_names_a_file = No Windows, a aplicação predefinida é escolhida na caixa de diálogo Abrir com, para um ficheiro: indique um (entries)

# draft
open_with_windows_others_left = { $count ->
        [one] O outro ficheiro não foi aberto: o Windows não diz que aplicação foi escolhida
       *[other] Os outros { $count } ficheiros não foram abertos: o Windows não diz que aplicação foi escolhida
    }

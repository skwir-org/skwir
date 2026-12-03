# Catálogo de português (Brasil) de shell, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
shell_ask_accept = Executar

# draft
shell_ask_run = Executar comando na seleção

# draft
shell_ask_run_here = Executar comando nesta pasta

# draft
shell_ask_run_here_placeholder = Comando; ele executa nesta pasta

# draft
shell_ask_run_placeholder = Comando; os caminhos selecionados são seus argumentos

# draft
shell_copied_paths = Copiou { $count ->
        [one] { $count } caminho
       *[other] { $count } caminhos
    }

# draft
shell_copy_paths = Copiar caminhos para um shell

# draft
shell_copy_paths_description = Os caminhos selecionados, ou os dos itens, citados para um shell, para a área de transferência

# draft
shell_example_df = Quão cheio está o disco

# draft
shell_example_du = Quanto cada um ocupa

# draft
shell_example_du_here = Quanto ocupa

# draft
shell_example_file = O que cada um é

# draft
shell_example_git = O que o git diz dele

# draft
shell_example_ls = O que ele contém, arquivos ocultos também

# draft
shell_example_ls_ld = Os detalhes deles

# draft
shell_example_sha = As somas de verificação deles

# draft
shell_example_wc = Quantas linhas cada um tem

# draft
shell_examples = Por exemplo

# draft
shell_line_more = { $line } … e mais { $more ->
        [one] { $more } caminho
       *[other] { $more } caminhos
    }

# draft
shell_line_named = { $command }  com os caminhos onde ele os nomeia: { $paths }

# draft
shell_line_no_paths = { $command }  sem caminhos

# draft
shell_no_folder = os itens não estão em nenhuma pasta

# draft
shell_plugin_description = Copiar caminhos selecionados para um shell; executar um comando na seleção em um terminal

# draft
shell_plugin_title = Shell

# draft
shell_program = Programa para comandos

# draft
shell_program_description = O shell que executa um comando na seleção: um shell POSIX ou o fish.

# draft
shell_program_description_more = Deixe vazio para o seu ($SHELL) quando for um deles, senão sh.

# draft
shell_reference_title = Comando

# draft
shell_run = Executar comando na seleção…

# draft
shell_run_describe = Dizer o que um comando executa

# draft
shell_run_describe_description = Dizer o que `shell.run` executaria com `command` nos caminhos selecionados, ou nos itens: a linha com os primeiros caminhos como seu shell os recebe (depois dele, ou onde ele nomeia seus argumentos), quantos mais, e a pasta; um erro para um comando vazio, ou onde nada executa

# draft
shell_run_description = Executar um comando de shell em um terminal com os caminhos selecionados, ou os itens, como seus argumentos

# draft
shell_run_here = Executar comando aqui…

# draft
shell_run_here_describe = Dizer o que um comando executa aqui

# draft
shell_run_here_describe_description = Dizer o que `shell.run_here` executaria com `command`: a linha e a pasta; um erro para um comando vazio, ou onde nada executa

# draft
shell_run_here_description = Executar um comando de shell em um terminal em uma pasta (`in`, senão a que o painel mostra), sem caminhos

# draft
shell_run_menu = Executar comando…

# draft
shell_run_not_yet = Executar um comando em um terminal ainda não está disponível em { $system }

# draft
shell_runs = Executa { $line }  em { $folder }

# draft
shell_runs_here_note = Ele executa em um terminal, nesta pasta, sem caminhos depois, com o shell que Configurações › Terminal nomeia, o terminal ficando aberto depois.

# draft
shell_runs_note = Os caminhos selecionados vêm depois dele, cada um um argumento, a menos que ele os nomeie sozinho ("$@" ou $1… em sh, bash ou zsh, $argv em fish): então eles vão só lá. Ele executa em um terminal, na pasta que os contém, com o shell que Configurações › Terminal nomeia, o terminal ficando aberto depois.

# draft
shell_write_command = Escreva o comando a executar: os caminhos selecionados são seus argumentos

# draft
shell_write_command_here = Escreva o comando a executar nesta pasta

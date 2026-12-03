# Catálogo de português (Brasil) de git, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
git_column_author = Autor

# draft
git_column_commit = Commit

# draft
git_column_date = Data

# draft
git_column_hash = Hash

# draft
git_column_names = Ramos e etiquetas

# draft
git_commits = { $count }

# draft
git_commits_shown = { $count ->
        [one] { $count } commit mostrado
       *[other] { $count } commits mostrados
    }

# draft
git_detail_branch = Ramo

# draft
git_detail_commits = Commits

# draft
git_history = Histórico do Git

# draft
git_history_on = Histórico do Git · { $branch }

# draft
git_names_cut = Alguns commits têm mais ramos e etiquetas do que é mostrado

# draft
git_newest = { $count ->
        [1] Só o commit mais novo
       *[other] Os { $count } commits mais novos
    }

# draft
git_newest_names_cut = { $count ->
        [1] Só o commit mais novo. Alguns commits têm mais ramos e etiquetas do que é mostrado
       *[other] Os { $count } commits mais novos. Alguns commits têm mais ramos e etiquetas do que é mostrado
    }

# draft
git_no_commit = Nenhum commit ainda

# draft
git_no_commit_changed = Nenhum commit o alterou

# draft
git_not_in_repository = Fora de um repositório Git

# draft
git_plugin_description = O histórico de commits de uma pasta e de um arquivo em um repositório Git, o grafo de suas fusões e o que cada commit alterou, e o estado dos arquivos marcado nas visões

# draft
git_plugin_title = Git

# draft
git_requirement = Históricos de commits

# draft
git_states_setting = Mostrar o estado Git dos arquivos

# draft
git_states_setting_description = Marcar arquivos alterados, preparados, novos ou em conflito, e as pastas que os contêm, em pastas mantidas em um repositório Git.

# draft
git_states_setting_description_more = A coluna Git da lista diz o mesmo.

# draft
git_stopped = { $count ->
        [1] Só o commit mais novo: a leitura parou antes do mais antigo
       *[other] Os { $count } commits mais novos: a leitura parou antes do mais antigo
    }

# draft
git_stopped_names_cut = { $count ->
        [1] Só o commit mais novo: a leitura parou antes do mais antigo. Alguns commits têm mais ramos e etiquetas do que é mostrado
       *[other] Os { $count } commits mais novos: a leitura parou antes do mais antigo. Alguns commits têm mais ramos e etiquetas do que é mostrado
    }

# draft
git_way = Histórico

# draft
git_way_tip = Seu histórico de commits, lido do Git

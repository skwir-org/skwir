# Catálogo de português (Brasil) de control, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
control_agents_off = `{ $command }` é só do usuário: ele pode deixar que agentes o peçam com { $setting }, nas Configurações do Skwir

# draft
control_another_listens = outra janela do Skwir escuta

# draft
control_ask = Um agente pede para executar { $command }

# draft
control_ask_detail = { $command }: { $description }

# draft
control_ask_detail_arguments = { $command }: { $description }
    { $arguments }

# draft
control_ask_form = Um agente pede para executar { $command }: { $form }

# draft
control_cannot_listen = Agentes e scripts não podem escutar: { $error }

# draft
control_channel_folder = a pasta do canal

# draft
control_closed_unasked = O Skwir fechou antes de o usuário responder

# draft
control_closed_unreviewed = O Skwir fechou antes de o plano ser respondido

# draft
control_closing = O Skwir está fechando

# draft
control_elsewhere = procurar { $path } faria o sistema alcançar outra máquina, o que um agente não pode fazer sem pedir: o usuário o abre no Skwir primeiro

# draft
control_instructions = O Skwir, um gerenciador de arquivos. Cada ferramenta é um de seus comandos, seus pontos escritos como dois sublinhados. Nomeie os arquivos sobre os quais um comando age em seus `entries`, por caminho absoluto: a seleção é do usuário, e pode mudar entre duas chamadas (a ferramenta `entries` lista o que um painel mostra, ou com `location` uma pasta, sem mudar o que o usuário vê). Um comando que mudaria arquivos propõe um plano que o usuário revisa na janela do Skwir; sua resposta diz se o usuário o aplicou, e como, ou se o descartou. Um que age de outro modo pergunta ao usuário primeiro. Pastas privadas nunca são mostradas a você.

# draft
control_names_dialog = `{ $command }` nomeia a janela que responde à caixa Abrir ou Salvar de outro programa, que só o usuário responde na janela do Skwir

# draft
control_no_script_endpoint = a janela não tem um ponto de acesso para scripts: reinicie o Skwir antes de executar este comando

# draft
control_not_allowed = o usuário não permitiu que este comando fosse executado

# draft
control_not_listening = O Skwir não está aberto, ou Agentes e scripts está desligado: abra o Skwir e ative em Configurações, Plugins

# draft
control_not_the_users = outra conta detém o canal para agentes e scripts

# draft
control_nothing_selected = nada está selecionado: nomeie os arquivos em `entries`, por caminho absoluto

# draft
control_nothing_to_paste = nada para colar: nomeie os arquivos em `clipboard.entries`, por caminho absoluto, e se foram cortados

# draft
control_plan_waits = o plano espera a revisão do usuário no Skwir

# draft
control_plugin_description = Deixar agentes de IA (por MCP: skwir mcp) e scripts (skwir cmd) comandarem esta janela. O que eles mudariam é proposto para sua revisão. Qualquer programa rodando como você pode então usá-la.

# draft
control_plugin_title = Agentes e scripts

# draft
control_private = isto nomeia uma pasta privada, que o Skwir mantém longe dos agentes (Configurações, Privacidade)

# draft
control_proposer = Um agente

# draft
control_reads_elsewhere = procurar um caminho que esta chamada lê faria o sistema alcançar outra máquina, o que um agente não pode fazer sem pedir: o usuário o abre no Skwir primeiro

# draft
control_reads_private = um caminho que esta chamada lê é privado: o Skwir o mantém longe dos agentes (Configurações, Privacidade)

# draft
control_review_without_window = { $plan } é revisado na janela do Skwir antes de ser aplicado, e nenhuma janela está aberta: abra o skwir e peça de novo

# draft
control_script_proposer = Um script

# draft
control_status = Agentes e scripts

# draft
control_status_agent = um servidor MCP iniciado como: skwir mcp

# draft
control_status_description = Se esta janela escuta agentes e scripts, onde, e como um agente a alcança

# draft
control_status_script = skwir cmd [--apply] <command> [<arguments, a JSON object>]

# draft
control_tool_asks = { $description } (pergunta ao usuário na janela do Skwir primeiro)

# draft
control_unanswered = o usuário não respondeu: pergunte de novo quando ele estiver aí

# draft
control_unknown_command = comando desconhecido `{ $command }`

# draft
control_user_only = `{ $command }` responde ao usuário na janela do Skwir: só o usuário o executa

# draft
control_not_answering = o canal para agentes e scripts não responde

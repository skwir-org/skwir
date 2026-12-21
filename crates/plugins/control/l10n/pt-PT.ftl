# Catálogo de português (Portugal) de control, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
control_agents_off = `{ $command }` é só do utilizador: ele pode deixar que agentes o peçam com { $setting }, nas Definições do Skwir

# draft
control_closed_unasked = O Skwir fechou antes de o utilizador responder

# draft
control_closing = O Skwir está a fechar

# draft
control_elsewhere = procurar { $path } faria o sistema alcançar outra máquina, o que um agente não pode fazer sem pedir: o utilizador abre-o primeiro no Skwir

# draft
control_instructions = O Skwir, um gestor de ficheiros. Cada ferramenta é um dos seus comandos, com os pontos escritos como dois sublinhados. Nomeie os ficheiros sobre os quais um comando age nos seus `entries`, por caminho absoluto: a seleção é do utilizador, e pode mudar entre duas chamadas (a ferramenta `entries` lista o que um painel mostra, ou com `location` uma pasta, sem mudar o que o utilizador vê). Um comando que mudaria ficheiros propõe um plano que o utilizador revê na janela do Skwir; a sua resposta diz se o utilizador o aplicou, e como, ou se o descartou. Um que age de outro modo pergunta primeiro ao utilizador. As pastas privadas nunca lhe são mostradas.

# draft
control_names_dialog = `{ $command }` nomeia a janela que responde à caixa Abrir ou Guardar de outro programa, à qual só o utilizador responde na janela do Skwir

# draft
control_not_allowed = o utilizador não permitiu que este comando fosse executado

# draft
control_not_listening = O Skwir não está aberto, ou Agentes e scripts está desligado: abra o Skwir e ative-o em Definições, Plugins

# draft
control_nothing_selected = nada está selecionado: nomeie os ficheiros em `entries`, por caminho absoluto

# draft
control_nothing_to_paste = nada para colar: nomeie os ficheiros em `clipboard.entries`, por caminho absoluto, e se foram cortados

# draft
control_plan_waits = o plano está à espera da revisão do utilizador no Skwir

# draft
control_plugin_description = Deixar agentes de IA (por MCP: skwir mcp) e scripts (skwir cmd) comandar esta janela. O que mudariam é proposto para a sua revisão. Qualquer programa executado com a sua conta pode então usá-la.

# draft
control_private = isto nomeia uma pasta privada, que o Skwir mantém longe dos agentes (Definições, Privacidade)

# draft
control_reads_elsewhere = procurar um caminho que esta chamada lê faria o sistema alcançar outra máquina, o que um agente não pode fazer sem pedir: o utilizador abre-o primeiro no Skwir

# draft
control_reads_private = um caminho que esta chamada lê é privado: o Skwir mantém-no longe dos agentes (Definições, Privacidade)

# draft
control_review_without_window = { $plan } é revisto na janela do Skwir antes de ser aplicado, e nenhuma janela está aberta: abra o skwir e peça de novo

# draft
control_tool_asks = { $description } (pergunta primeiro ao utilizador na janela do Skwir)

# draft
control_unanswered = o utilizador não respondeu: pergunte de novo quando ele estiver presente

# draft
control_user_only = `{ $command }` responde ao utilizador na janela do Skwir: só o utilizador o executa

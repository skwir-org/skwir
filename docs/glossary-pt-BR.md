# Brazilian Portuguese glossary

Status: drafted 2026-12-02 for ADR-139's step G. Every `pt-BR.ftl` is
drafted from it, each message marked `# draft` until a person who speaks
Brazilian Portuguese reviews it. A term changed here is changed in the
drafts by search.

The terms follow what Brazilian Portuguese users already read in their
file managers (GNOME Arquivos, Dolphin, o Explorador de Arquivos do
Windows, o Finder do macOS), choosing the most common where they differ.
Where an English word has two senses (a pane and a panel, Skwir's notes
and a document's, a file's kind and a book's genre), each sense has its
own word: decide by the English of the same id and its note for
translators.

## Writing

- **The reader is *você*.** Instructions say what to do, not what "the
  user" does.
- **Buttons and menu items are infinitives:** “Copiar”, “Renomear…”,
  “Esvaziar a Lixeira…”. Toasts and notices say what was done, in the
  past: “3 itens copiados para Documentos”.
- **Sentence case** everywhere: only the first word and proper names take
  a capital (“Ordenar por data de modificação”, not “Ordenar Por Data
  De Modificação”). Month and weekday names are lower case.
- **Ellipsis:** “…” (U+2026) after a command that asks something before
  it acts, as in English.
- **Apostrophe:** ’ (U+2019), never '. There is no elision in Portuguese:
  write the article whole (“de a pasta” becomes “da pasta” through the
  forms below; never “d’”).

## Typography

- **Quotes:** “name” (curly double quotes, U+201C and U+201D). Skwir adds
  them itself around a `Name` argument: never write quotes around
  `{ $name }` in a message.
- **No space before `: ; ! ?`**, as in English.
- **Numbers:** digits grouped by a dot and a decimal comma: “1.234,5”.
  Skwir formats counts and sizes itself (`Count`, `Size` arguments):
  write `{ $count }`, never a number.
- **Units:** kB, MB, GB, TB (1000-based, the default); KiB, MiB, GiB,
  TiB (1024-based). A no-break space between a number and its unit
  (`{ $n }\u{a0}MB`), as the English writes it.
- **Percent:** no space (“42%”), as the English.
- **Plurals:** Brazilian Portuguese says 0 and 1 in the singular (CLDR's
  `one` covers both): every selector on a count has `[one]` and
  `*[other]`. Where the English chooses by the exact `[1]` (one thing
  named, several counted), keep `[1]` for the named one and add `[one]`
  for 0 (“0 item”, “1 item”, “2 itens”). `[many]` (a round million)
  is optional.

## Places in sentences

Skwir's places are nouns (`# noun` above them in `en.ftl`): each
Brazilian Portuguese one is given its gender and three forms
(`tools/words/grammar`'s `pt-BR` line), which a sentence naming a place
reads.

- **`.definite`**, the place with its article: “Abrindo { FORM($place,
  case: "definite") }…” is “Abrindo a Lixeira…”, and “Abrindo Docs…”
  for a folder the user named, which has no article.
- **`.de`**, the place after “de”, its article fused (“do”, “da”),
  which a name has not: write it inside a `GENDER` selector, the name's
  “de” in `*[other]` (“Acima do Início”, “Acima de Docs”):

  ```
  address_above = Acima { GENDER($place) ->
          [masculine] { FORM($place, case: "de") }
          [feminine] { FORM($place, case: "de") }
         *[other] de { $place }
      }
  ```

- **`.em`**, the place after “em”, its article fused (“no”, “na”),
  written the same way in a `GENDER` selector (“Pesquisar na Lixeira”,
  “Pesquisar em Docs”).
- **A form begins in lower case** (“na Lixeira”): where a label would
  begin with one, put a word before it (“Dentro da Lixeira”, not “Na
  Lixeira”).
- **`.gender`**, `masculine` or `feminine`, for what agrees with the
  place (“a Lixeira está vazia”, “o Início está vazio”); a name is
  `other`. Where words would agree with a name, name it as a place (“O
  local { $place } é mantido…”), or put it after an active verb, which
  agrees with nothing (“Você ocultou { FORM($place, case: "definite") }
  da barra lateral”).
- **Three places are plural** (Recentes, Dispositivos próximos, Pastas),
  which `.gender` does not say: where an adjective or a participle would
  agree with a place, put the place after an active verb instead (“Você
  ocultou os Dispositivos próximos da barra lateral”).
- **Words that carry their own article** (a server's trash: “a lixeira
  do Google Drive”) are no noun and have no forms: never write “em”,
  “de” or “por” before them, which would need the article fused. Make
  them the subject (“{ $trash } o guarda”) or put them after “para”.
- A place keeps its capital inside a sentence (“na Lixeira”).

| Place | `.gender` | `.definite` | `.de` | `.em` |
| --- | --- | --- | --- | --- |
| Home | masculine | o Início | do Início | no Início |
| Trash | feminine | a Lixeira | da Lixeira | na Lixeira |
| Recent | masculine | os Recentes | dos Recentes | nos Recentes |
| Shelf | feminine | a Prateleira | da Prateleira | na Prateleira |
| Nearby | masculine | os Dispositivos próximos | dos Dispositivos próximos | nos Dispositivos próximos |
| Root (the system's volume) | feminine | a Raiz | da Raiz | na Raiz |
| Folders (the Folders pane's place) | feminine | as Pastas | das Pastas | nas Pastas |

## Terms

| English | Portuguese (Brazil) | Note |
| --- | --- | --- |
| file | arquivo | |
| folder | pasta | |
| item (file or folder) | item | |
| entry | item | an entry in a listing or a menu; “entrada” only where “item” is taken |
| link (symbolic) | link | “link simbólico” where it must be said whole |
| Trash | Lixeira | a place: capital |
| move to the trash | mover para a Lixeira | |
| empty the trash | esvaziar a Lixeira | |
| restore | restaurar | |
| delete (for good) | excluir (definitivamente) | |
| copy / cut / paste | copiar / recortar / colar | |
| move | mover | |
| rename | renomear | |
| undo / redo | desfazer / refazer | |
| new folder | nova pasta | |
| open / open with | abrir / abrir com | |
| hidden files | arquivos ocultos | |
| tag | etiqueta | the query language's `tag:` stays as written; TagSpaces' own words stay |
| rating | avaliação | “4 estrelas”; “avaliar”, “não avaliado” |
| comment | comentário | |
| notes (tags, rating, comment) | anotações | Skwir's word for the three together |
| a document's own notes | notas | “as notas do documento” |
| Properties | Propriedades | |
| preview | pré-visualização | “visualização” where the room is short |
| quick preview | pré-visualização rápida | |
| viewer (`skwir view`'s window) | visualizador | “visualizador de arquivos” for its kind |
| thumbnail | miniatura | |
| sidebar | barra lateral | |
| place (sidebar), location | local | “locais”; “localização” for a path or an address |
| address (field) | endereço | “barra de endereço” for the field |
| trail (the path's crumbs) | trilha | |
| tab | aba | |
| pane | painel | one of the panes showing folders, side by side when split |
| panel (preview's, terminal's, a side panel) | painel | “painel de pré-visualização”, “painel do terminal” |
| split | dividir a visualização | |
| view: list, grid, columns, board | visualização: lista, grade, colunas, quadro | |
| sort by / group by | ordenar por / agrupar por | |
| folders first | pastas primeiro | |
| name, size, modified, created, accessed | nome, tamanho, modificado, criado, último acesso | |
| type (a file's) | tipo | |
| kind (`mime::Kind`) | categoria | `kind:` stays as written |
| a book's literary genre | gênero | |
| search / filter | pesquisa / filtro | |
| saved search | pesquisa salva | |
| Quick filters | Filtros rápidos | |
| index (of names, that answers searches) | índice, índice de nomes | “o índice do skwird”; the settings page is “Índice” |
| keep live, kept live | manter em tempo real, mantido em tempo real | |
| live / not live (a folder's state) | em tempo real / fora do tempo real | |
| up to date (an index) | atualizado | |
| checked (an index compared with its folders) | verificado | |
| watch (what the system watches a folder with) | monitoramento | |
| share (of the watches skwird may use) | cota | |
| engine (skwird's) | mecanismo | |
| system service | serviço do sistema | |
| tick / untick (a row's box) | marcar / desmarcar | |
| Shelf | Prateleira | Skwir's place for what waits to be pasted |
| bookmark | marcador | |
| Recent | Recentes | |
| Home | Início | the place; “pasta pessoal” for the folder itself |
| Nearby | Dispositivos próximos | |
| remote folder / server | pasta remota / servidor | |
| connect / disconnect | conectar / desconectar | |
| mount / unmount, eject | montar / desmontar, ejetar | |
| device, volume, drive | dispositivo, volume, unidade | |
| plan (changes Skwir proposes) | plano | |
| proposal / review | proposta / revisão | “revisar” as a verb |
| apply | aplicar | |
| step | etapa | |
| Activity | Atividade | |
| History | Histórico | |
| Earlier | Anteriores | Activity's section of what ended |
| cancel / stop | cancelar / interromper | |
| conflict, name taken | conflito, nome em uso | |
| replace / keep both / skip | substituir / manter ambos / pular | |
| merge (folders) | mesclar | |
| command palette | paleta de comandos | |
| shortcut, key | atalho, tecla | |
| Settings | Configurações | |
| plugin | plugin | invariable; another program's own plugins keep their names |
| plugin from outside (ADR-045) | plugin externo | |
| agent | agente | an AI or a script that drives Skwir |
| Skwir | Skwir | “skwir” where it names the program, a path, an id, the window's title and the launcher's name |
| Usage (disk usage view) | Uso | “Uso do disco” where it must be said whole |
| extract / compress | extrair / compactar | |
| archive | arquivo | “arquivo compactado” where a file must be told from it |
| Make Smaller Copy | Criar cópia menor | |
| print / save as PDF | imprimir / salvar como PDF | |
| page, booklet | página, livreto | |
| player, track, playlist | reprodutor, faixa, lista de reprodução | |
| volume (sound) | volume | |
| fullscreen | tela cheia | |
| zoom in / out | ampliar / reduzir | |
| terminal | terminal | |
| map | mapa | |
| Ctrl, Shift, Alt, Super, Esc, Enter, Tab, Space, Backspace, Delete | Ctrl, Shift, Alt, Super, Esc, Enter, Tab, Espaço, Backspace, Delete | as Brazilian keyboards show them |
| Page Up / Page Down, Home / End | Page Up / Page Down, Home / End | |

## For the reviewer

The places to read first: what the drafts were least sure of.

- **Destructive actions**, where a wrong word costs most: every
  `deleting_*` and `prompt_delete` (ui), `trash_op_*` (core).
- **A name agrees in the masculine**, whatever it names: “{ $name } foi
  copiado…”. Where a noun comes before the name, it carries the
  agreement (“Marcador { $name } movido”): reword where the masculine
  reads wrong.
- **Sentences that name a place**, written with its forms after the
  first draft: `address_above`, `address_folders_above`, `address_in`,
  `address_search_place`, `chooser_not_given`, `loading_opening`, the
  `sidebar_*` ones (ui) and `query_chip_in`, the `query_field_*` ones
  and `query_named_in` (query).
- **Two senses of *notes***: Skwir's tags, rating and comment together
  are “anotações”; a document's own notes are “notas”.
- **Terms not settled above**: a tag's pill in the sidebar; a contact
  sheet; Git's staging (“área de preparação”); Peek.

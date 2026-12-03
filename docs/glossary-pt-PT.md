# European Portuguese glossary

Status: drafted 2026-12-03 (ADR-139, 13: a regional catalog). Every
`pt-PT.ftl` is a regional catalog over `pt-BR.ftl` (`tools/words/regions`):
it holds only the messages Portugal says otherwise, each marked `# draft`
until a person who speaks European Portuguese reviews it; every other
message is read from the Brazilian catalog. Read `docs/glossary-pt-BR.md`
first: what it says holds here unless this file says otherwise. A term
changed here is changed in the drafts by search.

The terms follow what readers in Portugal already read in their file
managers (GNOME Ficheiros, Dolphin, o Explorador de Ficheiros do Windows,
o Finder do macOS), choosing the most common where they differ.

## What a regional catalog holds

- **Only what differs.** A message is written in `pt-PT.ftl` when a
  reader in Portugal would read the Brazilian one as Brazilian: a word, a
  spelling, a construction, a pronoun's place. A message Portugal says
  word for word as Brazil does is never copied: `just words` refuses a
  message identical to the Brazilian one.
- **The whole message.** A message written here is written whole, as a
  translation is, its selectors and arguments as the English's.
- **Each one a draft:** `# draft` on the line above it.

## Writing

- **The reader is addressed without *você*.** Instructions are
  imperatives (“Selecione”, “Escreva um nome”), as in Brazil; where the
  Brazilian says *você*, drop it or make the sentence impersonal (“Pode
  mudar isto em Definições”, not “Você pode mudar…”).
- **A possessive takes its article:** “o seu ficheiro”, “as suas
  pastas”, never “seu ficheiro”.
- **What is under way is “a” and the infinitive**, never the gerund:
  “A copiar…”, “A abrir a pasta…”, “A contar…” (Brazil: “Copiando…”). A
  gerund that is no progressive (“mantendo o nome”) may stay.
- **Pronouns after the verb** in an affirmative main clause: “o menu
  organiza-o”, “mova-o primeiro” (Brazil: “o menu o organiza”); before it
  after a negation, a relative or a conjunction, as in Brazil (“o Skwir
  não o abre”, “que o contém”).
- **Spelling of the 1990 agreement as Portugal writes it:** “detetar”,
  “contacto”, “facto”, “receção”, “aspeto”, “perspetiva”, “secção”,
  “género”, “eletrónico”, “anónimo”, “económico”, “ténis”, “bebé”.
- **Keys:** “Prima Enter” (Brazil: “Pressione”), “Escreva” for what is
  typed (Brazil: “Digite”).
- **Constructions:** “até ao”, “até à” (Brazil: “até o”, “até a”);
  “num”, “numa” (Brazil: “em um”); “já não” (Brazil: “não … mais”); “em
  curso” (Brazil: “em andamento”); “em espera”; “em baixo”
  (Brazil: “embaixo”); “demasiado” (Brazil: “demais”); “à volta”
  (Brazil: “ao redor”); “de imediato” (Brazil: “na hora”); “todas as
  janelas” (Brazil: “toda janela”); the participles “aceite”, “revisto”.
- **A count said short** follows Portugal's long scale, as CLDR gives it:
  “mil”, “M”, “mM” (a thousand millions), “Bi” (a billion, 10¹²).

## Typography

- **Quotes:** «name» (guillemets, no space inside), as CLDR gives
  Portugal: core's `name_quote_open` and `name_quote_close` say them.
  Never write quotes around `{ $name }` in a message.
- **Numbers** are formatted by Skwir from the system's locale (“1 234,5”
  in Portugal): write `{ $count }`, never a number.
- **Plurals:** Portugal says 0 in the plural (CLDR's `one` is 1 alone):
  “0 itens”. A selector written here has `[one]` and `*[other]`, and
  keeps the English's `[1]`.

## Places in sentences

`pt-PT` declares the grammar `pt-BR` does (`tools/words/grammar`): a
place's gender and its `definite`, `de` and `em` forms. A sentence read
from the Brazilian catalog takes a place's forms from this one where this
one says the place (one language in one script), so a sentence only needs
writing here for its own words.

Only the Trash is said otherwise; the other places are the Brazilian
catalog's.

| Place | `.gender` | `.definite` | `.de` | `.em` |
| --- | --- | --- | --- | --- |
| Trash | masculine | o Lixo | do Lixo | no Lixo |

Every Brazilian message that writes “Lixeira” itself (“Mover para a
Lixeira”, “a Lixeira está vazia”) is written here: “Mover para o Lixo”,
“o Lixo está vazio”, its agreement masculine.

## Terms

Brazil's word, then Portugal's. A term not listed is the Brazilian
glossary's.

| English | Brazil | Portugal | Note |
| --- | --- | --- | --- |
| file | arquivo | ficheiro | “ficheiros ocultos”, “Gestor de ficheiros” |
| archive (zip, tar) | arquivo compactado | arquivo | “arquivo comprimido” where it must be told from a folder |
| compress | compactar | comprimir | “Comprimir…”, “comprimido” |
| application | aplicativo | aplicação | “Abrir com outra aplicação” |
| Trash | Lixeira | Lixo | a place: capital, masculine |
| delete (for good) | excluir (definitivamente) | eliminar (permanentemente) | “excluir” stays where it means *exclude* (exclusions) |
| save | salvar, salvo | guardar, guardado | “Guardar como…” |
| cut | recortar | cortar | |
| skip (a conflict's item) | pular | ignorar | “Ignorar”, “ignorado” |
| merge (folders) | mesclar | juntar | “Juntar as pastas” |
| link (symbolic; a web page's) | link | ligação | “ligação simbólica” where it must be said whole |
| rename | renomear | mudar o nome | “Mudar o nome…”, “o nome de { $name } foi mudado” |
| Settings | Configurações | Definições | a setting: “definição”; “configuração” stays for a program's setup |
| default | padrão | predefinido, predefinição | “por predefinição”; “padrão” stays where it means *pattern* |
| tab | aba | separador | |
| view (list, grid, columns) | visualização | vista | “vista de lista”, “vista de grelha”; “pré-visualização” stays |
| grid | grade | grelha | |
| screen, fullscreen | tela, tela cheia | ecrã, ecrã inteiro | masculine: “o ecrã” |
| user | usuário | utilizador | |
| password | senha | palavra-passe | |
| keyring | chaveiro | porta-chaves | |
| share (a folder on a network) | compartilhar, compartilhamento | partilhar, partilha | |
| connect, connection | conectar, conexão | ligar, ligação | “Ligar ao servidor”; “desligar” |
| manage, manager | gerenciar, gerenciador | gerir, gestor | |
| player | reprodutor | leitor | “leitor multimédia” |
| media | mídia | multimédia | |
| camera | câmera | câmara | |
| phone | celular | telemóvel | |
| download (verb) | baixar | transferir | “Transferências” |
| type (keys) | digitar | escrever | “Escreva um nome” |
| press (a key) | pressionar | premir | “Prima Esc” |
| run (a program) | rodar | executar | “é executado”, “corre” in running text |
| scroll | rolar, rolagem | deslocar, deslocamento | |
| trail (the address's crumbs), track (GPS) | trilha | trilho | a GPS track may be “percurso” |
| team | equipe | equipa | |
| spreadsheet | planilha | folha de cálculo | |
| database | banco de dados | base de dados | |
| log | registro | registo | |
| contact | contato | contacto | |
| section | seção | secção | |
| detect | detectar | detetar | |
| mouse | mouse | rato | |
| crop | cortar | recortar | “Recortar” is crop in Portugal; Cut (the clipboard) is “Cortar” |
| lower (the volume) | baixar | diminuir | |
| font | fonte | tipo de letra | “Tipos de letra de…” |
| the View menu, a view's name | menu Visualizar | menu Ver | “Vista { $view }” |
| peek | espiar | espreitar | “espiar” is to spy in Portugal |
| slide, slideshow | slide, apresentação | diapositivo, apresentação de diapositivos | |
| a document's contents | sumário | índice | |
| default (a choice) | Padrão | Predefinido | |
| read-only | somente leitura | só de leitura | |
| encrypted | criptografado | encriptado | |
| drop (what is dragged) | soltar | largar | “Largue aqui” |
| review (verb) | revisar | rever | “revisto” |
| login (a session's) | login | início de sessão | |
| decode | decodificar | descodificar | |
| laptop | notebook | portátil | |
| comics | quadrinhos | banda desenhada | |
| scanned | escaneado | digitalizado | |
| scope | escopo | âmbito | |
| control (noun) | controle | controlo | |
| free (memory, a hold) | liberar | libertar | |
| access (verb) | acessar | aceder | |
| stop (a halt) | parada | paragem | |
| letter case | caixa | maiúsculas e minúsculas | “Tipo frase”, “Tipo Título” for a case's name |
| character | caractere | carácter, caracteres | |
| a cache | um cache | uma cache | |
| pixels | pixels | píxeis | |
| map tiles | ladrilhos | ladrilhos | kept; “mosaicos” may read better |
| encrypt | criptografar | encriptar | |
| a key's or a volume's passphrase | senha | frase-passe | a password stays “palavra-passe” |
| play (media) | tocar | reproduzir | “o que está a ser reproduzido” |
| percent | porcentagem | percentagem | |
| quota | cota | quota | |
| request (HTTP) | requisição | pedido | |
| provider | provedor | fornecedor | |
| Next (a button) | Próximo | Seguinte | |
| features | recursos | funcionalidades | |
| copyright | direitos autorais | direitos de autor | |
| the desktop (in prose) | área de trabalho, ambiente | ambiente de trabalho | |
| registered | registrado | registado | |
| Saved (the sidebar's section) | Salvos | Guardados | |
| Deleted (the Trash's column) | Excluído | Eliminado | “data de eliminação” |
| watch (a folder's) | monitoramento | monitorização | |
| reset | redefinir | repor | |
| Up (the button) | Acima | Subir | |
| stills (a video engine's choice) | imagens estáticas | imagens fixas | |
| engine | mecanismo | mecanismo | kept; Portugal often says “motor”: change it everywhere or nowhere |

## For the reviewer

The places to read first: what the drafts were least sure of.

- **What was left to the Brazilian catalog**: a message not written here
  is read in Portugal as Brazil writes it. `just words --check` names
  each one still holding a word of the table above; others (a gerund, a
  pronoun's place, *você*) are found by reading.
- **Rename** as “mudar o nome” in running text, where “renomear” may read
  better.
- **A message left to Brazil's catalog is said in Portugal's
  language**: its plurals (0 is plural, `*[other]`: “0 linhas”) and the
  quotes around a name («a.txt») are Portugal's, only its words Brazil's.
  Never write a message here for its plurals or its quotes alone.
- **“Leitor”** names both the player and the document reader
  (`keymap_place_reader`, “Leitor de documentos”, left to Brazil's).
- **Words confirmed as Brazil writes them**: a message `pt-PT.ftl` says
  exactly as `pt-BR.ftl` does, which `just words` accepts only where it
  holds a word of the table above (an archive's “Arquivo”): check each
  is right there.
- **Destructive actions**, where a wrong word costs most: every
  `deleting_*` and `prompt_delete` (ui), `trash_op_*` (core).

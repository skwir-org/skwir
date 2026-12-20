# Russian glossary

Status: first written by @mqrkin, settled and drafted again 2026-12-20.
Every `ru.ftl` is drafted from it, each message marked `# draft` until a
person who speaks Russian reviews it. A term changed here is changed in
the drafts by search.

The terms follow what Russian-speaking users already read in their file
managers (GNOME Files, Dolphin, Проводник Windows, Finder), choosing the
most common where they differ. Where an English word has two senses (a
pane and a panel, Skwir's notes and a document's, a file's kind and a
book's genre), each sense has its own Russian word: decide by the English
of the same id and its note for translators.

## Writing

- **Buttons, menu items and commands are infinitives** («Копировать»,
  «Переименовать…», «Очистить корзину…»), perfective where the action is
  done once: «Закрыть», «Заменить», «Применить», never «Закрывать»,
  «Заменять», «Применять».
- **A command's or a setting's description** says what it does in the
  infinitive too («Показать файлы, отмеченные тегом»), or in the third
  person where its subject is the setting.
- **The reader is addressed as «вы»**, lowercase, and only where needed
  («Выберите папку»). Never «ты», never «пользователь» where the English
  says “you”.
- **What was done is a short participle in the neuter, then the name**:
  «Удалено: { $name }», «Перемещено в корзину: { $name }». A name has no
  gender in Russian, so nothing agrees with one: never
  «{ $name } удалён». Where the sentence needs the name as its subject,
  put a noun before it («Файл { $name } уже существует»), or say it
  impersonally («Не удалось удалить { $name }»).
- **A title said inside other words** begins in lowercase in English, and
  so in Russian: a plan's title is an infinitive («переместить { $name }
  в { $folder }»), a step done the neuter («перемещено: …»).
- **An argument stays in the form it is given**, usually the nominative:
  a name after a preposition is accepted («в { $folder }»), but a number's
  unit, a kind or a list said by an argument is placed where the
  nominative reads right (after a colon or in parentheses).
- **Sentence case** everywhere: only the first word and proper names take
  a capital («Сортировать по дате изменения»), never Title Case.
- **Short labels stay short.** A button, a tab, a column's header is no
  longer than it must be.
- **Say what is meant, not the words.** The English is terse and at times
  elliptic: a sentence is written again as Russian software says it.

## Typography

- **ё is always written**: ещё, её, всё (where it is “everything”),
  удалён, объём, счёт, трёх.
- **Quotes:** «name». Skwir adds them itself around a `Name` argument:
  never write quotes around `{ $name }` in a message. Quotes written in
  the message (a setting's name, a button's) are « », and „ “ inside.
- **Dash** — (U+2014) with a space on each side; ranges with an en dash
  and no space (1–4); the hyphen in words only.
- **Ellipsis:** … (U+2026), as in English: after a command that asks
  something before it acts.
- **A setting's path** is written «Настройки › Исключения», as in English.
- **Numbers:** Skwir formats counts and sizes itself (`Count`, `Size`
  arguments): write `{ $count }`, never a number.
- **Units:** Б, кБ, МБ, ГБ, ТБ, ПБ (1000-based, the default); КиБ, МиБ,
  ГиБ, ТиБ, ПиБ (1024-based); мс, с, мин, ч, дн.; мм, см, м, км; px, pt,
  dpi and ppi stay as they are; кбит/с, кГц, Гц, дБ, Мп, кадр/с.
  A no-break space between a number and its unit, as the English
  writes it (U+00A0).
- **Percent:** as the English writes it, no space («42%»).

## Plurals

Russian has `[one]` (1, 21, 31…), `[few]` (2–4, 22–24…), `[many]` (0,
5–20, 25–30…) and `*[other]` (1,5: the genitive singular).

- Every selector on a count whose words follow the number gives all four:
  «{ $count } файл», «{ $count } файла», «{ $count } файлов»,
  «{ $count } файла».
- Where the English chooses by the exact `[1]` (one thing named, several
  counted), keep `[1]` and write `[one]` beside it, which says 21:

  ```
  op_copy_title = { $count ->
          [1] копировать { $name } в { $folder }
          [one] копировать { $count } элемент в { $folder }
          [few] копировать { $count } элемента в { $folder }
          [many] копировать { $count } элементов в { $folder }
         *[other] копировать { $count } элемента в { $folder }
      }
  ```
- Where the number is not said and only the plural matters («они»),
  `[1]` and `*[other]` are enough; never `[one]` for a single thing there,
  which also holds for 21.
- After «из» the count takes the genitive: «{ $n } из { $count }
  элемента» for `[one]`, «элементов» for every other.

## Places in sentences

Skwir's places are nouns (`# noun` above them in `en.ftl`): each Russian
one is given its gender and three forms (`tools/words/grammar`'s `ru`
line), which a sentence naming a place reads.

- **`.genitive`** and **`.accusative`**, the place in that case:
  «содержимое Корзины», «скрыть Корзину». A name is itself in every case,
  so `{ FORM($place, case: "genitive") }` is written without a selector.
- **`.in`**, the place after its preposition, which is not the same for
  each («в Корзине» but «на Полке»), and which a name has not: write it
  inside a `GENDER` selector, what a name takes in `*[other]`:

  ```
  address_search_place = Искать { GENDER($place) ->
          [masculine] { FORM($place, case: "in") }
          [feminine] { FORM($place, case: "in") }
         *[other] в { $place }
      }
  ```
- **Three places are plural** (Недавние, Устройства рядом, Папки),
  and the grammar gives a place no number: they are `masculine`, and
  nothing agrees with a place. Where a participle would, say it with an
  active verb («Вы скрыли Корзину») or after a noun («Место { $place }
  скрыто»).
- A place keeps its capital inside a sentence where it is named by an
  argument («в Корзине»). The trash of a common action is lowercase
  («переместить в корзину»).

| Place | Russian | `.gender` | `.genitive` | `.accusative` | `.in` |
| --- | --- | --- | --- | --- | --- |
| Home | Домашняя папка | feminine | Домашней папки | Домашнюю папку | в Домашней папке |
| Trash | Корзина | feminine | Корзины | Корзину | в Корзине |
| Recent | Недавние | masculine | Недавних | Недавние | в Недавних |
| Shelf | Полка | feminine | Полки | Полку | на Полке |
| Nearby | Устройства рядом | masculine | Устройств рядом | Устройства рядом | среди Устройств рядом |
| Root (the system's volume) | Корневая папка | feminine | Корневой папки | Корневую папку | в Корневой папке |
| Folders (the pane's own place) | Папки | masculine | Папок | Папки | в Папках |

## Terms

| English | Russian | Note |
| --- | --- | --- |
| file | файл | |
| folder | папка | never «каталог» |
| item (file or folder) | элемент | |
| entry | элемент | «запись» only for a log's or an archive's record |
| link (symbolic) | ссылка | «символическая ссылка» where it must be said whole |
| Trash | корзина | «Корзина» as the place's title |
| move to the trash | переместить в корзину | |
| empty the trash | очистить корзину | |
| restore | восстановить | |
| delete (for good) | удалить (навсегда) | |
| copy / cut / paste | копировать / вырезать / вставить | «копия» for the noun |
| move | переместить | |
| rename | переименовать | |
| undo / redo | отменить / повторить | a history's undo |
| cancel / stop | отмена (button), отменить / остановить | «Отмена» on a dialog's button |
| retry | повторить попытку | apart from redo, «повторить» |
| new folder | новая папка | «Создать папку» for the command |
| open / open with | открыть / открыть с помощью | |
| hidden files | скрытые файлы | |
| companion files | сопутствующие файлы | what keeps another file's notes beside it |
| sidecar | сопутствующий файл (XMP) | |
| tag | тег | the query language's `tag:` stays as written |
| pinned (a tag, a tab) | закреплённый | «закрепить / открепить» |
| rating | оценка | «4 звезды»; «оценить», «без оценки» |
| comment | комментарий | |
| notes (tags, rating, comment) | заметки | Skwir's word for the three together |
| a document's own notes | примечания, сноски | |
| Properties | Свойства | |
| access (Properties), mode (chmod) | права доступа, режим доступа | |
| dimensions (a picture's) | разрешение | apart from «размер», its bytes |
| preview | предпросмотр | never «предварительный просмотр» |
| Full preview | Полный предпросмотр | |
| quick preview, peek | быстрый просмотр | |
| viewer (`skwir view`'s window) | просмотрщик | |
| thumbnail | миниатюра | |
| sidebar | боковая панель | |
| title bar, footer | заголовок окна, строка состояния | |
| side panel | боковая область | the panel at the window's side, apart from the sidebar |
| place (sidebar) | место | |
| location | расположение | what a pane shows; a picture's: «местоположение» |
| address, address bar | адрес, адресная строка | |
| trail (the path's crumbs) | путь | |
| tab | вкладка | |
| pane | панель | one of the panes showing folders, side by side when split |
| panel (preview's, terminal's) | область | «область предпросмотра», «область терминала» |
| split (the window) | разделить, разделение | |
| frame, card (the window's look) | рамка, карточка | |
| view: list, grid, columns, board | вид: список, сетка, столбцы, доска | |
| tile (the grid's, a map's) | плитка; a map's: фрагмент | |
| column (the list's) | столбец | |
| sort by / group by | сортировать по / группировать по | |
| a sort's key after them (`sort_phrase_*`) | имени, размеру, дате изменения… | in the dative: said only after «по» |
| folders first | сначала папки | |
| fold / unfold | свернуть / развернуть | |
| name, size, modified, created, accessed | имя, размер, изменён, создан, открыт | «дата изменения» where the date is meant |
| type (a file's) | тип | |
| kind (`mime::Kind`) | вид | `kind:` stays as written |
| a book's literary genre | жанр | |
| search / filter | поиск, искать / фильтр, фильтровать | |
| query | запрос | |
| search scope | область поиска | |
| search by meaning, Index of Meaning | поиск по смыслу, Смысловой индекс | |
| saved search | сохранённый поиск | |
| Quick filters | Быстрые фильтры | |
| lens (the filter kept as a pane goes elsewhere) | постоянный фильтр | |
| facet | признак | |
| pill, chip | метка | a term of a search drawn in the address |
| index (of names) | индекс (имён) | |
| Index of Contents | Индекс содержимого | |
| contents (what files hold) / (a document's table) | содержимое / оглавление | |
| keep live, kept live | отслеживать, отслеживается | |
| live / not live (a folder's state) | отслеживается / не отслеживается | |
| up to date (an index) | актуален | |
| checked (an index) | сверен | |
| watch (what the system watches a folder with) | наблюдение | |
| share (of the watches) | доля | |
| engine (skwird's, a reader's) | движок | |
| helper (a program of Skwir's) | вспомогательная программа | |
| system service | системная служба | |
| Your folders | Ваши папки | |
| Added by you | Добавленные вами | |
| tick / untick (a row's box) | отметить / снять отметку | |
| Shelf | Полка | Skwir's place for what waits to be pasted |
| bookmark | закладка | |
| Recent | Недавние | |
| Home | Домашняя папка | |
| Nearby | Устройства рядом | |
| remote folder / server | удалённая папка / сервер | «Удалённые папки»; never a bare «удалённый», which reads “deleted” |
| network share | сетевая папка | |
| connect / disconnect | подключить(ся) / отключить(ся) | |
| mount / unmount, eject | подключить / отключить, извлечь | a volume; «точка подключения» |
| device, volume, drive | устройство, том, диск | |
| keyring | связка ключей | |
| rclone remote | хранилище rclone | |
| key login | вход по ключу | |
| password, passphrase, key (a secret) | пароль, парольная фраза, ключ | |
| log in | войти | |
| plan (changes Skwir proposes) | план | |
| proposal / review | предложение / просмотр плана | «проверить» as a verb |
| apply | применить | |
| step | шаг | |
| operation | операция | |
| Activity | Операции | the panel that lists them |
| History | История | |
| Undo history | История действий | it redoes too |
| timeline | шкала времени | |
| Earlier | Ранее | |
| conflict, name taken | конфликт, имя занято | |
| replace / keep both / skip | заменить / сохранить оба / пропустить | |
| merge (folders) | объединить | |
| command palette | палитра команд | |
| command, action | команда, действие | |
| shortcut | сочетание клавиш | |
| key (of the keyboard) | клавиша | never «ключ» |
| Settings | Настройки | |
| Settings' pages | Общие, Внешний вид, Папки и виды, Исключения, Теги и заметки, Изображения и медиа, Чтение, Терминал, Клавиатура, Сеть, Индекс, ИИ, Конфиденциальность, Плагины, Изменено вами | |
| Automatic (a setting's choice) | Автоматически | |
| on / off | включено / выключено | |
| exclusions | исключения | what searches leave out |
| category (of exclusions), Secrets | категория, Секреты | |
| private (kept from agents), Privacy | личный, Конфиденциальность | «личная папка» |
| cache | кеш | never «кэш» |
| plugin | плагин | |
| plugin from outside (ADR-045) | сторонний плагин | |
| custom action | своё действие | «Свои действия» |
| the desktop (its environment) | рабочая среда | «портал рабочей среды»; «рабочий стол» only for the Desktop folder |
| agent | агент | an AI or a script that drives Skwir |
| Skwir | Skwir | «skwir» where it names the program, a path, an id, the window's title and the launcher's name; never declined |
| Usage (disk usage view) | Использование диска | |
| extract / compress | распаковать / сжать | |
| archive, member | архив, файл архива | never «участник» |
| Make Smaller Copy | Создать уменьшенную копию | |
| Lossless, Print, Screen, Small (its qualities) | Без потерь, Для печати, Для экрана, Минимальный размер | |
| print / save as PDF | печать, напечатать / сохранить как PDF | |
| page, booklet, contact sheet | страница, брошюра, контактный лист | |
| player, track, playlist | проигрыватель, дорожка, плейлист | never «игрок»; a GPS track is «трек» |
| play / pause | воспроизвести / приостановить | |
| volume (sound) | громкость | |
| captions, subtitles | субтитры | |
| caption (under a tile) | подпись | |
| fullscreen | полный экран | |
| zoom in / out | увеличить / уменьшить | |
| light / dark (the look) | светлая / тёмная | |
| palette (of colors) | палитра, цветовая схема | |
| picture, image | изображение | never «картинка» |
| video, film | видео | |
| music | музыка | |
| spreadsheet, presentation | таблица, презентация | |
| map, track, position | карта, трек, координаты | |
| commit, branch, staged, stash (Git) | коммит, ветка, в индексе, отложенные изменения | |
| checksum | контрольная сумма | |
| grammar (syntax colors) | грамматика | «подсветка синтаксиса» for the colors |
| outline (a document's) | структура | |
| wrap lines | переносить строки | |
| caret, cursor | курсор | |
| pointer | указатель | |
| scroll | прокрутить | |
| drag, drop | перетащить, отпустить | |
| tooltip, hint | подсказка | |
| icon, theme | значок, тема | |
| toast, notice | уведомление | |
| link labels (keys drawn on links) | метки ссылок | |
| Ctrl, Shift, Alt, Super, Esc, Enter, Tab, Space, Backspace, Delete, Insert, Menu | Ctrl, Shift, Alt, Super, Esc, Enter, Tab, Пробел, Backspace, Delete, Insert, Menu | as Russian keyboards print them |
| Page Up / Page Down, Home / End | Page Up / Page Down, Home / End | |
| arrows | стрелки | |

## What stays as written

Commands and their arguments (what is between backticks), the search
language (`kind:image`, `tag:work`, `modified<7d`, `OR`, `NOT`,
`regex:`), settings' keys and their values (`enabled = true`), the
keymap's notation, paths, file names, patterns (`*.pdf`), environment
variables, programs' names (Git, GStreamer, bat, rclone, ssh-keygen),
formats and protocols (PDF, EPUB, SFTP), and the placeholders of a
template. A translated search term would find nothing.

## For the reviewer

The places to read first: what the drafts were least sure of
(2026-12-20).

- **Destructive actions**, where a wrong word costs most: every
  `deleting_*` and `prompt_delete` (ui), `trash_op_*` (core),
  `cleaners_*`, `archives_would_leave`.
- **A trash's name is in the nominative** (`remote_rclone_trash_*`:
  «корзина Google Диска»), so a sentence places it after a colon
  (`deleting_kept*`).
- **Apple's own words, written from memory**: Full Disk Access, «Полный
  доступ к диску» (`trash_needs_access`, `op_trash_needs_access`); Move
  Item Here, «Переместить объект сюда» (`ops_basic_move_here`); Increase
  contrast (`settings_colors_from_macos_more`).
- **A place's genitive before a plain folder's name**, which has none:
  `address_in`, `address_above`.
- **Words that must also read after «не»** (`keymap_flag_*`) or after
  «Исключено для» (`exclusions_role_*`).
- **Terms not settled by use**: «постоянный фильтр» for the lens; «метка»
  for a search's pill and for a link's label; «область» for a panel beside
  «панель» for a pane.
- **Terse or technical ones**: `access_clause_*`, `access_no_class`,
  `app_filter_description`, `app_remember_order_description`,
  `archives_status_link`, `circuits_detail_slots`,
  `exec_chain_cancelled`, `geo_flight_distance`, `geo_mission_survey`,
  `git_bare`, `jump_scores`, `models_detail_plates`, `op_not_all_deleted`,
  `op_original_stays`, `plugins_ask_everything`, `print_folded_as`,
  `print_handed`, `query_group_ranked`, `reference_pattern_note`,
  `settings_hidden_look_description_more`, `skwird_kept_follow_command`,
  `tags_browse_toggle`, `tags_follow_both_*`, `thumbnails_none_draws`.
- **Counts said without their noun**: `toast_also_*` («2 уже были
  готовы»).
- **One English word, two in Russian**: Spreadsheets, «Таблицы» as a kind
  of file (`mime_kind_spreadsheets`), «Электронные таблицы» as a setting
  (`tables_spreadsheets`); Cancel, «Отмена» on a question's button,
  «Отменить» for work under way (`activity_cancel`), beside Undo's
  «Отменить».
- **Systems' own names, from memory**: `settings_fonts_from_windows`.
- **The desktop's words**: `tools/package/linux/po/ru.po`, each fuzzy.

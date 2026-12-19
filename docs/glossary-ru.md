# Russian glossary for Skwir

Статус: черновик для Gate A0 (2026-12-19). После утверждения копируется в `docs/glossary-ru.md` без изменений; правки — только новым Gate A0-решением.

## Writing

- Обращение к пользователю — на «вы» (со строчной в середине фразы): «Выберите…», «Откройте…». Без тыканья.
- Кнопки и пункты меню — инфинитив: «Копировать», «Переименовать…», «Очистить корзину…». Тосты и сообщения о результате — прошедшее время/кратко: «Скопировано 3 элемента в Документы», «Переименовано».
- Sentence case: заглавная только у первого слова и имён собственных (Skwir, Dolphin, GNOME и т.п.).
- Термины — строго по таблице ниже; один английский термин — один русский термин во всех каталогах и плагинах.
- Не переводить: команды, пути, имена файлов, регулярные выражения, идентификаторы, названия чужих программ и их собственные слова (как в `docs/glossary-fr.md`), бренд `Skwir`/`skwir` (в прозе — `Skwir`, в командах/путях/окне-заголовке — как пишет система).
- Плагины извне (`plugins-outside`) в этот глоссарий не входят и не переводятся в рамках проекта.

## Typography

- Буква «ё» обязательна: всё, ещё, найдено, перейдён, отменён.
- Кавычки — «ёлочки» «…»; вложенные — „…“; вокруг имён Skwir сам ставит кавычки языка через `name_quote_open = «` и `name_quote_close = »` (в `crates/core/l10n/ru.ftl`), в сообщениях вручную вокруг `{ $name }` кавычки не писать.
- Тире — `—` с пробелами; дефис `-` в словах и диапазонах; многоточие — `…`.
- Без двойных пробелов, без пробела перед `, . ; : ! ?`; после знаков — один пробел.
- Неразрывные пробелы (`\u{a0}`) сохраняют число с единицей/процентом/размером там, где английский их соединяет; обычный пробел вместо `\u{a0}` запрещён (проверяет `joined_problems` + собственные проверки `skwir_batch.py`).
- Числа, даты, размеры форматирует Skwir (аргументы `Count`, `Size`, `Decimal`, `Moment`): в переводах писать `{ $count }`, а не конкретные числа; не склеивать единицы вручную.
- Клавиши: `Ctrl`, `Shift`, `Alt`, `Super`, `Esc`, `Enter`, `Tab`, `Пробел`, `Backspace`, `Delete`; `Page Up`/`Page Down`, `Home`/`End` — как в оригинале.

## Plurals

Русские категории CLDR для селекторов по числу:
- `[one]` — 1, 21, 31, 41… (n % 10 == 1 и n % 100 != 11);
- `[few]` — 2–4, 22–24, 32–34… (n % 10 in 2..4 и n % 100 not in 12..14);
- `[many]` — 0, 5–20, 25–30, 35–40… (остальные целые);
- `[other]` — дробные (1.5, 2.3…) и всё прочее; всегда `*[other]` как дефолт селектора по числу.
Там, где английский различает один названный объект и несколько числом, сохранять точный `[1]` и добавлять русские категории рядом: `[1] … *[other] …`.
Селекторы по `Kind`/bool (`[folder]`, `[file]`, `[yes]`, `[no]`) сохраняют все варианты английского и один `*[default]`; для `GENDER` дефолт строго `*[other]`.

## Places and grammar

Объявленная в `tools/words/grammar` строка для `ru`:
`ru  genders: masculine feminine neuter  forms: nominative genitive dative accusative instrumental locative`

Каждое существительное `# noun` в `ru.ftl` обязано иметь `.gender` и все шесть форм (значения — целые слова/словосочетания без аргументов, без `{`, `}`, `"`, `=`). Предложения используют `GENDER($place)` с `*[other]` для имён/путей и `FORM($place, case: "…")` для падежа.

| Place (en id) | Русский | `.gender` | nominative | genitive | dative | accusative | instrumental | locative |
|---|---|---|---|---|---|---|---|---|
| Home (`places_home`, `sidebar_root_home`) | Домашняя папка | feminine | Домашняя папка | Домашней папки | Домашней папке | Домашнюю папку | Домашней папкой | Домашней папке |
| Trash (`trash_title`) | Корзина | feminine | Корзина | Корзины | Корзине | Корзину | Корзиной | Корзине |
| Recent (`jump_recent`) | Недавние | neuter | Недавние | Недавних | Недавним | Недавние | Недавними | Недавних |
| Shelf (`shelf_title`) | Полка | feminine | Полка | Полки | Полке | Полку | Полкой | Полке |
| Nearby (`remote_nearby_title`) | Поблизости | neuter | Поблизости | Поблизости | Поблизости | Поблизости | Поблизости | Поблизости |
| Root (`places_root`) | Корень | masculine | Корень | Корня | Корню | Корень | Корнем | Корне |
| Folders (`roots_title`) | Папки | feminine | Папки | Папок | Папкам | Папки | Папками | Папках |

Служебные строки `crates/core/l10n/ru.ftl`: `settings_language_self = Русский`, `name_quote_open = «`, `name_quote_close = »`.

## Terms

| English | Русский | Не использовать / примечание |
|---|---|---|
| file | файл | |
| folder | папка | |
| item (file or folder) | элемент | |
| entry | элемент | запись в списке |
| link (symbolic) | ссылка | «символьная ссылка», где нужно целиком |
| Trash | Корзина | место: с заглавной, без артикля в заголовке |
| move to the trash | переместить в корзину | |
| empty the trash | очистить корзину | |
| restore | восстановить | |
| delete (for good) | удалить навсегда | |
| copy / cut / paste | копировать / вырезать / вставить | |
| move | переместить | |
| rename | переименовать | |
| undo / redo | отменить / повторить | |
| new folder | новая папка | |
| open / open with | открыть / открыть с помощью | |
| hidden files | скрытые файлы | |
| tag | тег | `tag:` в запросах оставлять как есть |
| rating | оценка | «4 звезды»; «оценить», «без оценки» |
| comment | комментарий | |
| notes (tags, rating, comment) | заметки | три вещи вместе |
| a document's own notes | примечания | сноски, заметки к книге |
| Properties | Свойства | |
| preview | предпросмотр | |
| quick preview | быстрый просмотр | |
| viewer | просмотрщик | окно `skwir view` |
| thumbnail | миниатюра | |
| sidebar | боковая панель | |
| place (sidebar) | место | |
| location | расположение | |
| address (field) | адрес | адресная строка |
| trail (path's crumbs) | путь | цепочка сегментов пути |
| tab | вкладка | |
| pane | панель | одна из панелей с файлами |
| panel (preview/terminal) | панель | выдвижная/боковая панель |
| split | разделить | |
| view: list, grid, columns, board | вид: список, плитка, колонки, доска | |
| sort by / group by | сортировать по / группировать по | |
| folders first | сначала папки | |
| name, size, modified, created, accessed | имя, размер, изменён, создан, открыт | заголовки колонок |
| type (a file's) | тип | MIME-тип |
| kind | вид | `mime::Kind`: изображение, видео, документ…; `kind:` не переводить |
| a book's literary genre | жанр | |
| search / filter | поиск / фильтр | |
| saved search | сохранённый поиск | |
| Quick filters | Быстрые фильтры | |
| index (of names) | индекс | `skwird` |
| keep live, kept live | следить в реальном времени, отслеживается | |
| live / not live | в реальном времени / не в реальном времени | |
| up to date (an index) | актуален | |
| checked (an index) | проверен | |
| watch | отслеживание | |
| share (of watches) | доля | |
| engine (skwird's) | движок | |
| system service | системная служба | |
| Your folders | Ваши папки | |
| Added by you | Добавлено вами | согласовывать с тем, что возглавляет |
| tick / untick | отметить / снять отметку | |
| Shelf | Полка | место Skwir для отложенной вставки |
| bookmark | закладка | |
| Recent | Недавние | |
| Home | Домашняя папка | |
| Nearby | Поблизости | |
| remote folder / server | удалённая папка / сервер | |
| connect / disconnect | подключить / отключить | |
| mount / unmount, eject | смонтировать / размонтировать, извлечь | |
| device, volume, drive | устройство, том, диск | |
| plan (proposed changes) | план | изменения, которые Skwir предлагает перед применением |
| proposal / review | предложение / проверка | |
| apply | применить | |
| step | шаг | |
| Activity | Активность | |
| History | История | |
| Earlier | Ранее | |
| cancel / stop | отмена / остановить | |
| conflict, name taken | конфликт, имя занято | |
| replace / keep both / skip | заменить / оставить оба / пропустить | |
| merge (folders) | объединить | |
| command palette | палитра команд | |
| shortcut, key | сочетание клавиш, клавиша | |
| Settings | Настройки | |
| exclusions | исключения | |
| plugin | плагин | не «расширение» и не «модуль» |
| plugin from outside | внешний плагин | |
| WebAssembly module | модуль WebAssembly | |
| agent | агент | ИИ или скрипт, управляющий Skwir |
| Skwir | Skwir | бренд; `skwir` — команда/путь/имя окна |
| Usage (disk usage) | Использование | |
| extract / compress | распаковать / сжать | |
| archive | архив | |
| Make Smaller Copy | Создать уменьшенную копию | |
| print / save as PDF | печать / сохранить как PDF | |
| page, booklet | страница, буклет | |
| player, track, playlist | проигрыватель, дорожка, плейлист | |
| volume (sound) | громкость | |
| fullscreen | полноэкранный режим | |
| zoom in / out | приблизить / отдалить | |
| terminal | терминал | |
| map | карта | |
| arrow keys | стрелки | |

## Untranslatable tokens

Не переводить: имена программ и сервисов (Skwir, GNOME, Dolphin, KDE, Nautilus, Finder, Explorer, Windows, macOS, Linux, Wayland, X11, PipeWire, systemd, D-Bus, GVfs, SSH, SFTP, SMB, NFS, WebDAV, rclone, sshfs, gvfs, Flatpak, Snap, AppImage, NixOS, Arch, Fedora, Ubuntu, Debian, openSUSE, Void, Alpine, Gentoo, FreeBSD), команды и флаги (`skwir`, `skwir view`, `skwir cmd`, `kw`? — только реальные из `en.ftl`), пути (`/proc`, `~/.config`, `PATH`), форматы (`TOML`, `JSON`, `YAML`, `Markdown`, `HTML`, `PDF`, `CBZ`, `EPUB`, `PNG`, `JPEG`, `WebP`, `AVIF`, `SVG`, `MP3`, `FLAC`, `Opus`, `AV1`, `H.264`, `HEVC`), технологии (`Rust`, `GPUI`, `WebAssembly`, `WASM`, `WASI`, `Fluent`, `ICU4X`, `MCP`), единицы (`B`, `kB`, `MB`, `GB`, `KiB`, `MiB`, `GiB`, `px`, `pt`, `ms`, `dB`, `Hz`, `kHz`, `MHz`, `GHz`, `°C`) и клавиши из раздела Typography.

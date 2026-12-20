# Russian catalog of skwir-plugin-semantic, drafted by a model from en.ftl (ADR-139, docs/glossary-ru.md): every message is a draft until reviewed.

# draft
semantic_contents = Индексировать и текст документов

# draft
semantic_contents_all = Целиком, до { $size }

# draft
semantic_contents_description_first = Поиск по смыслу находит документы и по тому, о чём говорится в их тексте.

# draft
semantic_contents_description_more = При включении все документы читаются заново. Данные о тексте каждого хранятся в кеше, в пределах места, отведённого смысловому индексу.

# draft
semantic_contents_first = Первые { $size }

# draft
semantic_contents_kib = Сколько текста читать из документа

# draft
semantic_contents_kib_description_first = Какую часть текста каждого документа читает поиск по смыслу.

# draft
semantic_contents_kib_description_more = Чем больше, тем дальше от начала длинного документа можно найти нужное, но и места требуется больше. При изменении все документы читаются заново.

# draft
semantic_fell_back = Не удалось получить копию модели от Skwir ({ $error }): оригинал загружается с { $server }

# draft
semantic_fetch = Скачать модель для поиска по смыслу

# draft
semantic_fetch_button = Скачать

# draft
semantic_fetch_description = Скачать модель, необходимую для поиска по смыслу (about:), в папку данных Skwir с сервера, заданного в `semantic.source`: копию от Skwir с { $offered } (`skwir`, по умолчанию; если её не удаётся получить, оригинал с { $original }) или только оригинал, который уменьшается на этом компьютере (`original`). Размер и хеш каждого файла сверяются с заданными заранее; ничего другого не отправляется и не скачивается. Показывается в «Операциях», с кнопкой «Отмена», пока модель не будет на месте; поиск по смыслу начнёт отвечать после следующего чтения индексируемых папок (`index.build` читает их сразу).

# draft
semantic_fetch_now = Скачать

# draft
semantic_fetch_removing = Модель для поиска по смыслу сейчас удаляется: скачайте её, когда удаление завершится

# draft
semantic_fetch_stopped = Скачивание модели для поиска по смыслу остановлено

# draft
semantic_fetched = Модель на месте: поиск по смыслу заработает, когда индексируемые папки будут прочитаны

# draft
semantic_fetching = Скачать модель для поиска по смыслу с { $server }

# draft
semantic_fetching_already = Модель для поиска по смыслу уже скачивается

# draft
semantic_fetching_original = Скачать оригинал модели для поиска по смыслу с { $server }

# draft
semantic_making = Уменьшить модель для поиска по смыслу

# draft
semantic_model_absent = Нет на этом компьютере: { $size } с { $server } или, если копию от Skwir не удаётся получить, оригинал, { $original_size } с { $original }

# draft
semantic_model_absent_alone = Нет на этом компьютере: { $size } с { $server }

# draft
semantic_model_absent_original = Нет на этом компьютере: { $size } с { $server }, уменьшается здесь

# draft
semantic_model_fetching = Скачивается: ход показан в «Операциях»

# draft
semantic_model_in_place = На этом компьютере

# draft
semantic_model_removing = Удаляется

# draft
semantic_model_replaced = в { $path } больше нет той модели, которую нашёл Skwir

# draft
semantic_model_rows_unread = не удалось прочитать строки её матрицы

# draft
semantic_model_unread = Не удалось прочитать модель: { $error }

# draft
semantic_models = Модель

# draft
semantic_models_description_first = Для поиска по смыслу эта модель нужна на этом компьютере.

# draft
semantic_models_description_more = Она скачивается один раз, по вашей команде, с выбранного ниже сервера: ничего другого не отправляется и не скачивается.

# draft
semantic_models_list = Модель для поиска по смыслу

# draft
semantic_models_list_description = Модель, необходимая для поиска по смыслу (about:), как её перечисляет страница «Индекс»: её id, имя, состояние (есть на этом компьютере, скачивается, отсутствует или почему её не удалось прочитать) и доступна ли кнопка «Скачать»; из памяти

# draft
semantic_models_name = Модель

# draft
semantic_models_state = Состояние

# draft
semantic_no_data_folder = Нет папки данных, в которую можно поместить модель

# draft
semantic_no_model = Нет модели, чтобы находить файлы по смыслу: скачайте её

# draft
semantic_packs = Модель смыслового индекса

# draft
semantic_packs_description_first = Она нужна поиску по смыслу на этом компьютере: здесь она определяет, что означают имена и текст файлов.

# draft
semantic_packs_description_more = Она скачивается один раз, по вашей команде, в вашу папку данных: ничего другого не отправляется и не скачивается.

# draft
semantic_packs_list = Модель для поиска по смыслу на этом компьютере

# draft
semantic_packs_list_description = Модель, необходимая для поиска по смыслу (about:), как её перечисляет страница «Настройки › ИИ», из памяти: её id и имя; если она есть на этом компьютере — что она делает, её размер в байтах и чья это папка (`place`: own, system или package); если нет — её состояние и доступна ли кнопка «Скачать»

# draft
semantic_packs_name = Модель

# draft
semantic_packs_state = Где находится

# draft
semantic_plugin_description = Поиск по смыслу (about:) находит файлы по тому, что означают их имена, на любом из многих языков: индекс смысла имён, который строит модель, скачиваемая один раз

# draft
semantic_plugin_title = Смысловой индекс

# draft
semantic_question = Для поиска по смыслу нужна модель, { $size } с { $server } или, если копию от Skwir не удаётся получить, оригинал, { $original_size } с { $original }: скачать её сейчас?

# draft
semantic_question_alone = Для поиска по смыслу нужна модель, { $size } с { $server }: скачать её сейчас?

# draft
semantic_question_original = Для поиска по смыслу нужна модель, { $size } с { $server }, которая уменьшается здесь: скачать её сейчас?

# draft
semantic_read_now = Прочитать сейчас

# draft
semantic_remove = Удалить модель для поиска по смыслу

# draft
semantic_remove_asks = Удаление { $model } освободит { $size } в вашей папке данных: поиск по смыслу ничего не найдёт, пока модель не будет скачана снова.

# draft
semantic_remove_description = Удалить из папки данных Skwir модель, необходимую для поиска по смыслу (about:), по её id из списка `semantic.packs`: сначала Skwir прекращает ею пользоваться, и поиск по смыслу ничего не находит, пока её не скачают снова (`semantic.fetch`). Построенные с ней векторы остаются для неё в кеше: когда она будет скачана снова, они опять используются и учитываются в месте смыслового индекса (`semantic.mb`); первый запуск другой модели удаляет их. Никогда не удаляет модель, установленную системой или пакетом, и модель, которая сейчас скачивается

# draft
semantic_remove_fetching = Модель для поиска по смыслу сейчас скачивается: удалите её, когда скачивание завершится

# draft
semantic_remove_unknown = { $id } — не та модель, которую нашёл поиск по смыслу

# draft
semantic_room_full = Место закончилось: ещё не проиндексированные файлы в индекс не попадают, и поиск по смыслу просматривает их папки сам; увеличьте место, чтобы их проиндексировать.

# draft
semantic_room_mb = Место для смыслового индекса

# draft
semantic_room_mb_description_first = В мегабайтах, в кеше.

# draft
semantic_room_mb_description_more = Когда место заканчивается, новые файлы для индекса не читаются, пока оно не освободится.

# draft
semantic_section = Смысловой индекс

# draft
semantic_similar_meaning = По смыслу

# draft
semantic_source = Откуда скачивать модель

# draft
semantic_source_description_first = В обоих случаях модель одна и та же и проверяется файл за файлом.

# draft
semantic_source_description_more = Если копию от Skwir не удаётся получить, скачивается оригинал и уменьшается здесь.

# draft
semantic_source_original = Оригинал, { $size } с { $server }, уменьшается здесь

# draft
semantic_source_skwir = Копия от Skwir, { $size } с { $server }

# Simplified Chinese catalog of skwir-plugin-semantic, drafted by a model from en.ftl (ADR-139): every message is a draft until reviewed.

# draft
semantic_contents = 同时索引文本所说的内容

# draft
semantic_contents_all = 全部，最多 { $size }

# draft
semantic_contents_description_first = 语义搜索也会按文档文本所说的内容查找文档。

# draft
semantic_contents_description_more = 开启后会重新读取所有文档。每个文档所说的内容保存在缓存中，占用语义索引的可用空间。

# draft
semantic_contents_first = 前 { $size }

# draft
semantic_contents_kib = 每个文档读取的文本

# draft
semantic_contents_kib_description_first = 语义搜索读取每个文档文本的多少。

# draft
semantic_contents_kib_description_more = 读取越多，越能找到长文档后面所说的内容，也占用更多空间。更改后会重新读取所有文档。

# draft
semantic_fell_back = 无法获取 Skwir 的副本（{ $error }）：正在从 { $server } 下载原始模型

# draft
semantic_fetch = 下载语义搜索模型

# draft
semantic_fetch_button = 下载

# draft
semantic_fetch_description = 将语义搜索（about:）所需的模型下载到 Skwir 的数据文件夹，来源为 `semantic.source` 指定的服务器：位于 { $offered } 的 Skwir 副本（`skwir`，默认；无法获取时改用位于 { $original } 的原始模型），或仅下载原始模型并在本机精简（`original`）。每个文件都按其固定的大小和哈希值核对；不会发送或下载其他任何内容。下载过程显示在“活动”中，可“取消”，直到模型就位；从下次读取已编入索引的文件夹起，语义搜索即可回答（`index.build` 会立即读取）。

# draft
semantic_fetch_now = 下载

# draft
semantic_fetch_removing = 语义搜索模型正在移除：请在移除结束后再下载

# draft
semantic_fetch_stopped = 语义搜索模型的下载已停止

# draft
semantic_fetched = 模型已就位：读取已编入索引的文件夹后，语义搜索即可回答

# draft
semantic_fetching = 从 { $server } 下载语义搜索模型

# draft
semantic_fetching_already = 语义搜索模型已在下载中

# draft
semantic_fetching_original = 从 { $server } 下载语义搜索模型的原始版本

# draft
semantic_making = 精简语义搜索模型

# draft
semantic_model_absent = 不在本机上：从 { $server } 下载 { $size }；无法获取 Skwir 的副本时，改从 { $original } 下载原始模型 { $original_size }

# draft
semantic_model_absent_alone = 不在本机上：从 { $server } 下载 { $size }

# draft
semantic_model_absent_original = 不在本机上：从 { $server } 下载 { $size }，在本机精简

# draft
semantic_model_fetching = 正在下载：进度见“活动”

# draft
semantic_model_in_place = 已在本机上

# draft
semantic_model_removing = 正在移除

# draft
semantic_model_replaced = { $path } 中已不再是 Skwir 找到的模型

# draft
semantic_model_rows_unread = 无法读取其各行

# draft
semantic_model_unread = 无法读取模型：{ $error }

# draft
semantic_models = 模型

# draft
semantic_models_description_first = 语义搜索需要本机上有此模型。

# draft
semantic_models_description_more = 仅在您要求时下载一次，来源为下方所选的服务器：不会发送或下载其他任何内容。

# draft
semantic_models_list = 语义搜索模型

# draft
semantic_models_list_description = 语义搜索（about:）所需的模型，与“索引”页面所列相同：其 ID、名称、状态（在本机上、正在下载、不存在，或无法读取的原因）以及是否提供“下载”，从内存中回答

# draft
semantic_models_name = 模型

# draft
semantic_models_state = 状态

# draft
semantic_no_data_folder = 没有可存放模型的数据文件夹

# draft
semantic_no_model = 没有用于按含义查找文件的模型：请下载

# draft
semantic_packs = 语义索引的模型

# draft
semantic_packs_description_first = 语义搜索需要本机上有此模型，它在本机理解文件名和文本的含义。

# draft
semantic_packs_description_more = 仅在您要求时下载一次，存入您的数据文件夹：不会发送或下载其他任何内容。

# draft
semantic_packs_list = 本机上的语义搜索模型

# draft
semantic_packs_list_description = 语义搜索（about:）所需的模型，与“设置 › AI”所列相同，从内存中回答：其 ID 和名称；若在本机上，则为其用途、以字节计的大小，以及所在文件夹属于谁（`place`：own、system 或 package）；否则为其状态，以及是否提供“下载”

# draft
semantic_packs_name = 模型

# draft
semantic_packs_state = 位置

# draft
semantic_plugin_description = 语义搜索（about:）按文件名的含义查找文件，支持多种语言：文件名含义的索引，由一次性下载的模型生成

# draft
semantic_plugin_title = 语义索引

# draft
semantic_question = 语义搜索需要一个模型，从 { $server } 下载 { $size }（无法获取 Skwir 的副本时，改从 { $original } 下载原始模型 { $original_size }）：现在下载吗？

# draft
semantic_question_alone = 语义搜索需要一个模型，从 { $server } 下载 { $size }：现在下载吗？

# draft
semantic_question_original = 语义搜索需要一个模型，从 { $server } 下载 { $size }，在本机精简：现在下载吗？

# draft
semantic_read_now = 立即读取

# draft
semantic_remove = 移除语义搜索模型

# draft
semantic_remove_asks = 移除 { $model } 将释放您数据文件夹中的 { $size }：在重新下载之前，语义搜索什么也找不到。

# draft
semantic_remove_description = 按 `semantic.packs` 所列的 ID，从 Skwir 的数据文件夹中删除语义搜索（about:）所需的模型：先释放它；在重新下载（`semantic.fetch`）之前，语义搜索什么也找不到。用它生成的向量会留在缓存中，为它保留：重新下载后会再次使用，并计入语义索引的可用空间（`semantic.mb`）；另一个模型首次运行时会将其删除。绝不删除系统或软件包安装的模型，也不删除正在下载的模型

# draft
semantic_remove_fetching = 语义搜索模型正在下载：请在下载结束后再移除

# draft
semantic_remove_unknown = { $id } 不是语义搜索找到的模型

# draft
semantic_room_full = 已满：尚未编入索引的文件会被略过，语义搜索会遍历其所在的文件夹；请增加可用空间以将它们编入索引。

# draft
semantic_room_mb = 语义索引的可用空间

# draft
semantic_room_mb_description_first = 以兆字节计，位于缓存中。

# draft
semantic_room_mb_description_more = 超出后，在腾出空间之前不再为索引读取任何内容。

# draft
semantic_section = 语义索引

# draft
semantic_similar_meaning = 按含义

# draft
semantic_source = 模型来源

# draft
semantic_source_description_first = 无论哪种方式，模型都相同，并逐个文件核对。

# draft
semantic_source_description_more = 无法获取 Skwir 的副本时，会读取原始模型并在本机精简。

# draft
semantic_source_original = 原始模型，从 { $server } 下载 { $size }，在本机精简

# draft
semantic_source_skwir = Skwir 的副本，从 { $server } 下载 { $size }

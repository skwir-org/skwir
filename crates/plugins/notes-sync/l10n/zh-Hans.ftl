# Simplified Chinese catalog of skwir-plugin-notes-sync, drafted by a model from en.ftl (ADR-139): every message is a draft until reviewed.

# draft
notes_sync_add = 添加文件夹

# draft
notes_sync_agree = { $folder }的标注与其标注文件一致

# draft
notes_sync_agree_many = { $count } 个文件夹的标注与其标注文件一致

# draft
notes_sync_cancelled = 在完成前已停止

# draft
notes_sync_changed_since = { $file }在读取后已更改：请重新同步

# draft
notes_sync_command = 同步标注

# draft
notes_sync_command_description = 将 notes-sync.folders 中列出的某个文件夹（按其 `id`，或全部文件夹）的标注与其标注文件合并，统计每条标注的更改次数，以本机上次同步时的内容为基准：一个计划，先设置此处有变化的文件的标注，再写入标注文件

# draft
notes_sync_decided_here = 有 { $count } 个文件的评分或注释在此处和另一台计算机上都被更改：保留本机的版本。

# draft
notes_sync_file = 标注文件

# draft
notes_sync_file_description = 保存其标注的文件，首次同步时创建：放在您的其他计算机能访问的文件夹中

# draft
notes_sync_file_gone = { $file } 不存在，但此文件夹曾与它同步：请连接其服务器或插入其驱动器。要重新开始，请将该文件夹从列表中移除，然后再次添加。

# draft
notes_sync_file_shared = { $file } 是多个文件夹的标注文件：请在“设置 › 标签和标注”中为每个文件夹指定各自的文件

# draft
notes_sync_file_unread = 无法读取 { $file }：{ $error }

# draft
notes_sync_file_wrong = { $file }：{ $reason }

# draft
notes_sync_folder = 文件夹

# draft
notes_sync_folder_description = 要保存其中文件标注的文件夹，包括其下的所有内容

# draft
notes_sync_folder_gone = 包含{ $file }的文件夹不存在：请连接其服务器或插入其驱动器，然后重新同步

# draft
notes_sync_folders = 保存在文件中的标注

# draft
notes_sync_folders_description = 每个文件夹的标签、评分和注释，保存在您的其他计算机也能访问的标注文件中。

# draft
notes_sync_folders_more = 请将其保存在同步工具共享的文件夹、服务器上的文件夹或 git 副本中。同步会将其与文件自身的标注合并，在此处和每台计算机上都是如此。

# draft
notes_sync_later = { $file } 由更新版本的 Skwir 写入：请更新 Skwir 后再同步

# draft
notes_sync_no_folder = 没有文件夹 { $id } 将标注保存在标注文件中

# draft
notes_sync_no_header = 它不是 Skwir 的标注文件

# draft
notes_sync_none = 没有文件夹将标注保存在标注文件中：请在“设置 › 标签和标注”中添加一个

# draft
notes_sync_not_utf8 = 它不是 UTF-8 文本

# draft
notes_sync_note_two = { $first }{ $second }

# draft
notes_sync_plugin_description = 将文件夹的标签、评分和注释保存在您所选位置的标注文件中（同步的文件夹、服务器上的文件夹、git 副本），同步时与文件自身的标注合并

# draft
notes_sync_plugin_title = 多台计算机上的标注

# draft
notes_sync_put_back_did = 已将{ $file }恢复原样

# draft
notes_sync_put_back_will = 将{ $file }恢复原样

# draft
notes_sync_retag_did = 已为{ $name }添加标签{ $tags }，并移除{ $gone }

# draft
notes_sync_retag_will = 为{ $name }添加标签{ $tags }，并移除{ $gone }

# draft
notes_sync_root_encrypted = { $folder } 位于加密驱动器或保险库中：标注文件会以未加密的形式保存其中文件的名称和标注

# draft
notes_sync_root_not_read = 无法读取 { $folder }：{ $error }

# draft
notes_sync_root_private = { $folder } 为私密文件夹：不会读取其中的任何内容

# draft
notes_sync_set_already = { $name }的标注已是同步后的内容

# draft
notes_sync_set_did = 已将{ $name }的标注设为同步后的内容

# draft
notes_sync_set_will = 将{ $name }的标注设为同步后的内容

# draft
notes_sync_sync_now = 立即同步

# draft
notes_sync_task = 同步{ $folder }的标注

# draft
notes_sync_task_many = 同步 { $count } 个文件夹的标注

# draft
notes_sync_title = 同步{ $folder }的标注

# draft
notes_sync_title_many = 同步 { $count } 个文件夹的标注

# draft
notes_sync_unnamed = 有 { $count } 个名称不是 UTF-8 文本：标注文件无法保存其标注。

# draft
notes_sync_unread = 有 { $count } 个文件的标注无法读取：保持原样。

# draft
notes_sync_untag_did = 已从{ $name }移除标签{ $tags }

# draft
notes_sync_untag_will = 从{ $name }移除标签{ $tags }

# draft
notes_sync_write_did = 已将{ $folder }的标注保存到{ $file }

# draft
notes_sync_write_will = 将{ $folder }的标注保存到{ $file }

# draft
notes_sync_wrong_line = 第 { $line } 行不是文件的标注

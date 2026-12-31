# Simplified Chinese catalog of skwir-plugin-notes-sync, drafted by a model from en.ftl (ADR-139): every message is a draft until reviewed.

# draft
notes_sync_add = 添加文件夹

# draft
notes_sync_agree = { $folder }的标注在此处与您的其他计算机上一致

# draft
notes_sync_agree_many = { $count } 个文件夹的标注在此处与您的其他计算机上一致

# draft
notes_sync_ask_first = { $folder }的标注已准备好与您的其他计算机进行首次同步

# draft
notes_sync_ask_waits = { $folder }中有 { $count } 个文件的标注在 Skwir 之外丢失或被替换。是否查看？

# draft
notes_sync_automatic = 自动同步

# draft
notes_sync_automatic_description = Skwir 打开时，在一台计算机上更改的标注也会在其他计算机上更改。

# draft
notes_sync_automatic_more = 您的更改会在几秒后共享，其他计算机的更改会在其文件到达时直接应用，无需审阅：历史记录会列出每次同步，并可撤销。有两种情况会等待您查看：文件夹的首次同步，以及在 Skwir 之外丢失或被替换的标注。

# draft
notes_sync_automatic_synced = { $machines ->
        [0] 已开启。上次同步时间：{ $time }；尚无其他计算机同步。
       *[other] 已开启。上次同步时间：{ $time }，与其他 { $machines } 台计算机同步。
    }

# draft
notes_sync_cancelled = 在完成前已停止

# draft
notes_sync_carried_did = 已保留您的命令发送的内容

# draft
notes_sync_carried_will = 保留您的命令已发送的内容

# draft
notes_sync_carry_did = 已在同步文件夹中运行您的命令

# draft
notes_sync_carry_will = 在同步文件夹中运行您的命令

# draft
notes_sync_clear_did = 已移除{ $name }的标注

# draft
notes_sync_clear_will = 移除{ $name }的标注

# draft
notes_sync_command = 同步标注

# draft
notes_sync_command_description = 将 notes-sync.folders 中所列文件夹（按其 `id`，或全部）的标注与其他计算机在同步文件夹中对其文件的记录合并，保留每项标注的最新更改：生成一个计划，设置此处有变化的文件的标注，然后写入此计算机的标注文件

# draft
notes_sync_command_failed = 同步文件夹的命令失败：{ $reason }

# draft
notes_sync_command_setting = 要运行的命令

# draft
notes_sync_command_setting_description = 每次同步时在同步文件夹中运行，适用于不会自行跟踪该文件夹的工具：git、rclone。

# draft
notes_sync_command_setting_more = Skwir 会写入此计算机的文件，运行命令，然后读取其他计算机的文件；自动同步时最多每两分钟运行一次。指南中提供了适用于 git 和 WebDAV 的命令行。Skwir 不保存任何密码：工具使用自己的密码。

# draft
notes_sync_decided = { $count } 个文件的评分或评论在此处和另一台计算机上都有更改：保留最新的更改。

# draft
notes_sync_file_gone = { $file } 不存在，但此文件夹曾与它同步：请连接其服务器或插入其驱动器。要重新开始，请将该文件夹从列表中移除，然后再次添加。

# draft
notes_sync_file_unread = 无法读取 { $file }：{ $error }

# draft
notes_sync_file_unwritten = 无法写入 { $file }：{ $error }

# draft
notes_sync_file_wrong = { $file }：{ $reason }

# draft
notes_sync_folder = 文件夹

# draft
notes_sync_folder_description = 要同步其中文件标注的文件夹，包括其下的所有内容

# draft
notes_sync_folders = 已同步的文件夹

# draft
notes_sync_folders_description = 这些文件夹中文件的标签、评分和评论在您的各台计算机上保持一致。

# draft
notes_sync_folders_more = 每台计算机都有该文件夹自己的副本，位置任意：通过文件夹名称和文件在其中的路径来对应。

# draft
notes_sync_later = { $file } 由更新版本的 Skwir 写入：请更新 Skwir 后再同步

# draft
notes_sync_look = 查看

# draft
notes_sync_machine_description = 此计算机的文件在同步文件夹中的名称，只创建一次。

# draft
notes_sync_name = 在每台计算机上的名称

# draft
notes_sync_name_description = 在每台计算机上填写相同的名称；留空则使用文件夹自身的名称

# draft
notes_sync_name_shared = 多个文件夹都名为{ $name }：请在“设置 › 标签和标注”中为每个文件夹指定不同的名称

# draft
notes_sync_name_wrong = { $name }不能在所有系统上用作文件名：请在“设置 › 标签和标注”中为 { $folder } 指定其他名称

# draft
notes_sync_no_folder = 没有同步的文件夹 { $id }

# draft
notes_sync_no_header = 它不是 Skwir 的标注文件

# draft
notes_sync_no_place = 尚未选择同步文件夹：请在“设置 › 标签和标注”中指定一个您的其他计算机可以访问的文件夹

# draft
notes_sync_none = 没有同步的文件夹：请在“设置 › 标签和标注”中添加一个

# draft
notes_sync_not_brought = 未先运行您的命令：其他计算机自上次运行以来所做的更改将在之后的同步中到达。

# draft
notes_sync_not_utf8 = 它不是 UTF-8 文本

# draft
notes_sync_note_two = { $first }{ $second }

# draft
notes_sync_place = 同步文件夹

# draft
notes_sync_place_description = 您的所有计算机都能访问的文件夹，每台计算机在其中保存自己文件的标注。

# draft
notes_sync_place_gone = 同步文件夹{ $folder }不存在：请连接其服务器或插入其驱动器，然后重新同步

# draft
notes_sync_place_more = 可以是同步工具的文件夹（Syncthing、Nextcloud、Dropbox）、在 Skwir 中打开的服务器文件夹，或 git 副本。每台计算机在其中写入自己的文件，因此不会有两台写入同一个文件。

# draft
notes_sync_plugin_description = 通过您的计算机共享的文件夹（同步工具的文件夹、服务器文件夹或 git 副本），让您文件夹中的标签、评分和评论在各台计算机上保持一致

# draft
notes_sync_plugin_title = 多台计算机上的标注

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
notes_sync_section = 多台计算机

# draft
notes_sync_set_already = { $name }的标注已是同步后的内容

# draft
notes_sync_set_did = 已将{ $name }的标注设为：{ $notes }

# draft
notes_sync_set_will = 将{ $name }的标注设为：{ $notes }

# draft
notes_sync_settle_did = 已将{ $folder }的标注共享给您的其他计算机

# draft
notes_sync_settle_will = 将{ $folder }的标注共享给您的其他计算机

# draft
notes_sync_sync_now = 立即同步

# draft
notes_sync_tags = 同时同步颜色、固定标签和类别

# draft
notes_sync_tags_description = 您的标签在每台计算机上具有相同的颜色、固定状态和单标签类别。

# draft
notes_sync_tags_did = 已将您其他计算机上的颜色、固定状态和类别应用到您的标签

# draft
notes_sync_tags_more = 它们与标注一起保存在同步文件夹中，保留每项的最新更改。放入同步文件夹并在一台计算机上添加的标签词典，会在所有计算机上使用。

# draft
notes_sync_tags_tell_did = 已将您标签的颜色、固定状态和类别共享给您的其他计算机

# draft
notes_sync_tags_tell_will = 将您标签的颜色、固定状态和类别共享给您的其他计算机

# draft
notes_sync_tags_will = 将您其他计算机上的颜色、固定状态和类别应用到您的标签

# draft
notes_sync_task = 同步{ $folder }的标注

# draft
notes_sync_task_many = 同步 { $count } 个文件夹的标注

# draft
notes_sync_tell_did = 已从您的其他计算机上移除{ $name }不再具有的标注

# draft
notes_sync_tell_tags_did = 在您的其他计算机上也已从{ $name }移除标签{ $tags }

# draft
notes_sync_tell_tags_will = 在您的其他计算机上也从{ $name }移除标签{ $tags }

# draft
notes_sync_tell_will = 从您的其他计算机上移除{ $name }不再具有的标注

# draft
notes_sync_title = 同步{ $folder }的标注

# draft
notes_sync_title_many = 同步 { $count } 个文件夹的标注

# draft
notes_sync_unnamed = { $count } 个名称不是 UTF-8 文本：标注文件无法保存它们的标注。

# draft
notes_sync_unread = 无法读取 { $count } 个文件的标注：它们将保持原样。

# draft
notes_sync_unsettle_did = 已将{ $folder }的标注保留为此处原来的内容

# draft
notes_sync_unsettle_will = 将{ $folder }的标注保留为此处原来的内容

# draft
notes_sync_untag_did = 已从{ $name }移除标签{ $tags }

# draft
notes_sync_untag_will = 从{ $name }移除标签{ $tags }

# draft
notes_sync_untags_did = 已恢复您标签在此处原有的颜色、固定状态和类别

# draft
notes_sync_untags_will = 恢复您标签在此处原有的颜色、固定状态和类别

# draft
notes_sync_untell_did = 已在您的其他计算机上恢复{ $name }的标注

# draft
notes_sync_untell_will = 在您的其他计算机上恢复{ $name }的标注

# draft
notes_sync_waits = { $count } 个文件的标注在 Skwir 之外丢失或被替换：请按“立即同步”进行查看。

# draft
notes_sync_waits_first = { $folder }正在等待首次同步：请按“立即同步”进行查看。

# draft
notes_sync_wrong_line = 第 { $line } 行不是文件的标注

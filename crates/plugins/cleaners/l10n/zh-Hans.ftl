# Simplified Chinese catalog of skwir-plugin-cleaners, drafted by a model from en.ftl (ADR-139): every message is a draft until reviewed.

# draft
cleaners_cancelled = 在完成前已停止

# draft
cleaners_clean_up_menu = 在文件夹菜单中列出清理工具

# draft
cleaners_clean_up_menu_description = 文件夹“清理”子菜单的项目：在单独选中的文件夹下查找重复文件、相似图片和空文件夹；未选中任何内容时为显示的文件夹；否则为 `folder`；每一项仅在其区分文件所依据的内容被读取时出现。从内存中回答

# draft
cleaners_duplicate_mark = 与 { $kept } 相同，保留的是后者

# draft
cleaners_duplicates = 查找要移到回收站的重复文件

# draft
cleaners_duplicates_description = 某个文件夹下内容相同（按哈希值判断）的文件：每组保留最旧的副本，其余的移到回收站（计划，需审阅）。硬链接是同一个文件，绝不算作重复；空文件会被略过

# draft
cleaners_duplicates_empty = 已略过 { $count } 个空文件：所有空文件都相同。

# draft
cleaners_duplicates_kept = 每组副本中保留最先修改的那一份：{ $kept }。

# draft
cleaners_duplicates_no_hashes = 重复文件依据文件内容识别，而读取内容的“索引”插件已停用：请在“设置 › 插件”中启用它

# draft
cleaners_duplicates_none = { $root } 下没有重复文件

# draft
cleaners_duplicates_none_unread = { $root } 下没有重复文件；有 { $count } 个与其他文件大小相同的文件无法读取

# draft
cleaners_duplicates_title = 将 { $count } 个重复副本移到回收站

# draft
cleaners_duplicates_unread = 有 { $count } 个与其他文件大小相同的文件无法读取，已略过。

# draft
cleaners_duplicates_working = 在{ $folder }中查找重复文件

# draft
cleaners_empty_folders = 查找要移到回收站的空文件夹

# draft
cleaners_empty_folders_description = 将某个文件夹下完全为空（连隐藏文件都没有）或只包含空文件夹的文件夹移到回收站，每组只移最外层的那个（计划，需审阅）。该文件夹本身、其中隐藏的内容，以及每个作为位置的文件夹（侧边栏中的、桌面环境自带的、书签）都会保留

# draft
cleaners_empty_folders_working = 在{ $folder }中查找空文件夹

# draft
cleaners_empty_mark = { $inside ->
        [0] 其中没有任何内容
       *[other] 其中只有 { $inside } 个空文件夹
    }

# draft
cleaners_empty_none = { $root } 下没有空文件夹

# draft
cleaners_empty_places = 即使为空，也会保留 { $count } 个作为位置的文件夹（侧边栏中的、您的桌面环境自带的、书签）。

# draft
cleaners_empty_title = 将 { $count } 个空文件夹移到回收站

# draft
cleaners_empty_within = 其中的 { $count } 个空文件夹会一并移走。

# draft
cleaners_find_duplicates = 查找重复文件

# draft
cleaners_find_empty_folders = 查找空文件夹

# draft
cleaners_find_similar_pictures = 查找相似图片

# draft
cleaners_in_trash = { $folder } 在回收站中

# draft
cleaners_more = 另外 { $count } 个

# draft
cleaners_no_downloads = 没有“下载”文件夹

# draft
cleaners_no_trash_there = { $folder } 位于由某个程序挂载的网络文件夹中，该文件夹没有回收站：清理工具找到的内容都会移到回收站

# draft
cleaners_note_three = { $first }{ $second }{ $third }

# draft
cleaners_note_two = { $first }{ $second }

# draft
cleaners_plugin_description = 查找重复文件、相似图片、空文件夹和旧的下载文件，并提议将它们移到回收站：在任何内容移动之前，您都会先审阅它找到的内容

# draft
cleaners_plugin_title = 清理工具

# draft
cleaners_root_not_read = 无法读取 { $folder }：{ $error }

# draft
cleaners_root_private = { $root } 为私密文件夹：不会查看其中的任何内容

# draft
cleaners_similar = 查找要移到回收站的相似图片

# draft
cleaners_similar_description = 某个文件夹下外观相似的图片，按从缩略图读取的外观哈希值判断：缩放过、重新编码过或稍加编辑过的副本。每组保留像素最多的一张，像素一样多时保留最先修改的一张；其余的提议移到回收站，每张都标为不确定，在审阅中勾选之前会被略过（计划，需审阅）。硬链接是同一个文件。distance（0 到 16，省略时为 10）表示两张图片的 64 位中最多可以有几位不同

# draft
cleaners_similar_kept = 每组外观相似的图片中保留像素最多的一张，像素一样多时保留最先修改的一张：{ $kept }。

# draft
cleaners_similar_mark = 与 { $kept } 相似，保留的是后者

# draft
cleaners_similar_mark_larger = 与 { $kept } 相似，保留的是后者：后者的像素更多

# draft
cleaners_similar_mark_older = 与 { $kept } 相似，保留的是后者：后者最先修改

# draft
cleaners_similar_no_looks = 相似图片依据外观识别，而读取外观的“索引”插件已停用：请在“设置 › 插件”中启用它

# draft
cleaners_similar_none = { $root } 下没有相似图片

# draft
cleaners_similar_none_unread = { $root } 下没有相似图片；有 { $count } 张图片无法读取

# draft
cleaners_similar_plain = 已略过 { $count } 张单一颜色的图片：它们没有可比较的外观。

# draft
cleaners_similar_title = 将 { $count } 张相似图片移到回收站

# draft
cleaners_similar_too_far = distance 至多为 { $most }

# draft
cleaners_similar_unread = 有 { $count } 张图片无法读取，已略过。

# draft
cleaners_similar_working = 在{ $folder }中查找相似图片

# draft
cleaners_stale_downloads = 查找要移到回收站的旧下载文件

# draft
cleaners_stale_downloads_description = 将“下载”文件夹及其子文件夹中 90 天（或给定的天数，每天 24 小时）未动过的文件移到回收站：此后既未修改，也未在那里创建、重命名或移入，无论它们带有什么日期（计划，需审阅）。仍在写入的下载文件绝不会被选中

# draft
cleaners_stale_downloads_working = 在{ $folder }中查找旧下载文件

# draft
cleaners_stale_mark = { $days } 天未动过

# draft
cleaners_stale_no_days = older_than_days 至少为 1

# draft
cleaners_stale_none = { $folder } 中没有超过 { $days } 天未修改的文件

# draft
cleaners_stale_note = { $folder } 中超过 { $days } 天（每天 24 小时）未动过的文件：此后既未修改，也未在那里创建、重命名或移入，无论它们带有什么日期。

# draft
cleaners_stale_title = 将 { $count } 个旧下载文件移到回收站

# draft
cleaners_stale_unsure = 已略过 { $count } 个日期在未来的文件。

# draft
cleaners_under_way = { $task }已在进行中：结束后，找到的内容将提交给您审阅

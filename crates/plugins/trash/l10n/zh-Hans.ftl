# Simplified Chinese catalog of skwir-plugin-trash, drafted by a model from en.ftl (ADR-139): every message is a draft until reviewed.

# draft
trash_empty = 回收站是空的

# draft
trash_empty_all = 清空回收站

# draft
trash_empty_all_description = 永久删除回收站中的每个文件（计划，不可撤销）

# draft
trash_empty_detail = 移到回收站的文件会留在这里，直到回收站被清空：可从文件的菜单中恢复它们。

# draft
trash_empty_menu = 清空回收站…

# draft
trash_empty_title = 清空回收站

# draft
trash_folder_empty = 此文件夹是空的

# draft
trash_folder_empty_detail = 它原有的内容已不在回收站中。

# draft
trash_list = 列出回收站

# draft
trash_list_description = 返回回收站中的文件：每个文件的名称、原位置、当前位置，以及移入回收站的时间

# draft
trash_move_title = 移到回收站

# draft
trash_plugin_description = 将回收站作为一个位置：恢复其中的文件、永久删除它们、清空回收站

# draft
trash_plugin_title = 回收站

# draft
trash_put = 移到回收站

# draft
trash_put_description = 将文件移到回收站（计划）：窗格中的所选项目，或给定的项目（拖放到回收站上的文件）

# draft
trash_restore = 从回收站恢复

# draft
trash_restore_description = 将回收站中的文件恢复到原来的位置（计划）：回收站窗格中的所选项目，或给定的项目

# draft
trash_restore_title = 从回收站恢复

# draft
trash_title = 回收站

# draft
trash_allow = 允许 Skwir 显示回收站

# draft
trash_allow_description = 打开“系统设置”中的“完全磁盘访问权限”页面，Mac 在此允许 Skwir 读取回收站

# draft
trash_empty_locked = { $count ->
       *[other] { $count } 个项目已锁定：它们也会被删除。
    }

# draft
trash_empty_others = { $count ->
       *[other] { $count } 个项目属于其他用户，将会保留：请在访达中清空回收站以移除它们。
    }

# draft
trash_empty_locked_others = 已锁定的项目也会被删除。{ $count ->
       *[other] { $count } 个项目属于其他用户，将会保留：请在访达中清空回收站以移除它们。
    }

# draft
trash_needs_access = Skwir 需要“完全磁盘访问权限”才能显示回收站。请在“系统设置”中为 Skwir 打开它，然后重新打开 Skwir。

# draft
trash_only_others = 回收站中只有其他用户的文件：请在访达中清空回收站以移除它们。

# draft
trash_open_privacy = 打开隐私设置

# draft
trash_origin_unknown = { $count ->
        [1] 不知道{ $name }来自哪里：请将它拖出回收站，放到你想要的位置。
       *[other] 不知道其中 { $count } 个文件来自哪里：请将它们拖出回收站，放到你想要的位置。
    }

# draft
trash_allow_failed = 无法打开“系统设置”：{ $error }

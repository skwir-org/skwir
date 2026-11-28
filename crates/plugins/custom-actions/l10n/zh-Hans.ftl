# Simplified Chinese catalog of skwir-plugin-custom-actions, drafted by a model from en.ftl (ADR-139): every message is a draft until reviewed.

# draft
custom_actions_add = 添加动作

# draft
custom_actions_add_command = 为所选内容添加自定义动作

# draft
custom_actions_add_command_description = 在设置中打开新自定义动作的表单，其显示对象和类型根据 `entries` 填写，未提供时根据窗格中的所选内容填写

# draft
custom_actions_add_menu = 添加自定义动作…

# draft
custom_actions_applies_both = 文件和文件夹

# draft
custom_actions_applies_files = 文件

# draft
custom_actions_applies_folders = 文件夹

# draft
custom_actions_applies_here = 所显示的文件夹

# draft
custom_actions_copied = { $action }的输出

# draft
custom_actions_count_any = 任意数量

# draft
custom_actions_count_one = 单个

# draft
custom_actions_count_several = 多个

# draft
custom_actions_ended = 程序已结束，退出状态码为 { $status }

# draft
custom_actions_ended_saying = 程序已结束，退出状态码为 { $status }：{ $errors }

# draft
custom_actions_failed = { $action }未能运行：{ $error }

# draft
custom_actions_field_applies = 显示于

# draft
custom_actions_field_count = 项目数量

# draft
custom_actions_field_enabled = 启用

# draft
custom_actions_field_group = 菜单分组

# draft
custom_actions_field_label = 名称

# draft
custom_actions_field_label_description = 菜单中显示的文字。

# draft
custom_actions_field_label_placeholder = 在我的编辑器中打开

# draft
custom_actions_field_line = 命令

# draft
custom_actions_field_line_description = 程序及其参数：%F 将所有所选路径交给它，%f 为每个路径各运行一次。

# draft
custom_actions_field_line_placeholder = editor %F

# draft
custom_actions_field_runs = 运行方式

# draft
custom_actions_field_submenu = 子菜单

# draft
custom_actions_field_submenu_description = 指定同一子菜单的动作会放在其中。

# draft
custom_actions_field_submenu_placeholder = 无

# draft
custom_actions_field_types = 类型

# draft
custom_actions_field_types_description = 种类、类型或扩展名，以逗号分隔；留空表示任意类型。

# draft
custom_actions_field_types_placeholder = image, .gpx, application/pdf

# draft
custom_actions_for_files = { $action }仅适用于文件

# draft
custom_actions_for_folders = { $action }仅适用于文件夹

# draft
custom_actions_for_one = { $action }每次只能用于一个项目

# draft
custom_actions_for_several = { $action }只能同时用于多个项目

# draft
custom_actions_for_types = { $action }仅适用于{ $types }

# draft
custom_actions_form = 运行{ $action }

# draft
custom_actions_form_in = 运行{ $submenu }中的{ $action }

# draft
custom_actions_found_code = 其命令使用了{ $code }，这是 { $manager } 专有的代码

# draft
custom_actions_found_condition = 它按 Skwir 无法判断的条件显示

# draft
custom_actions_found_count = 它要求的项目数量 Skwir 不支持

# draft
custom_actions_found_description = Dolphin、Nemo、Thunar 和 Nautilus 为您保存的动作，与您自己的动作一样运行。

# draft
custom_actions_found_description_more = 只读取属于您的动作，从各文件管理器保存它们的位置读取；若某个动作要求 Skwir 做不到的事，会列出并说明原因。

# draft
custom_actions_found_follow = 是否读取其他文件管理器的动作

# draft
custom_actions_found_follow_description = 按 `on` 的值，提供或不提供文件管理器 `manager`（dolphin、nemo、thunar 或 nautilus）保存的动作

# draft
custom_actions_found_left_out = 未采用：{ $why }

# draft
custom_actions_found_list = 列出其他文件管理器的动作

# draft
custom_actions_found_list_description = Dolphin、Nemo、Thunar 和 Nautilus 为您保存的动作，与设置中的列表相同：按文件管理器分组，每个动作附带其勾选状态，或未采用的原因

# draft
custom_actions_found_missing = 它运行的 { $program } 未安装

# draft
custom_actions_found_not_executable = Dolphin 只有在您的服务菜单被标记为可执行后才会运行它

# draft
custom_actions_found_not_files = 它适用于本机文件以外的位置

# draft
custom_actions_found_pattern = 它适用的名称 Skwir 无法识别为类型

# draft
custom_actions_found_setting = 来自其他文件管理器

# draft
custom_actions_found_tick = 启用或停用其他文件管理器的动作

# draft
custom_actions_found_tick_description = 按 `on` 的值，在 Skwir 的菜单中提供或不提供其他文件管理器保存的动作 `id`

# draft
custom_actions_found_type = 它适用于{ $word }，而 Skwir 无法将其识别为类型

# draft
custom_actions_group_change = 更改

# draft
custom_actions_group_describe = 描述

# draft
custom_actions_group_keep = 复制与保留

# draft
custom_actions_group_make = 新建与查找

# draft
custom_actions_group_open = 打开

# draft
custom_actions_group_tools = 视图与工具

# draft
custom_actions_hidden_data = 其他文件管理器中已停用的动作，按 ID 列出

# draft
custom_actions_list = 列出自定义动作

# draft
custom_actions_list_description = 可以运行的自定义动作，按其顺序排列，先是您的，然后是其他文件管理器保存的：每个动作的 `id`、`label`、命令 `line`、适用对象 `applies`（files、folders、both、here）、`count`（any、one、several）、`types`、运行方式 `runs`（background、terminal、output）、菜单分组 `group`、`submenu` 以及是否启用 `enabled`

# draft
custom_actions_names_no_files = 该命令未指定任何文件：添加 %F 传入全部文件，或添加 %f 为每个文件各运行一次

# draft
custom_actions_needs_id = 每个动作都需要一个 ID：用 id = "…" 为其指定一个

# draft
custom_actions_needs_label = 每个动作都需要一个名称

# draft
custom_actions_no_manager = { $manager }不是 Skwir 会读取其动作的文件管理器：dolphin、nemo、thunar 或 nautilus

# draft
custom_actions_no_such = 没有 ID 为{ $id }的自定义动作：它可能已被删除

# draft
custom_actions_not_a_type = { $word }不是任何类型：请写种类（image）、类型（image/png、image/*）或扩展名（.png）

# draft
custom_actions_off = { $action }已停用

# draft
custom_actions_off_data = 不读取其动作的文件管理器：dolphin、nemo、thunar、nautilus

# draft
custom_actions_plugin_description = 您自己的程序，可从所选内容的菜单、命令面板或快捷键对其运行

# draft
custom_actions_plugin_title = 自定义动作

# draft
custom_actions_run = 运行自定义动作

# draft
custom_actions_run_description = 对 `entries`（否则为窗格中的所选项目）运行自定义动作 `action`（其 ID，与 `custom-actions.list` 给出的一致）；文件夹空白处的动作则对所显示的文件夹运行

# draft
custom_actions_runs_background = 在后台

# draft
custom_actions_runs_output = 复制其输出

# draft
custom_actions_runs_terminal = 在终端中

# draft
custom_actions_setting = 您的动作

# draft
custom_actions_setting_description = 对所选内容运行的程序，可从其菜单、命令面板或快捷键运行。

# draft
custom_actions_setting_description_more = 命令由程序及其参数组成，不经任何 shell 解析：%F 将所有所选路径交给它，%f 为每个路径各运行一次，%u 和 %U 以地址形式给出路径，%% 表示百分号。要运行 shell，请写 sh -c "…" sh %F。

# draft
custom_actions_terminal_not_yet = { $system } 暂不支持在终端中运行动作

# draft
custom_actions_terminal_once = 在终端中，动作会一次性获得所有文件：请使用 %F 或 %U

# draft
custom_actions_twice = 同一菜单中有两个动作都叫{ $action }：请为其中一个改名

# draft
custom_actions_wrong = { $action }：{ $error }

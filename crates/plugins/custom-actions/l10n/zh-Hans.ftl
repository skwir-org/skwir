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
custom_actions_describe = 说明自定义动作的命令将运行什么

# draft
custom_actions_describe_description = 其他字段为 `values`（`applies`、`runs`）的动作，其命令行 `text` 将运行什么，以 `says` 给出，或无法运行的原因：即其表单在输入时于该字段下方显示的内容

# draft
custom_actions_ended = 程序已结束，退出状态码为 { $status }

# draft
custom_actions_ended_saying = 程序已结束，退出状态码为 { $status }：{ $errors }

# draft
custom_actions_ends_close = 关闭终端

# draft
custom_actions_ends_keep = 保持打开

# draft
custom_actions_failed = { $action }未能运行：{ $error }

# draft
custom_actions_field_applies = 显示于

# draft
custom_actions_field_count = 项目数量

# draft
custom_actions_field_count_description = 无论选中多少个项目都显示，仅在选中一个时显示，或仅在同时选中多个时显示。

# draft
custom_actions_field_enabled = 在菜单中显示

# draft
custom_actions_field_ends = 结束时

# draft
custom_actions_field_group = 菜单分组

# draft
custom_actions_field_group_description = 它在菜单中所处的部分，位于所列的菜单项之间。

# draft
custom_actions_field_icon = 图标

# draft
custom_actions_field_label = 名称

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
custom_actions_field_submenu_description = 您自己的子菜单（指定它的动作会集中在其中），或菜单中已有的子菜单。

# draft
custom_actions_field_submenu_icon = 子菜单图标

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
custom_actions_form_in_kept = 运行{ $submenu }中的{ $action }（{ $manager }）

# draft
custom_actions_form_in_kept_here = 在显示的文件夹中运行{ $submenu }中的{ $action }（{ $manager }）

# draft
custom_actions_form_kept = 运行{ $action }（{ $manager }）

# draft
custom_actions_form_kept_here = 在显示的文件夹中运行{ $action }（{ $manager }）

# draft
custom_actions_found_code = 其命令使用了{ $code }，这是 { $manager } 专有的代码

# draft
custom_actions_found_code_format = 其命令使用了{ $code }，这是 FileManager-Actions 格式专有的代码

# draft
custom_actions_found_condition = 它按 Skwir 无法判断的条件显示

# draft
custom_actions_found_count = 它要求的项目数量 Skwir 不支持

# draft
custom_actions_found_description = Dolphin、Nemo、Thunar、Nautilus、PCManFM-Qt 和 Caja 为您保存的动作，与您自己的动作一样运行。

# draft
custom_actions_found_description_more = 只读取属于您的动作，从各文件管理器保存它们的位置读取；若某个动作要求 Skwir 做不到的事，会列出并说明原因。

# draft
custom_actions_found_desktop = 它在其他桌面上显示，而不是在您的桌面上

# draft
custom_actions_found_expands = 其命令在双引号内含有{ $character }，shell 会解析它，而 Skwir 不会

# draft
custom_actions_found_first_only = 它针对多个项目显示，却只接收其中的第一个

# draft
custom_actions_found_folder = 它在自己的文件夹中运行，而不是在所选项目所在的文件夹中

# draft
custom_actions_found_follow = 是否读取其他文件管理器的动作

# draft
custom_actions_found_follow_description = 按 `on` 的值，提供或不提供文件管理器 `manager`（dolphin、nemo、thunar、nautilus，或用于 PCManFM-Qt 和 Caja 的 file-manager-actions）保存的动作

# draft
custom_actions_found_here = { $action }（在显示的文件夹中）

# draft
custom_actions_found_left_out = 未采用：{ $why }

# draft
custom_actions_found_list = 列出其他文件管理器的动作

# draft
custom_actions_found_list_description = Dolphin、Nemo、Thunar、Nautilus、PCManFM-Qt 和 Caja 为您保存的动作，与设置中的列表相同：按文件管理器分组，每个动作附带其勾选状态，或未采用的原因

# draft
custom_actions_found_missing = 它运行的 { $program } 未安装

# draft
custom_actions_found_names_and_types = 它同时限定名称和类型，而 Skwir 只按其中之一判断

# draft
custom_actions_found_not_executable = Dolphin 只有在您的服务菜单被标记为可执行后才会运行它

# draft
custom_actions_found_not_files = 它适用于本机文件以外的位置

# draft
custom_actions_found_pattern = 它适用的名称 Skwir 无法识别为类型

# draft
custom_actions_found_profiles = 它有多个配置方案，按 Skwir 不读取的条件选用，或者一个也没有

# draft
custom_actions_found_setting = 来自其他文件管理器

# draft
custom_actions_found_terminal_each = 它为每个所选项目各打开一个终端，且在选中多个项目时显示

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
custom_actions_line_example_compare = 比较所选文件

# draft
custom_actions_line_example_editor = 在同一个编辑器窗口中打开所选内容

# draft
custom_actions_line_example_shell = 运行 shell：它要读取的内容放在引号中，路径放在 sh 之后

# draft
custom_actions_line_examples = 示例

# draft
custom_actions_line_files = 所选文件

# draft
custom_actions_line_files_note = 最多使用其中一个，且须在引号之外。用于文件的命令须写明文件：未写明时不会自动添加。在文件夹空白处，%f 即该文件夹。

# draft
custom_actions_line_many = 所有所选路径，一次运行

# draft
custom_actions_line_many_uris = 所有所选文件，以地址形式（file://…），一次运行

# draft
custom_actions_line_one = 一个路径：命令为每个路径各运行一次

# draft
custom_actions_line_one_uri = 一个地址：命令为每个地址各运行一次

# draft
custom_actions_line_percent = 百分号

# draft
custom_actions_line_quoted = 一个参数，空格也包含在内；引号内，\ 让 "、`、$ 和 \ 保持原样

# draft
custom_actions_line_reference = 命令

# draft
custom_actions_line_shell = 命令不经任何 shell 解析：引号之外不接受 | > < ; & $ * ? ~ # ( ) 和 `。要运行 shell，请写 sh -c "…" sh %F。

# draft
custom_actions_line_single = 一个参数，每个字符都保持原样

# draft
custom_actions_line_writing = 写法

# draft
custom_actions_list = 列出自定义动作

# draft
custom_actions_list_description = 可以运行的自定义动作，按其顺序排列，先是您的，然后是其他文件管理器保存的：每个动作的 `id`、`label`、命令 `line`、适用对象 `applies`（files、folders、both、here）、`count`（any、one、several）、`types`、运行方式 `runs`（background、operation、terminal、output）、结束后其终端的处理方式 `ends`（close、keep）、菜单分组 `group`、`submenu`（您自己的名称，或 `@` 加菜单已有子菜单的 ID：`@open_with`）、其图标 `icon` 及其子菜单的图标 `submenu_icon`（均为 Skwir 自带图标的名称，如 `archive`，或 `theme:` 加桌面图标主题中的名称）以及是否启用 `enabled`

# draft
custom_actions_names_no_files = 该命令未指定任何文件：添加 %F 传入全部文件，或添加 %f 为每个文件各运行一次

# draft
custom_actions_needs_id = 每个动作都需要一个 ID：用 id = "…" 为其指定一个

# draft
custom_actions_needs_label = 每个动作都需要一个名称

# draft
custom_actions_no_manager = { $manager }不是 Skwir 会读取其动作的文件管理器：dolphin、nemo、thunar、nautilus 或 file-manager-actions

# draft
custom_actions_no_such = 没有 ID 为{ $id }的自定义动作：它可能已被删除

# draft
custom_actions_not_a_type = { $word }不是任何类型：请写种类（image）、类型（image/png、image/*）或扩展名（.png）

# draft
custom_actions_off = { $action }已停用

# draft
custom_actions_off_data = 不读取其动作的文件管理器：dolphin、nemo、thunar、nautilus、file-manager-actions（即 PCManFM-Qt 和 Caja 的动作）

# draft
custom_actions_output_too_much = 其各次运行共输出超过 { $size }，内容过多，无法复制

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
custom_actions_runs_failed = { $count } 次运行中有 { $failed } 次失败：{ $error }

# draft
custom_actions_runs_operation = 作为操作

# draft
custom_actions_runs_output = 复制其输出

# draft
custom_actions_runs_terminal = 在终端中

# draft
custom_actions_says_all = 运行{ $program }一次，传入所有所选项目。

# draft
custom_actions_says_alone = 在所显示的文件夹中运行{ $program }。

# draft
custom_actions_says_each = 为每个所选项目各运行一次{ $program }。

# draft
custom_actions_says_folder = 运行{ $program }，传入所显示的文件夹。

# draft
custom_actions_setting = 您的动作

# draft
custom_actions_setting_description = 对所选内容运行的程序，可从其菜单、命令面板或快捷键运行。

# draft
custom_actions_setting_description_more = 命令由程序及其参数组成，不经任何 shell 解析：%F 将所有所选路径交给它，%f 为每个路径各运行一次，%u 和 %U 以地址形式给出路径，%% 表示百分号。要运行 shell，请写 sh -c "…" sh %F。

# draft
custom_actions_stopped = { $action }已被停止

# draft
custom_actions_terminal_once = 在终端中，动作会一次性获得所有文件：请使用 %F 或 %U

# draft
custom_actions_twice = 同一菜单中有两个动作都叫{ $action }：请为其中一个改名

# draft
custom_actions_twice_in_palette = 有两个动作都叫{ $action }，且都不在你的子菜单中：命令面板会把它们显示得一样，请为其中一个改名

# draft
custom_actions_types_any = 任意图片类型：只写 / 之前的部分

# draft
custom_actions_types_extension = 名称的最后一个扩展名，无论其类型为何

# draft
custom_actions_types_kinds = 种类

# draft
custom_actions_types_known = 桌面已知的类型

# draft
custom_actions_types_note = 以逗号分隔，满足其中任意一个即可；每个所选文件都须属于其中之一。

# draft
custom_actions_types_one = 一个类型及其涵盖的类型（text/plain 涵盖代码）

# draft
custom_actions_types_reference = 类型

# draft
custom_actions_types_types = 类型和扩展名

# draft
custom_actions_working_many = 对 { $count } 个项目运行{ $action }

# draft
custom_actions_working_one = 对{ $name }运行{ $action }

# draft
custom_actions_wrong = { $action }：{ $error }

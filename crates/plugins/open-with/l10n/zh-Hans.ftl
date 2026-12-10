# Simplified Chinese catalog of skwir-plugin-open-with, drafted by a model from en.ftl (ADR-139): every message is a draft until reviewed.

# draft
open_with_already_opens = { $app } 已是{ $kind ->
        [folder] 文件夹
        [unnamed] 此类文件
       *[file] { $description } 文件
    }的默认打开方式

# draft
open_with_always_use = 始终用于打开{ $kind ->
        [folder] 文件夹
        [unnamed] 此类文件
       *[file] { $description } 文件
    }

# draft
open_with_cancelled = 已取消打开

# draft
open_with_change = 更改…

# draft
open_with_choices = 列出可打开所选项目的应用

# draft
open_with_choices_description = 列出可打开所选项目（或使用 `here` 时窗格所在的文件夹）的应用，推荐的在前，每个附带打开它们的 `open_with` 调用；使用 `defaults` 时，每个附带将其设为该类型默认应用的 `open_with.set_default`

# draft
open_with_chooser = 打开方式

# draft
open_with_chooser_title = { $count ->
        [1] 选择打开{ $name }的应用
       *[other] 选择打开 { $count } 个项目的应用
    }

# draft
open_with_default = 默认

# draft
open_with_default_generic = 默认 · { $generic }

# draft
open_with_does_not_exist = { $path } 不存在

# draft
open_with_edit_associations = 改写某个类型的默认应用条目

# draft
open_with_edit_associations_description = 设置某个 MIME 类型在一个 mimeapps.list 中的条目（默认、已添加和已移除的关联）；默认应用的撤销和重做即执行此命令

# draft
open_with_file_manager = 默认文件管理器

# draft
open_with_file_manager_another = 另一个程序

# draft
open_with_file_manager_description = 由哪个应用为所有程序打开文件夹：与在文件夹上通过“打开方式”的“始终使用”所做的选择相同，也与桌面自身的设置相同。

# draft
open_with_file_manager_description_more = 选择 Skwir 后，其他程序的“在文件夹中显示”会在 Skwir 中打开该文件夹并选中其中的文件，即使 Skwir 未在运行。

# draft
open_with_file_manager_held = { $program } 在退出前仍会显示其他程序要在文件夹中显示的文件

# draft
open_with_file_manager_list = 默认文件管理器

# draft
open_with_file_manager_list_description = 为所有程序打开文件夹的应用，如设置中所列：可供选择的、能打开文件夹的应用，每个都附有使其成为默认的 `open_with.set_default`，以及 Skwir 是否显示其他程序要在文件夹中显示的文件。从内存中回答

# draft
open_with_file_manager_not_installed = 此处无法选择 Skwir：其桌面条目未安装

# draft
open_with_file_manager_offer = 选择后，Skwir 还会显示其他程序要在文件夹中显示的文件

# draft
open_with_file_manager_reading = 正在读取能打开文件夹的应用…

# draft
open_with_file_manager_shows = Skwir 还会显示其他程序要在文件夹中显示的文件

# draft
open_with_file_manager_unchosen = 未选择

# draft
open_with_file_manager_unchosen_opens = 未选择（{ $app }）

# draft
open_with_is_a_program = { $name }是一个程序

# draft
open_with_is_a_program_not_runnable = { $name }是一个程序，但它的文件未标记为你可以运行的程序

# draft
open_with_menu = 在菜单中显示默认应用

# draft
open_with_menu_description = 所选项目或给定文件（预览的：`entries`，按窗格所列）的菜单中的“打开”，显示它们共同的默认应用，并在“打开方式”子菜单中列出可打开其类型的其他应用；类型或应用尚未知时不返回任何条目。从内存中作答

# draft
open_with_no_application = 无应用

# draft
open_with_no_applications = 未找到应用

# draft
open_with_no_location = 窗格中没有位置

# draft
open_with_no_such_pane = 没有这个窗格

# draft
open_with_none_opens = 没有应用可打开{ $kind ->
        [folder] 文件夹
        [unnamed] 此类文件
       *[file] { $description } 文件
    }

# draft
open_with_not_a_file = { $name }不是普通文件：Skwir 不会打开它

# draft
open_with_not_a_program = { $name }不是你可以运行的程序

# draft
open_with_not_changed = 未更改默认应用：{ $error }

# draft
open_with_not_installed = 未安装应用{ $id }

# draft
open_with_not_your_list = { $path } 不是您的默认应用列表之一

# draft
open_with_nothing_to_open = 没有要打开的项目

# draft
open_with_now = 当前

# draft
open_with_now_opens = 现在用 { $app } 打开{ $kind ->
        [folder] 文件夹
        [unnamed] 此类文件
       *[file] { $description } 文件
    }

# draft
open_with_one_package = 请只选择一个包以显示其内容

# draft
open_with_one_program = 请选择一个要运行的程序

# draft
open_with_one_type_at_a_time = 一次只能为一种文件类型选择默认应用

# draft
open_with_open = 打开

# draft
open_with_open_description = 进入所选目录，或用所选文件类型的默认应用（由桌面环境的列表选定，即右键菜单中显示的那个）打开所选文件

# draft
open_with_open_files_with = 选择打开{ $kind ->
        [folder] 文件夹
        [unnamed] 此类文件
       *[file] { $description } 文件
    }的应用

# draft
open_with_open_in_button = 用 { $app } 打开

# draft
open_with_open_terminal = 在此处打开终端

# draft
open_with_open_terminal_description = 在所选文件夹中打开终端；没有所选文件夹时，在显示的文件夹中打开；在搜索中时，在所选项目所在的文件夹中打开

# draft
open_with_open_terminal_menu = 在此处打开终端

# draft
open_with_open_with = 按桌面 ID 用应用打开

# draft
open_with_open_with_app = 用 { $app } 打开

# draft
open_with_open_with_description = 用桌面文件 ID 为 `app` 的应用打开所选项目（或使用 `here` 时窗格所在的文件夹）

# draft
open_with_opens_with = 打开方式

# draft
open_with_other_application = 其他应用…

# draft
open_with_other_applications = 其他应用

# draft
open_with_plugin_description = 用默认应用或您选择的应用打开文件，以及在此处打开终端

# draft
open_with_plugin_title = 打开方式

# draft
open_with_programs = 打开程序

# draft
open_with_programs_ask = 每次询问

# draft
open_with_programs_description = 双击或按 Enter 对你可以运行的程序（编译好的程序、脚本、AppImage）所做的事。

# draft
open_with_programs_description_more = 只有单独打开、且按名称和内容都确实是程序的文件才算：标记为可执行的照片，或以文档命名的程序，永远不会运行。打开时，脚本会显示在打开该类文件的应用程序中，而没有应用程序能打开的程序会提供运行它的选项。

# draft
open_with_programs_open = 打开它

# draft
open_with_programs_run = 运行它

# draft
open_with_properties = 在属性中显示默认应用

# draft
open_with_properties_description = 单个文件的属性中的“打开方式”一行：其类型的打开应用，以及更改它的方法

# draft
open_with_recommended = 推荐

# draft
open_with_related = 相关

# draft
open_with_run = 运行

# draft
open_with_run_button = 运行

# draft
open_with_run_description = 在其所在文件夹中于后台运行所选的唯一程序（用户可以运行、且名称表明它是程序、脚本或 AppImage，或名称未说明类型的文件），或 `path` 指定的程序（同上）：它输出的内容不会保留

# draft
open_with_run_ended = { $name } 运行失败：{ $why }

# draft
open_with_run_failed = 无法运行 { $name }：{ $error }

# draft
open_with_run_in_terminal = 在终端中运行

# draft
open_with_run_in_terminal_button = 在终端中运行

# draft
open_with_run_in_terminal_description = 像“运行”一样运行所选的唯一程序或 `path` 指定的程序，但在其所在文件夹的终端中运行；程序结束后，终端仍停留在用户的 shell 中

# draft
open_with_run_in_terminal_menu = 在终端中运行

# draft
open_with_run_menu = 运行

# draft
open_with_run_program = 运行{ $name }？

# draft
open_with_search_applications = 搜索应用

# draft
open_with_section_opening = 打开文件

# draft
open_with_set_default = 设置某个类型的默认应用

# draft
open_with_set_default_description = 在用户的 mimeapps.list 中，将桌面文件 ID 为 `app` 的应用设为 MIME 类型 `mime` 的默认应用；通知中提供撤销。在 Windows 上，系统不允许任何程序选择默认应用，会为 `entries` 中指定的文件显示其自带的“打开方式”对话框，由用户选择

# draft
open_with_show_package_contents = 显示包内容

# draft
open_with_show_package_contents_description = 以文件夹的形式显示所选包（macOS 显示为单个文件的文件夹：应用、.rtfd 文稿）包含的内容，而不是打开它

# draft
open_with_windows_names_a_file = 在 Windows 上，默认应用在其“打开方式”对话框中针对某个文件选择：请指定一个文件（entries）

# draft
open_with_windows_others_left = { $count ->
        [1] 另一个文件未打开：Windows 不会告知选择了哪个应用
       *[other] 另外 { $count } 个文件未打开：Windows 不会告知选择了哪个应用
    }

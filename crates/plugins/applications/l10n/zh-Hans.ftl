# Simplified Chinese catalog of skwir-plugin-applications, drafted by a model from en.ftl (ADR-139): every message is a draft until reviewed.

# draft
applications_another_at_work = 未作任何更改：另一个程序安装或移除软件包已超过一分钟。请在其完成后重试

# draft
applications_archive_device = { $name }包含{ $file }，它是设备或管道：应用都不需要它

# draft
applications_archive_encrypted = { $name }已加密：请先解压，再安装其中的内容

# draft
applications_archive_no_program = { $name }中没有应用

# draft
applications_archive_too_large = { $name }的内容超过 { $size }，超出了一个应用应有的大小

# draft
applications_archive_too_many = { $name }中的文件数量超出了一个应用应有的数量

# draft
applications_archive_unsafe = 解压{ $name }不安全：{ $file }会超出其文件夹

# draft
applications_cannot_install = { $manager } 无法安装{ $name }：{ $why }

# draft
applications_cannot_uninstall = { $manager } 无法卸载{ $name }：{ $why }

# draft
applications_empty = 没有应用

# draft
applications_empty_detail = 将应用的文件拖放到此处即可安装。在做出任何更改之前，你会先看到它将执行的操作。

# draft
applications_empty_detail_lists = 你安装的应用会列在这里

# draft
applications_file_changed = { $name }在查看之后已更改：请重新安装

# draft
applications_flatpak_gone = { $name }已经卸载

# draft
applications_flatpak_has = { $name } 已安装：由 flatpak 更新

# draft
applications_flatpak_install = 使用 flatpak 从{ $file }安装{ $name }（{ $id }）

# draft
applications_flatpak_installed = 已安装{ $name }

# draft
applications_flatpak_no_id = { $name }不是 Flatpak 应用的名称

# draft
applications_flatpak_remove = 使用 flatpak 卸载{ $name }（{ $id }）

# draft
applications_flatpak_removed = 已卸载{ $name }

# draft
applications_flatpak_there = { $name }此前已安装

# draft
applications_flatpak_unread = { $name }未说明它要安装的内容：可能已损坏

# draft
applications_format_archive = 归档文件

# draft
applications_format_deb = Debian 软件包

# draft
applications_format_pacman = Arch Linux 软件包

# draft
applications_format_rpm = RPM 软件包

# draft
applications_gone = { $name }已不在原处

# draft
applications_in_settings = { $name }需在 Windows 设置的“应用”中卸载

# draft
applications_install = 安装应用

# draft
applications_install_description = 安装所选文件中的应用（计划），适用于 Linux：AppImage、归档文件或 Flatpak 仅为你安装，系统软件包为所有用户安装，需要管理员密码。查看文件时不会运行任何内容

# draft
applications_install_into = 将{ $application }安装到 { $into }

# draft
applications_install_plan = 安装{ $application }

# draft
applications_install_several = 安装 { $count } 个应用

# draft
applications_installed_into = 已安装{ $application }

# draft
applications_installer_silent = { $name }已交给桌面的安装程序，但它尚未回应

# draft
applications_kept_elsewhere = { $name }有文件位于 Skwir 不做更改的位置（{ $path }）：请使用桌面自带的应用安装程序

# draft
applications_kind = 应用

# draft
applications_left = { $name }仍在原处（{ $path }），并继续列为已安装

# draft
applications_list = 将{ $name }列为已安装

# draft
applications_list_all = 列出应用

# draft
applications_list_all_description = 返回此电脑上安装的应用：每个应用的标识符、名称和文件，以及是否可从此处卸载

# draft
applications_listed = 已将{ $name }列为已安装

# draft
applications_menu = 应用的菜单

# draft
applications_menu_description = 所选应用的上下文菜单项，以及包含应用的文件的“安装”。从内存中回答

# draft
applications_menu_file = 在文件夹中显示文件

# draft
applications_menu_install = 安装…

# draft
applications_menu_open = 打开

# draft
applications_needed = 无法卸载{ $name }：{ $packages } 需要它

# draft
applications_no_agent = 未作任何更改：没有正在运行的程序来询问管理员密码。大多数桌面会随会话启动一个；在 Hyprland、Sway 等环境中，请安装一个 polkit 代理（hyprpolkitagent、lxqt-policykit…）并让它随会话启动

# draft
applications_no_application = { $name }不是 Skwir 可以安装的应用

# draft
applications_no_helper = { $name }是系统软件包：要从此处安装它，Skwir 本身也必须由你的发行版软件包安装，并带有其软件包助手

# draft
applications_no_memory = 内存不足，无法安装{ $name }：它位于加密驱动器上，因此不会在磁盘上为它创建副本

# draft
applications_no_room = 系统磁盘空间不足，无法安装{ $name }

# draft
applications_not_a_package = { $name }不是软件包名称

# draft
applications_not_a_program = { $name }中的{ $file }不是程序

# draft
applications_not_allowed = 未作任何更改：未输入管理员密码，或密码不正确，或此用户无权这样做

# draft
applications_not_beside = { $name }无法与 { $packages } 同时安装：{ $manager } 必须先为它移除后者。请先卸载你不再需要的内容。

# draft
applications_not_from_here = 暂时无法从此处卸载{ $name }：它随系统而来，或是手动放置的

# draft
applications_not_yet = 暂时无法在 { $system } 上从此处安装{ $name }：请改为直接打开该文件

# draft
applications_note_adds = 在你的应用中，它将显示为：{ $names }。

# draft
applications_note_arch = { $name }是为 { $arch } 处理器构建的，而此电脑的处理器是 { $here }：它很可能无法启动。

# draft
applications_note_brings = { $manager } 还会下载并安装或更新{ $packages }。撤销不会移除它们。

# draft
applications_note_brings_unknown = { $manager } 可能还会下载并安装或更新它所需的内容。它没有说明是什么，也没有说明能否安装：如果不能，则不会作任何更改。撤销不会移除随它而来的内容。

# draft
applications_note_brought = 软件包 { $package } 还带来了{ $names }，它们会一并卸载。

# draft
applications_note_brought_unknown = 软件包 { $package } 带来的一切都会随它移除，如果其中还有其他应用，也包括在内。

# draft
applications_note_download = 该文件只说明应用所在的位置：flatpak 会从 { $host } 下载它。

# draft
applications_note_download_rest = 它还需要的内容及其更新，由 flatpak 从 { $host } 下载。

# draft
applications_note_files = { $format }，安装后占用 { $size }。仅你可以使用，无需密码。撤销即可将其移除。

# draft
applications_note_flatpak = 只有您能使用它，也不需要密码。Skwir 不知道它会打开哪些文件和链接，也不知道它可以使用您电脑上的什么：这由它的作者决定。

# draft
applications_note_flatpak_undo = 撤销会卸载此应用程序。flatpak 为运行它而安装的内容会保留。

# draft
applications_note_flatpak_unsigned = 该文件没有提供用于验证下载内容的密钥：仅在您信任这些网站时才继续。

# draft
applications_note_flatpak_update = 它已经安装：文件中的内容会取代它，撤销无法恢复原来的应用。

# draft
applications_note_from = 它来自 { $file }。

# draft
applications_note_from_archive = 它来自 { $file }，并启动其中的 { $program }。

# draft
applications_note_given = 此计划由脚本或代理编写。应用启动后以你的权限运行：仅在你了解其内容时才继续。

# draft
applications_note_leaves = 该文件位于加密驱动器上：安装后，应用程序将位于其外，不再受其保护。

# draft
applications_note_opens = 它声明可以打开 { $kinds }：在你未选择其他应用时，这些类型的文件和链接会用它打开。

# draft
applications_note_package = 系统会要求输入管理员密码。软件包自带的脚本以管理员身份运行。

# draft
applications_note_package_again = 此版本已安装：将从此文件重新安装。撤销无法恢复现有的文件。

# draft
applications_note_package_older = 它比已安装的{ $before }更旧，并会取代它。撤销无法恢复原来的版本。

# draft
applications_note_package_remove = 系统会要求输入管理员密码。撤销无法恢复它。

# draft
applications_note_package_update = 它会取代{ $before }，撤销无法恢复原来的版本。

# draft
applications_note_removes = { $manager } 会为它移除{ $packages }，撤销无法恢复。

# draft
applications_note_signed = 此软件包由此电脑信任的制作者签名。

# draft
applications_note_stranger = 此软件包由此电脑不认识的人签名：这里无法得知是谁制作的。仅在你信任其来源时才继续。

# draft
applications_note_takes_over = 这将取代名称不同的{ $old }：仅当{ $new }是{ $old }的新名称时才继续。

# draft
applications_note_uninstall = 它保存在你的主文件夹中的内容（它的设置和你的文档）会保留。

# draft
applications_note_unread = 它还会添加无法读取的应用：不清楚它们的名称以及会打开什么。

# draft
applications_note_unsigned = 此软件包未签名：这里无法得知是谁制作的，也无法得知它之后是否被改动。仅在你信任其来源时才继续。

# draft
applications_note_update = { $format }，安装后占用 { $size }。仅你可以使用，无需密码。被替换的版本会移到回收站。

# draft
applications_open = 打开应用

# draft
applications_open_description = 启动“应用”位置中所选的应用，或指定的应用

# draft
applications_other_manager = 无法从此处安装{ $name }（{ $format }）：此系统的软件包是另一种类型，或其软件包管理器尚不受 Skwir 支持

# draft
applications_other_system = { $name }适用于 { $system }：无法在 { $here } 上安装

# draft
applications_others = 另外 { $count } 个

# draft
applications_package_install_from = 使用 { $manager } 从{ $file }为所有用户安装{ $application }

# draft
applications_package_installed = 已安装{ $application }

# draft
applications_package_not_there = { $name }已经卸载

# draft
applications_package_there = { $application }此前已安装

# draft
applications_package_unclear = { $name }没有清楚说明它要安装的内容：可能已损坏，或意在误导

# draft
applications_package_uninstall = 使用 { $manager } 为所有用户卸载{ $name }（软件包 { $package }）

# draft
applications_package_uninstalled = 已卸载{ $name }

# draft
applications_plugin_description = 列出此电脑上的应用：可打开或卸载应用；在 Linux 上还可将 AppImage、归档文件、Flatpak 或软件包拖放到那里，在看过将执行的操作后安装

# draft
applications_plugin_off = 安装应用需要启用“应用”插件

# draft
applications_plugin_title = 应用

# draft
applications_read_only = 无法从此处安装{ $name }（{ $format }）：此系统自身的文件只随系统更新而改变。可以安装该应用的 AppImage 或 Flatpak

# draft
applications_record_changed = 已安装的内容在此期间发生了变化：请重试

# draft
applications_record_held = 另一个程序正在更改已安装应用的列表且迟迟未完成：请重试

# draft
applications_record_unread = 无法读取已安装应用的列表（{ $name }）

# draft
applications_release = { $name } { $version }

# draft
applications_release_shown = { $shown }（{ $name }）{ $version }

# draft
applications_release_shown_unknown = { $shown }（{ $name }）

# draft
applications_release_unknown = { $name }

# draft
applications_requirement = 安装以归档文件形式提供的应用

# draft
applications_requirement_packages = 安装和卸载系统软件包

# draft
applications_says_other = { $name }与此计划所述不符：其中是{ $application }

# draft
applications_show = 转到应用

# draft
applications_show_description = 在窗格中显示此电脑上安装的应用

# draft
applications_system_package = { $name }是面向所有用户安装的系统软件包：暂时无法从此处安装此类软件包

# draft
applications_task_look = 查看{ $name }

# draft
applications_task_look_several = 查看 { $count } 个文件

# draft
applications_task_uninstall = 查看已安装的内容

# draft
applications_title = 应用

# draft
applications_twice = { $name }重复提供：请一次只安装它的一个文件

# draft
applications_uninstall = 卸载应用

# draft
applications_uninstall_description = 卸载“应用”位置中所选的应用，或指定的应用（计划）：仅为你安装的内容移到回收站，或由 Flatpak 移除；系统软件包由其管理器为所有用户移除，需要管理员密码

# draft
applications_uninstall_one = 卸载{ $name }

# draft
applications_uninstall_plan = 卸载{ $name }

# draft
applications_uninstall_several = 卸载 { $count } 个应用

# draft
applications_uninstall_verb = 卸载…

# draft
applications_uninstalled_one = 已卸载{ $name }

# draft
applications_unknown = 未安装此应用

# draft
applications_unlist = 将{ $name }列为不再安装

# draft
applications_unlisted = 已将{ $name }列为不再安装

# draft
applications_update = 在 { $into } 中将{ $before }替换为{ $now }

# draft
applications_updated = 已将{ $before }替换为{ $now }

# draft
applications_work_folder = 用于复制该文件的文件夹

# draft
applications_would_remove = 未安装任何内容：{ $manager } 还会移除{ $packages }，而审阅中没有说明

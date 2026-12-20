# Simplified Chinese catalog of skwir-plugin-skwird, drafted by a model from en.ftl (ADR-139): every message is a draft until reviewed.

# draft
skwird_absent = 未安装 skwird，因此搜索会逐个遍历文件夹。skwird 依据其持续更新的索引，一次即可回答整个磁盘范围内的文件名搜索；请从 { $site } 的下载页面获取。

# draft
skwird_absent_get = 获取 skwird

# draft
skwird_forget_volume = 忘记驱动器的索引

# draft
skwird_forget_volume_description = 让 skwird 不再为某个可移动驱动器（按 skwird 给出的标识指定）编制索引，并删除其索引

# draft
skwird_index = skwird 的索引

# draft
skwird_keep_live = 为搜索实时跟踪

# draft
skwird_keep_live_description = 在 skwird 的索引中实时跟踪某个文件夹，或停止跟踪：指定的文件夹，否则为所选的文件夹

# draft
skwird_keep_live_item = 为搜索实时跟踪

# draft
skwird_keep_live_menu = 菜单中的实时跟踪

# draft
skwird_keep_live_menu_description = 实时跟踪文件夹的菜单项：仅当某次搜索找到了由用户运行的 skwird 引擎后才出现，该引擎会实时跟踪文件夹

# draft
skwird_keep_live_one = 请选择一个要实时跟踪的文件夹

# draft
skwird_keep_volume = 为驱动器的文件名编制索引

# draft
skwird_keep_volume_description = 让 skwird 为某个可移动驱动器（按 skwird 给出的标识指定）上的文件名编制索引，从此每次插入时都会进行

# draft
skwird_kept_add = 添加文件夹…

# draft
skwird_kept_add_command = 实时跟踪文件夹

# draft
skwird_kept_add_command_description = 将某个文件夹添加到 skwird 为搜索实时跟踪的文件夹中

# draft
skwird_kept_added = 由您添加

# draft
skwird_kept_bookmarks = 书签

# draft
skwird_kept_data = 实时跟踪的文件夹：{ $shape }

# draft
skwird_kept_description = 在这些文件夹之下的搜索会立即得到最新的回答；在其他位置，skwird 会先核对，约需半秒。

# draft
skwird_kept_description_more = 您的机密信息不会进入 skwird 的索引；缓存会编入索引，并按“排除项”页面的设置从搜索中排除。

# draft
skwird_kept_failed = { $folder } · 非实时：监视项设置失败

# draft
skwird_kept_follow_command = 跟随实时跟踪文件夹的来源

# draft
skwird_kept_follow_command_description = 随桌面的文件夹（own）或书签的增减实时跟踪它们，或不跟踪

# draft
skwird_kept_limit = { $folder } · 非实时：系统的监视项已被其他程序占用

# draft
skwird_kept_list = 实时跟踪的文件夹

# draft
skwird_kept_list_description = skwird 为搜索实时跟踪的文件夹，与“索引”页面所列相同：每个文件夹的分组、是否已勾选，以及 skwird 对它的说明

# draft
skwird_kept_live = { $folder } · 实时

# draft
skwird_kept_missing = { $folder } · 该处没有文件夹

# draft
skwird_kept_name = 文件夹

# draft
skwird_kept_no_source = { $source }不是实时跟踪文件夹的来源：own 或 bookmarks

# draft
skwird_kept_not = { $folder } · 未实时跟踪

# draft
skwird_kept_not_covered = { $folder } · 该处未编入索引（网络、挂载点、排除项）

# draft
skwird_kept_not_saved = 未能保存实时跟踪的文件夹：{ $error }

# draft
skwird_kept_note_none = 目前没有 skwird 引擎在运行：此列表将在下一次搜索时发送，该搜索会启动一个引擎。

# draft
skwird_kept_note_none_off = 目前没有 skwird 引擎在运行：此列表将在有引擎运行后发送。

# draft
skwird_kept_note_share = 已用监视项：{ $used } / { $size }。监视项不足时，优先保证您添加的文件夹，其次是您的文件夹，然后是书签。

# draft
skwird_kept_note_system = skwird 的系统服务监听每个本地文件夹：每个文件夹都已是实时的。

# draft
skwird_kept_note_user = 监视项不足时，优先保证您添加的文件夹，其次是您的文件夹，然后是书签。

# draft
skwird_kept_own = 您的文件夹

# draft
skwird_kept_pending = { $folder } · 正在转为实时…

# draft
skwird_kept_remove_command = 停止实时跟踪文件夹

# draft
skwird_kept_remove_command_description = 将您添加的某个文件夹从 skwird 实时跟踪的文件夹中移除

# draft
skwird_kept_sending = { $folder } · 正在发送给 skwird

# draft
skwird_kept_share = { $folder } · 非实时：监视项份额已被排在它之前的文件夹用完

# draft
skwird_kept_state = 状态

# draft
skwird_kept_system = { $folder } · 实时，与所有文件夹一样

# draft
skwird_kept_tick_command = 勾选实时跟踪的文件夹

# draft
skwird_kept_tick_command_description = 按勾选状态实时跟踪或不跟踪列表中的某个文件夹

# draft
skwird_kept_title = 实时跟踪

# draft
skwird_kept_waiting = { $folder } · 将在 skwird 运行后实时跟踪

# draft
skwird_kept_within = { $folder } · 实时，位于 { $within } 之内

# draft
skwird_needs = 由其文件名索引回答搜索

# draft
skwird_plugin_description = 在 skwird 记录所有文件名的索引能证明自己为最新之处，由该索引回答搜索，而不必查找每个文件夹

# draft
skwird_plugin_title = skwird 的文件名索引

# draft
skwird_start = 在 skwird 未运行时启动它

# draft
skwird_start_description = 搜索或为驱动器编制索引时，会启动一个 skwird 引擎，它会在最后一个客户端断开一分钟后结束。

# draft
skwird_start_description_more = 首次启动会读取您的整个主文件夹：需要几秒钟，构建期间还会占用内存。关闭时，只会询问已在运行的引擎。

# draft
skwird_volume_answer = 回答是否为驱动器编制索引

# draft
skwird_volume_answer_description = 插入可移动驱动器时只问一次的问题的回答：skwird 是否为其文件名编制索引

# draft
skwird_volume_as_of = 已编入索引，截至 { $when }，正在核对

# draft
skwird_volume_ask_contents = 要为{ $label }编制索引吗？这样搜索能立即找到其中的文件，开启后台编制索引时还能找到文件的内容。索引保存在这台计算机上，绝不写入驱动器。

# draft
skwird_volume_away = 未插入

# draft
skwird_volume_checked = 已编入索引，已于 { $when } 核对

# draft
skwird_volume_encrypted = { $name }上的名称未被索引：它已加密，索引会在其锁定时于此处列出其文件名。

# draft
skwird_volume_forget = 忘记

# draft
skwird_volume_forget_refused = skwird 拒绝删除{ $name }的索引

# draft
skwird_volume_indexed = 已编入索引

# draft
skwird_volume_item = 为其文件名编制索引

# draft
skwird_volume_keep_again = 重新编入索引

# draft
skwird_volume_keep_refused = skwird 拒绝为{ $name }上的文件名编制索引

# draft
skwird_volume_live = 已编入索引，自 { $when } 起实时

# draft
skwird_volume_menu = 在驱动器菜单中提供“为其文件名编制索引”

# draft
skwird_volume_menu_description = 侧边栏中驱动器菜单里为其文件名编制索引或忘记其索引的一项，用于 skwird 上次看到以某个标识挂载的驱动器。根据内存中的信息回答

# draft
skwird_volume_no = 否

# draft
skwird_volume_not_forgotten = 未删除{ $name }的索引：没有能为驱动器编制索引的 skwird 引擎回答。

# draft
skwird_volume_not_kept = 未为{ $name }上的文件名编制索引：没有能为驱动器编制索引的 skwird 引擎回答。

# draft
skwird_volume_not_taken = 未为{ $name }上的文件名编制索引：skwird 没有接收该驱动器。

# draft
skwird_volume_reading = 已编入索引，正在读取

# draft
skwird_volume_released = 已为弹出而释放

# draft
skwird_volume_still_kept = 未删除{ $name }的索引：skwird 仍保留该驱动器。

# draft
skwird_volume_twin = 已拒绝：另一个标识相同的驱动器已编入索引

# draft
skwird_volume_unkept = 未由 skwird 编入索引

# draft
skwird_volume_unknown = 将在 skwird 运行时编入索引

# draft
skwird_volume_yes = 是

# draft
skwird_volumes_description = skwird 为其文件名编制索引的可移动驱动器，每个都按其自身的标识识别；它们的索引保存在这台计算机上，绝不写入驱动器。

# draft
skwird_volumes_description_more = 在 skwird 运行时插入驱动器，Skwir 会询问一次；侧边栏中驱动器的菜单也可为其编制索引或忘记其索引。

# draft
skwird_volumes_list = 已编入索引的驱动器

# draft
skwird_volumes_list_description = skwird 为其文件名编制索引的可移动驱动器，与“索引”页面所列相同：每个驱动器的标识、名称和状态，根据内存中的信息

# draft
skwird_volumes_name = 驱动器

# draft
skwird_volumes_state_description = skwird 插件保存的可移动驱动器信息：已询问过的驱动器，以及已编入索引的驱动器的名称。

# draft
skwird_volumes_title = 已编入索引的驱动器

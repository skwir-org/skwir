# Simplified Chinese catalog of skwir-plugin-encryption, drafted by a model from en.ftl (ADR-139): every message is a draft until reviewed.

# draft
encryption_already_there = { $name }已存在

# draft
encryption_ask_passphrase = 此加密文件的密码短语

# draft
encryption_ask_passphrase_accept = 解密

# draft
encryption_cancelled_decrypt = 已取消：未解密任何内容

# draft
encryption_cancelled_encrypt = 已取消：未加密任何内容

# draft
encryption_column_contents = 内容

# draft
encryption_decrypt_agent = { $count ->
       *[other] 解密后，智能体可以读取这些文件，并将读到的内容发送给其运营方。
    }

# draft
encryption_decrypt_button = 解密

# draft
encryption_decrypt_command = 解密到此处

# draft
encryption_decrypt_command_description = 将所选内容中每个用 age 或 OpenPGP 加密的文件解密到其旁边或 `dest` 中，使用此处的密钥或在窗口中询问的密码短语（计划）。仅在“设置”允许智能体时，智能体才能请求

# draft
encryption_decrypt_here = 解密到此处

# draft
encryption_decrypt_plan = { $count ->
        [1] 解密一个文件
       *[other] 解密 { $count } 个文件
    }

# draft
encryption_decrypt_step = 将{ $file }解密为{ $into }，任何能读取此文件夹的人都能读取它；撤销会将其移到回收站，在那里它仍可读取

# draft
encryption_decrypt_verb = 解密

# draft
encryption_decrypted_step = 已将{ $file }解密为{ $into }

# draft
encryption_detail_format = 格式

# draft
encryption_detail_key_here = 本机有密钥

# draft
encryption_detail_opens = 可用以下方式打开

# draft
encryption_edit_changed_there = 其间另一个程序更改了它

# draft
encryption_edit_command = 编辑内容

# draft
encryption_edit_command_description = 将加密文件解密到内存中的私密文件夹并打开它，每次保存都按打开它的方式重新加密。副本只属于用户，绝不属于智能体；仅在“设置”允许智能体时，智能体才能请求

# draft
encryption_edit_done_command = 结束编辑加密文件

# draft
encryption_edit_done_command_description = 结束编辑加密文件：若有更改则最后加密一次，然后删除其解密副本

# draft
encryption_edit_gone = 其间它已被移动或删除

# draft
encryption_edit_left = 已保留编辑{ $name }时的解密文件：它们未加密

# draft
encryption_edit_left_show = 显示

# draft
encryption_edit_menu = 编辑内容

# draft
encryption_edit_refused = 无法为所有能打开此文件的人重新加密它：请使用“解密到此处”，然后使用“加密”

# draft
encryption_edit_save_command = 重新加密已编辑的文件

# draft
encryption_edit_save_command_description = 立即重新加密正在编辑的加密文件中已更改的内容

# draft
encryption_edit_still_written = 另一个程序仍在写入它

# draft
encryption_edit_task = 加密{ $name }

# draft
encryption_editing = 正在编辑{ $name }：每次保存都会重新加密。关闭它后请选择“完成”。

# draft
encryption_editing_done = 完成

# draft
encryption_encrypt_button = 加密

# draft
encryption_encrypt_command = 加密

# draft
encryption_encrypt_command_description = 用 age 或 GnuPG 为所选内容中的每个文件或给定的条目制作加密副本，放在其旁边或 `dest` 中：使用在窗口中询问的密码短语（`passphrase`）、为用户本人（`me`）或为收件人（`to`）加密（计划）

# draft
encryption_encrypt_failed = { $program } 无法加密它：{ $said }

# draft
encryption_encrypt_menu = 加密

# draft
encryption_encrypt_plan = { $count ->
        [1] 加密一个文件
       *[other] 加密 { $count } 个文件
    }

# draft
encryption_encrypt_step = 将{ $file }加密为{ $into }

# draft
encryption_encrypt_verb = 加密

# draft
encryption_encrypted_step = 已将{ $file }加密为{ $into }

# draft
encryption_for_me = 给我自己

# draft
encryption_forget_password = 忘记保险库的密码

# draft
encryption_forget_password_description = 从密钥环中移除 Skwir 为某个保险库（以其文件夹指明）保存的密码，之前先在窗口中询问用户

# draft
encryption_forget_password_menu = 忘记密码

# draft
encryption_format_age_armored = age，文本形式

# draft
encryption_format_pgp_armored = OpenPGP，文本形式

# draft
encryption_gocryptfs_not_yet = { $system } 上尚不支持打开 gocryptfs 保险库

# draft
encryption_in_a_folder = 文件须位于文件夹中

# draft
encryption_key_here_no = 否

# draft
encryption_key_here_yes = 是

# draft
encryption_lock_all = 锁定所有保险库

# draft
encryption_lock_all_description = 锁定所有已打开的保险库：将其卸载，正被程序使用的保持打开

# draft
encryption_lock_command = 锁定保险库

# draft
encryption_lock_command_description = 锁定以其文件夹指定的已打开保险库：将其卸载，除非有程序正在使用它

# draft
encryption_name_a_vault = 请指定一个保险库：包含 gocryptfs.conf 或 vault.cryptomator 的文件夹，或该文件本身

# draft
encryption_name_one_file = 请只指定一个文件

# draft
encryption_no_age_key = 未设置可打开此文件的 age 密钥：请在“设置”的“隐私”中选择您的身份文件

# draft
encryption_no_batchpass = 此处无法向 age 提供密码短语：未安装 age 1.3 及更高版本附带的 age-plugin-batchpass

# draft
encryption_no_identity_set = 未设置您的 age 密钥：请在“设置”的“隐私”中选择您的身份文件

# draft
encryption_no_password_kept = Skwir 没有为此保险库保存密码

# draft
encryption_no_pgp_key = 您的 OpenPGP 密钥都无法打开此文件

# draft
encryption_no_recipient = 请至少指定一个收件人

# draft
encryption_no_runtime_folder = 没有可用于打开保险库的运行时文件夹

# draft
encryption_no_signature = 此文件旁没有签名

# draft
encryption_no_tool = age 和 GnuPG 均未安装

# draft
encryption_not_a_file = { $name }不是文件

# draft
encryption_not_a_folder = { $path } 不是文件夹

# draft
encryption_not_asked = 未提供密码短语

# draft
encryption_not_encrypted = 此文件并未按其类型所示加密

# draft
encryption_not_encrypted_file = { $name }不是用 age 或 OpenPGP 加密的文件

# draft
encryption_not_placed = 无法将{ $name }放入{ $folder }

# draft
encryption_nothing_decrypted = 在您选择之前不会解密任何内容。

# draft
encryption_nothing_encrypted = 在您选择之前不会加密任何内容。

# draft
encryption_one_lock = 请只指定 `passphrase`、`me` 或 `to` 中的一个

# draft
encryption_only_files = { $name }不是文件：目前只能加密文件

# draft
encryption_opens_age_key = age 密钥（{ $kind }）

# draft
encryption_opens_passphrase = 密码短语

# draft
encryption_opens_pgp_hidden = 文件未指明的密钥

# draft
encryption_opens_pgp_known = { $user } 的密钥，不是您的

# draft
encryption_opens_pgp_unknown = 密钥 { $id }，本机未知

# draft
encryption_opens_pgp_yours = 您的密钥 { $user }

# draft
encryption_opens_ssh = 本机未找到的 SSH 密钥（{ $kind }）

# draft
encryption_opens_ssh_yours = 您的 SSH 密钥 { $file }

# draft
encryption_original_alone = { $name }的加密副本已不存在：未移动任何内容

# draft
encryption_original_changed = { $name }在加密后已更改：未移动任何内容

# draft
encryption_original_readable = { $count ->
       *[other] 原文件仍可读取，移到回收站后在清空前也是如此。
    }

# draft
encryption_originals_unknown = 已无法得知加密了哪些文件：请自行将原文件移到回收站

# draft
encryption_passphrase_again = 再次输入相同的密码短语以确认

# draft
encryption_passphrase_differed = 两次输入的密码短语不一致：请为{ $name }设置密码短语

# draft
encryption_passphrase_new = 为{ $name }设置密码短语

# draft
encryption_passphrase_new_empty = 为{ $name }设置密码短语：不能为空

# draft
encryption_passphrase_next = 下一步

# draft
encryption_passphrase_of = { $name }的密码短语

# draft
encryption_passphrase_unasked = 密码短语只能在 Skwir 的窗口中输入

# draft
encryption_password_forgotten = 已忘记保险库的密码

# draft
encryption_password_not_forgotten = 未能忘记保险库的密码：{ $error }

# draft
encryption_plugin_description = 用 age 或 GnuPG 加密的文件：无需密钥即可得知的信息，以及打开时的内容

# draft
encryption_plugin_title = 加密

# draft
encryption_refused = 本机的密钥和输入的密码短语都无法打开此文件

# draft
encryption_remembered_setting = 密码保存在密钥环中的保险库，以其位置的哈希值表示

# draft
encryption_requires_age = 打开和创建用 age 加密的文件

# draft
encryption_requires_gpg = 打开和创建用 GnuPG 加密的文件，并验证签名

# draft
encryption_save_again = 重试

# draft
encryption_save_failed = { $name }未能重新加密：{ $error }。您的更改已保留。

# draft
encryption_setting_age_identity = 您的 age 密钥文件

# draft
encryption_setting_age_identity_description = 保存您的 age 密钥的文件，即 age-keygen 写出的文件：为您加密的文件用它打开。

# draft
encryption_setting_age_identity_description_more = 为您的 SSH 密钥加密的文件无需它也能用这些密钥打开。

# draft
encryption_setting_agents = 允许智能体请求解密文件

# draft
encryption_setting_agents_description = 每个请求都由您允许，密码短语也由您自己输入。

# draft
encryption_setting_agents_description_more = 文件解密到文件夹后，智能体可以读取它，读到的内容可能会发送给其运营方。它永远看不到密码短语，也看不到您正在编辑的文件副本。

# draft
encryption_setting_tool = 用于加密文件的程序

# draft
encryption_setting_tool_description = 两者都已安装时“加密”使用的程序；只安装了一个时，使用那一个。

# draft
encryption_signature_bad = 来自 { $user } 的签名无效：文件在签名后已更改，或该签名属于另一个文件

# draft
encryption_signature_check = 验证

# draft
encryption_signature_checking = 正在验证…

# draft
encryption_signature_command = 属性中的签名

# draft
encryption_signature_command_description = 属性中的一行，用于旁边带有 OpenPGP 签名（.sig、.asc）的文件或该签名本身：签名是否有效，以及签名者是谁

# draft
encryption_signature_good = 来自 { $user } 的有效签名

# draft
encryption_signature_heading = 签名

# draft
encryption_signature_label = OpenPGP

# draft
encryption_signature_missing_key = 由密钥 { $id } 签名，但本机没有该密钥：无法验证

# draft
encryption_signature_old_key = 来自 { $user } 的有效签名，但其密钥已过期或已被吊销

# draft
encryption_signature_uncertified = 来自 { $user } 的有效签名，但您尚未认证该密钥

# draft
encryption_signature_unchecked = 已签名，尚未验证

# draft
encryption_signature_unreadable = 没有 GnuPG 能读取的签名

# draft
encryption_title_age = 用 age 加密

# draft
encryption_title_pgp = 用 OpenPGP 加密

# draft
encryption_tool_failed = { $program } 无法解密它：{ $said }

# draft
encryption_trash_originals = 将已加密文件的原文件移到回收站

# draft
encryption_trash_originals_button = { $count ->
       *[other] 将原文件移到回收站
    }

# draft
encryption_trash_originals_description = 将一次“加密”所加密的文件移到回收站，前提是它们仍与读取时相同且加密副本仍在：其通知上的按钮（计划）

# draft
encryption_unlock_command = 解锁保险库

# draft
encryption_unlock_command_description = 打开 gocryptfs 保险库（在窗口中询问其密码）并显示它；Cryptomator 保险库交给 Cryptomator 处理。只有用户可以解锁

# draft
encryption_unlock_vault = 解锁保险库

# draft
encryption_vault_failed = gocryptfs 无法打开{ $name }：{ $said }

# draft
encryption_vault_in_use = 保险库保持打开：有程序正在使用它（{ $said }）

# draft
encryption_vault_keeping = 记住后，只要您的密钥环处于打开状态，此保险库就会直接打开而不再询问，对您和您会话中的任何程序都是如此。

# draft
encryption_vault_keyring_label = Skwir：{ $name }（保险库）

# draft
encryption_vault_not_remembered = 未能记住保险库的密码：{ $error }

# draft
encryption_vault_password = 保险库{ $name }的密码

# draft
encryption_vault_password_wrong = 保险库{ $name }的密码错误：请重试

# draft
encryption_vault_unasked = 保险库的密码只能在 Skwir 的窗口中输入

# draft
encryption_vault_unlock_button = 解锁

# draft
encryption_vault_wrong_again = 保险库{ $name }仍处于锁定状态：密码已连续五次错误

# draft
encryption_verify = 验证签名

# draft
encryption_verify_description = 用本机的密钥验证文件旁的 OpenPGP 签名：在调用处作答；从窗口调用时，完成后显示在属性中。不会获取任何密钥

# draft
encryption_went_missing = { $name }不见了

# draft
encryption_with_passphrase = 使用密码短语…

# draft
encryption_wrong_passphrase = 密码短语错误：请重试

# draft
encryption_remembered_group = 保险库

# draft
encryption_vault_menu = 保险库的菜单

# draft
encryption_vault_menu_description = 所选保险库文件的上下文菜单项：在 Skwir 保存了其密码时显示“忘记密码”。凭内存作答

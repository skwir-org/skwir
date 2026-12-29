# Simplified Chinese catalog of skwir-plugin-convert, drafted by a model from en.ftl (ADR-139): every message is a draft until reviewed.

# draft
convert_already = { $name }已是 { $format } 文件

# draft
convert_already_there = { $name }已存在

# draft
convert_cancelled = 转换已取消

# draft
convert_clash_cancelled = 已取消：未转换任何文件

# draft
convert_closing = Skwir 正在关闭

# draft
convert_dialog_accept = 转换

# draft
convert_dialog_intro = { $count ->
        [1] 将在文件旁制作一个副本；原文件保持不变。JPEG 不保存透明度（透明部分填为白色），动画也只保留第一帧。
       *[other] 将在每个文件旁制作一个副本；原文件保持不变。JPEG 不保存透明度（透明部分填为白色），动画也只保留第一帧。
    }

# draft
convert_dialog_title = { $count ->
        [1] 将{ $name }转换为 JPEG
       *[other] 将 { $count } 个文件转换为 JPEG
    }

# draft
convert_in_place_only = { $name }只接受原地写入的副本：无法在此制作转换后的副本

# draft
convert_loss_note = { $name }：{ $said }

# draft
convert_made = 已制作{ $copy }，即{ $file }的 { $format } 版本

# draft
convert_made_already = { $copy }已是{ $file }的 { $format } 版本

# draft
convert_make = 制作{ $copy }，即{ $file }的 { $format } 版本

# draft
convert_make_verb = 转换

# draft
convert_no_folder = 该文件不在任何文件夹中

# draft
convert_no_magick = 安装 ImageMagick 以转换{ $name }

# draft
convert_not_a_folder = { $name }不是文件夹

# draft
convert_not_a_picture = { $name }不是 Skwir 可转换的图片

# draft
convert_not_placed = 无法将{ $name }放入{ $folder }

# draft
convert_nothing = 没有可转换的内容

# draft
convert_nothing_made = 在你选择之前不会转换任何内容。

# draft
convert_plan = { $count ->
        [1] 将{ $name }转换为 { $format }
       *[other] 将 { $count } 个文件转换为 { $format }
    }

# draft
convert_plugin_description = 在图片旁制作其另一格式的副本：PNG、JPEG、WebP、TIFF、BMP 或 PDF

# draft
convert_plugin_off = 转换需要启用“转换为”插件

# draft
convert_plugin_title = 转换为

# draft
convert_quality = 质量

# draft
convert_quality_best = 最佳

# draft
convert_quality_best_detail = 几乎与原图无异；文件最大

# draft
convert_quality_high = 高

# draft
convert_quality_high_detail = 相机所用的质量

# draft
convert_quality_medium = 中

# draft
convert_quality_medium_detail = 更小，适合网页和消息

# draft
convert_quality_range = JPEG 的 `quality` 为 1 到 100

# draft
convert_requirement = 转换文件

# draft
convert_section = 转换的副本

# draft
convert_setting_location = 略去照片的拍摄位置

# draft
convert_setting_location_description = 图片的另一格式副本保留日期和相机信息，但不含位置。

# draft
convert_to = 转换为某种格式

# draft
convert_to_ask = 转换为…

# draft
convert_to_ask_description = 在每张图片旁制作其另一格式的副本，与 `convert.to` 相同，JPEG 会先询问质量

# draft
convert_to_description = 在每张图片（PNG、JPEG、GIF、WebP、BMP、TIFF、ICO、TGA、Netpbm、QOI、SVG）旁或 `dest` 中制作其 `to` 格式（png、jpeg、webp、tiff、bmp、pdf）的副本，以该格式的扩展名命名；`quality` 为 JPEG 质量，1 到 100；`location` 为 false 时略去拍摄位置（未给出时依设置而定）。格式无法保留的内容会被说明（计划）

# draft
convert_went_missing = { $name }在制作时消失了

# draft
convert_work_folder = 用于制作副本的文件夹

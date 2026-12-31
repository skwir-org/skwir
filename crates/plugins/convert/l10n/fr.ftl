# French catalog of skwir-plugin-convert, drafted by a model from en.ftl (ADR-139, step G): every message is a draft until reviewed.

# draft
convert_already = { $name } est déjà un fichier { $format }

# draft
convert_already_there = { $name } existe déjà

# draft
convert_cancelled = La conversion a été annulée

# draft
convert_clash_cancelled = Annulé : rien n’a été converti

# draft
convert_closing = Skwir se ferme

# draft
convert_dialog_accept = Convertir

# draft
convert_dialog_intro = { $count ->
        [1] Une copie est faite à côté ; le fichier reste tel quel. Le JPEG ne garde pas la transparence, mise sur fond blanc, ni que la première image d’une animation.
       *[other] Une copie est faite à côté de chaque fichier ; les fichiers restent tels quels. Le JPEG ne garde pas la transparence, mise sur fond blanc, ni que la première image d’une animation.
    }

# draft
convert_dialog_title = { $count ->
        [1] Convertir { $name } en JPEG
       *[other] Convertir { $count } fichiers en JPEG
    }

# draft
convert_in_place_only = { $name } n’accepte que des copies écrites sur place : aucune copie convertie n’y est faite

# draft
convert_install_program = Installez { $program } pour convertir { $name }

# draft
convert_loss_note = { $name } : { $said }

# draft
convert_made = { $copy } faite, { $file } en { $format }

# draft
convert_made_already = { $copy } était déjà { $file } en { $format }

# draft
convert_make = faire { $copy }, { $file } en { $format }

# draft
convert_make_verb = Convertir

# draft
convert_no_folder = Le fichier n’est dans aucun dossier

# draft
convert_not_a_folder = { $name } n’est pas un dossier

# draft
convert_not_converted = Skwir ne convertit pas { $name }

# draft
convert_not_placed = { $name } n’a pas pu être placé dans { $folder }

# draft
convert_not_to = { $name } ne peut pas être converti en { $format }

# draft
convert_nothing = Rien à convertir

# draft
convert_nothing_made = Rien n’est converti tant que vous n’avez pas choisi.

# draft
convert_plan = { $count ->
        [1] convertir { $name } en { $format }
       *[other] convertir { $count } fichiers en { $format }
    }

# draft
convert_plugin_description = Faire une copie d’un fichier dans un autre format à côté de lui : images, documents, livres, sons et films

# draft
convert_plugin_off = La conversion nécessite le module Convertir en activé

# draft
convert_plugin_title = Convertir en

# draft
convert_quality = Qualité

# draft
convert_quality_best = Maximale

# draft
convert_quality_best_detail = À peine discernable de l’original ; le fichier le plus lourd

# draft
convert_quality_high = Haute

# draft
convert_quality_high_detail = Ce qu’écrit un appareil photo

# draft
convert_quality_medium = Moyenne

# draft
convert_quality_medium_detail = Plus léger, pour le web et les messages

# draft
convert_quality_range = La `quality` d’un JPEG va de 1 à 100

# draft
convert_requirement = Conversion de fichiers

# draft
convert_section = Copies converties

# draft
convert_setting_location = Omettre où les photos et les films ont été pris

# draft
convert_setting_location_description = Une copie dans un autre format garde sa date et son appareil, sans sa position.

# draft
convert_to = Convertir dans un format

# draft
convert_to_ask = Convertir en…

# draft
convert_to_ask_description = Faire une copie de chaque fichier dans un autre format à côté de lui, comme le fait `convert.to`, en demandant d’abord la qualité d’un JPEG

# draft
convert_to_description = Faire une copie de chaque fichier dans le format `to` (png, jpeg, webp, tiff, bmp, pdf, avif, heic, jxl, docx, odt, xlsx, ods, pptx, odp, html, markdown, epub, azw3, mp3, opus, flac, wav, m4a, mp4, webm) à côté de lui, ou dans `dest`, nommée avec l’extension du format, par ce qui est installé : une image par Skwir (et ce que lit ImageMagick) vers le format d’une image ou un PDF, AVIF, HEIC et JPEG XL là où ImageMagick ou le système les écrivent ; un document bureautique par LibreOffice vers un PDF ou les formats de sa famille ; du balisage et un document de traitement de texte par Pandoc vers DOCX, ODT, HTML, Markdown ou EPUB ; un livre par calibre vers EPUB, AZW3, PDF ou DOCX ; le son et les films par ffmpeg, un film vers MP4 ou WebM et l’un comme l’autre vers un format de son ; les pages d’un PDF ou d’un DjVu, par Poppler ou DjVuLibre, vers un dossier d’images, une par page. `quality` celle d’une image avec perte (JPEG, AVIF, HEIC, JPEG XL), de 1 à 100 ; `location` à false omet où une image, un film ou un son a été pris (le réglage décide sinon). Ce que le format ne peut garder est signalé (plan)

# draft
convert_went_missing = { $name } a disparu pendant sa création

# draft
convert_work_folder = Un dossier où faire la copie

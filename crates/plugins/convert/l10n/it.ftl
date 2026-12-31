# Italian catalog of skwir-plugin-convert, drafted by a model from en.ftl (ADR-139, docs/glossary-it.md): every message is a draft until reviewed.

# draft
convert_already = { $name } è già un file { $format }

# draft
convert_already_there = { $name } esiste già

# draft
convert_cancelled = La conversione è stata annullata

# draft
convert_clash_cancelled = Annullato: non è stato convertito nulla

# draft
convert_closing = Skwir si sta chiudendo

# draft
convert_dialog_accept = Converti

# draft
convert_dialog_intro = { $count ->
        [1] Accanto viene creata una copia; il file resta com’è. Il JPEG non conserva la trasparenza, messa su sfondo bianco, e di un’animazione solo il primo fotogramma.
       *[other] Accanto a ogni file viene creata una copia; i file restano come sono. Il JPEG non conserva la trasparenza, messa su sfondo bianco, e di un’animazione solo il primo fotogramma.
    }

# draft
convert_dialog_title = { $count ->
        [1] Converti { $name } in JPEG
       *[other] Converti { $count } file in JPEG
    }

# draft
convert_in_place_only = { $name } accetta solo copie scritte sul posto: lì non viene creata alcuna copia convertita

# draft
convert_install_program = Installa { $program } per convertire { $name }

# draft
convert_loss_note = { $name }: { $said }

# draft
convert_made = creato { $copy }, { $file } in { $format }

# draft
convert_made_already = { $copy } era già { $file } in { $format }

# draft
convert_make = crea { $copy }, { $file } in { $format }

# draft
convert_make_verb = Converti

# draft
convert_no_folder = Il file non è in nessuna cartella

# draft
convert_not_a_folder = { $name } non è una cartella

# draft
convert_not_converted = Skwir non converte { $name }

# draft
convert_not_placed = Impossibile collocare { $name } in { $folder }

# draft
convert_not_to = { $name } non può essere convertito in { $format }

# draft
convert_nothing = Niente da convertire

# draft
convert_nothing_made = Nulla viene convertito finché non scegli.

# draft
convert_plan = { $count ->
        [1] converti { $name } in { $format }
       *[other] converti { $count } file in { $format }
    }

# draft
convert_plugin_description = Crea accanto a un file una sua copia in un altro formato: immagini, documenti, libri, audio e video

# draft
convert_plugin_off = La conversione richiede il plugin Converti in attivo

# draft
convert_plugin_title = Converti in

# draft
convert_quality = Qualità

# draft
convert_quality_best = Massima

# draft
convert_quality_best_detail = Quasi indistinguibile dall’originale; il file più grande

# draft
convert_quality_high = Alta

# draft
convert_quality_high_detail = Quella di una fotocamera

# draft
convert_quality_medium = Media

# draft
convert_quality_medium_detail = Più piccola, per il web e i messaggi

# draft
convert_quality_range = La `quality` di un JPEG va da 1 a 100

# draft
convert_requirement = Convertire file

# draft
convert_section = Copie convertite

# draft
convert_setting_location = Ometti dove sono state riprese foto e film

# draft
convert_setting_location_description = Una copia in un altro formato conserva data e fotocamera, senza la posizione.

# draft
convert_to = Converti in un formato

# draft
convert_to_ask = Converti in…

# draft
convert_to_ask_description = Crea una copia di ogni file in un altro formato accanto a esso, come fa `convert.to`, chiedendo prima la qualità di un JPEG

# draft
convert_to_description = Crea una copia di ogni file nel formato `to` (png, jpeg, webp, tiff, bmp, pdf, avif, heic, jxl, docx, odt, xlsx, ods, pptx, odp, html, markdown, epub, azw3, mp3, opus, flac, wav, m4a, mp4, webm) accanto a esso, o in `dest`, con l’estensione del formato, con ciò che è installato: un’immagine con Skwir (e ciò che legge ImageMagick) nel formato di un’immagine o in PDF, AVIF, HEIC e JPEG XL dove ImageMagick o il sistema li scrivono; un documento d’ufficio con LibreOffice in PDF o nei formati della sua famiglia; un markup e un documento di videoscrittura con Pandoc in DOCX, ODT, HTML, Markdown o EPUB; un libro con calibre in EPUB, AZW3, PDF o DOCX; audio e film con ffmpeg, un film in MP4 o WebM ed entrambi in un formato audio; le pagine di un PDF o di un DjVu, con Poppler o DjVuLibre, in una cartella di immagini, una per pagina. `quality` quella di un’immagine con perdita (JPEG, AVIF, HEIC, JPEG XL), da 1 a 100; `location` a false omette dove un’immagine, un film o un audio è stato ripreso (altrimenti decide l’impostazione). Ciò che il formato non può conservare viene segnalato (piano)

# draft
convert_went_missing = { $name } è scomparso mentre veniva creato

# draft
convert_work_folder = Una cartella in cui creare la copia

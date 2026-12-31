# Catálogo de português (Portugal) de convert, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
convert_already = { $name } já é um ficheiro { $format }

# draft
convert_closing = O Skwir está a fechar

# draft
convert_dialog_intro = { $count ->
        [1] É feita uma cópia ao lado; o ficheiro fica como está. O JPEG não guarda transparência, posta sobre branco, e de uma animação só a primeira imagem.
       *[other] É feita uma cópia ao lado de cada ficheiro; os ficheiros ficam como estão. O JPEG não guarda transparência, posta sobre branco, e de uma animação só a primeira imagem.
    }

# draft
convert_dialog_title = { $count ->
        [1] Converter { $name } para JPEG
       *[other] Converter { $count } ficheiros para JPEG
    }

# draft
convert_in_place_only = { $name } só aceita cópias escritas no lugar: nenhuma cópia convertida é feita lá

# draft
convert_no_folder = O ficheiro não está em nenhuma pasta

# draft
convert_nothing_made = Nada é convertido até escolher.

# draft
convert_plan = { $count ->
        [1] converter { $name } para { $format }
       *[other] converter { $count } ficheiros para { $format }
    }

# draft
convert_plugin_description = Fazer, ao lado de um ficheiro, uma cópia dele noutro formato: imagens, documentos, livros, sons e vídeos

# draft
convert_quality_best_detail = Quase igual ao original; o maior ficheiro

# draft
convert_quality_high_detail = O que uma câmara grava

# draft
convert_requirement = Converter ficheiros

# draft
convert_setting_location_description = Uma cópia noutro formato mantém a data e a câmara, sem a localização.

# draft
convert_to_ask_description = Fazer uma cópia de cada ficheiro noutro formato ao lado dele, como faz `convert.to`, perguntando antes a qualidade de um JPEG

# draft
convert_to_description = Fazer uma cópia de cada ficheiro no formato `to` (png, jpeg, webp, tiff, bmp, pdf, avif, heic, jxl, docx, odt, xlsx, ods, pptx, odp, html, markdown, epub, azw3, mp3, opus, flac, wav, m4a, mp4, webm) ao lado dele, ou em `dest`, com a extensão do formato, pelo que estiver instalado: uma imagem pelo Skwir (e o que o ImageMagick lê) no formato de uma imagem ou em PDF, AVIF, HEIC e JPEG XL onde o ImageMagick ou o sistema os escrevem; um documento de escritório pelo LibreOffice em PDF ou nos formatos da sua família; marcação e um documento de texto pelo Pandoc em DOCX, ODT, HTML, Markdown ou EPUB; um livro pelo calibre em EPUB, AZW3, PDF ou DOCX; som e filmes pelo ffmpeg, um filme em MP4 ou WebM e ambos num formato de som; as páginas de um PDF ou de um DjVu, pelo Poppler ou DjVuLibre, numa pasta de imagens, uma por página. `quality` a de uma imagem com perda (JPEG, AVIF, HEIC, JPEG XL), de 1 a 100; `location` como false omite onde uma imagem, um filme ou um som foi feito (caso contrário, decide a definição). O que o formato não pode manter é indicado (plano)

# draft
convert_went_missing = { $name } desapareceu enquanto era feito

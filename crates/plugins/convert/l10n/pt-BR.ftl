# Catálogo de português (Brasil) de convert, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
convert_already = { $name } já é um arquivo { $format }

# draft
convert_already_there = { $name } já existe

# draft
convert_cancelled = A conversão foi cancelada

# draft
convert_clash_cancelled = Cancelado: nada foi convertido

# draft
convert_closing = O Skwir está fechando

# draft
convert_dialog_accept = Converter

# draft
convert_dialog_intro = { $count ->
        [1] Uma cópia é feita ao lado; o arquivo fica como está. O JPEG não guarda transparência, posta sobre branco, e de uma animação só o primeiro quadro.
       *[other] Uma cópia é feita ao lado de cada arquivo; os arquivos ficam como estão. O JPEG não guarda transparência, posta sobre branco, e de uma animação só o primeiro quadro.
    }

# draft
convert_dialog_title = { $count ->
        [1] Converter { $name } para JPEG
       *[other] Converter { $count } arquivos para JPEG
    }

# draft
convert_in_place_only = { $name } só aceita cópias gravadas no lugar: nenhuma cópia convertida é feita lá

# draft
convert_loss_note = { $name }: { $said }

# draft
convert_made = { $copy } feito, { $file } em { $format }

# draft
convert_made_already = { $copy } já era { $file } em { $format }

# draft
convert_make = fazer { $copy }, { $file } em { $format }

# draft
convert_make_verb = Converter

# draft
convert_no_folder = O arquivo não está em nenhuma pasta

# draft
convert_no_magick = Instale o ImageMagick para converter { $name }

# draft
convert_not_a_folder = { $name } não é uma pasta

# draft
convert_not_a_picture = { $name } não é uma imagem que o Skwir converte

# draft
convert_not_placed = Não foi possível colocar { $name } em { $folder }

# draft
convert_nothing = Nada para converter

# draft
convert_nothing_made = Nada é convertido até você escolher.

# draft
convert_plan = { $count ->
        [1] converter { $name } para { $format }
       *[other] converter { $count } arquivos para { $format }
    }

# draft
convert_plugin_description = Fazer, ao lado das imagens, uma cópia delas em outro formato: PNG, JPEG, WebP, TIFF, BMP ou PDF

# draft
convert_plugin_off = A conversão precisa do plugin Converter para ativado

# draft
convert_plugin_title = Converter para

# draft
convert_quality = Qualidade

# draft
convert_quality_best = Máxima

# draft
convert_quality_best_detail = Quase igual ao original; o maior arquivo

# draft
convert_quality_high = Alta

# draft
convert_quality_high_detail = O que uma câmera grava

# draft
convert_quality_medium = Média

# draft
convert_quality_medium_detail = Menor, para a web e mensagens

# draft
convert_quality_range = A `quality` de um JPEG vai de 1 a 100

# draft
convert_requirement = Converter arquivos

# draft
convert_section = Cópias convertidas

# draft
convert_setting_location = Deixar de fora onde as fotos foram tiradas

# draft
convert_setting_location_description = A cópia de uma imagem em outro formato mantém a data e a câmera, sem a localização.

# draft
convert_to = Converter para um formato

# draft
convert_to_ask = Converter para…

# draft
convert_to_ask_description = Fazer, ao lado de cada imagem, uma cópia dela em outro formato, como faz `convert.to`, perguntando antes a qualidade de um JPEG

# draft
convert_to_description = Fazer, ao lado de cada imagem (PNG, JPEG, GIF, WebP, BMP, TIFF, ICO, TGA, Netpbm, QOI, SVG) ou em `dest`, uma cópia dela no formato `to` (png, jpeg, webp, tiff, bmp, pdf), com a extensão do formato; `quality` a de um JPEG, de 1 a 100; `location` false deixa de fora onde foi tirada (sem ele, vale a configuração). O que o formato não guarda é dito (plano)

# draft
convert_went_missing = { $name } sumiu enquanto era feito

# draft
convert_work_folder = Uma pasta onde fazer a cópia

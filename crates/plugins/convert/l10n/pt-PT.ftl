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
convert_quality_best_detail = Quase igual ao original; o maior ficheiro

# draft
convert_quality_high_detail = O que uma câmara grava

# draft
convert_requirement = Converter ficheiros

# draft
convert_setting_location_description = A cópia de uma imagem noutro formato mantém a data e a câmara, sem a localização.

# draft
convert_went_missing = { $name } desapareceu enquanto era feito

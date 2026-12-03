# Catálogo de português (Brasil) de models, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
models_bgcode_title = G-code binário

# draft
models_blend_ends_early = O arquivo do Blender termina cedo

# draft
models_blend_newer = Salvo por um Blender mais novo que este leitor

# draft
models_blend_picture_damaged = A imagem do arquivo do Blender está danificada

# draft
models_blend_title = Arquivo do Blender

# draft
models_blend_unknown_header = Cabeçalho do Blender desconhecido

# draft
models_detail_blocks = Blocos

# draft
models_detail_entities = Entidades

# draft
models_detail_faces = Faces

# draft
models_detail_filament = Filamento

# draft
models_detail_filament_length = Comprimento do filamento

# draft
models_detail_format = Formato

# draft
models_detail_frames = Quadros

# draft
models_detail_layer_height = Altura da camada

# draft
models_detail_layers = Camadas

# draft
models_detail_made_with = Feito com

# draft
models_detail_material = Material

# draft
models_detail_objects = Objetos

# draft
models_detail_pages = Páginas

# draft
models_detail_plates = Mesas

# draft
models_detail_print_time = Tempo de impressão

# draft
models_detail_printer = Impressora

# draft
models_detail_saved_by = Salvo por

# draft
models_detail_scenes = Cenas

# draft
models_detail_scenes_named = { $count ->
        [1] Cena
       *[other] Cenas
    }

# draft
models_detail_size = Tamanho

# draft
models_detail_sliced_with = Fatiado com

# draft
models_detail_title = Título

# draft
models_detail_triangles = Triângulos

# draft
models_detail_unit = Unidade

# draft
models_detail_volume = Volume

# draft
models_detail_watertight = Estanque

# draft
models_document_title = Documento do { $program }

# draft
models_drawing_exceeds = O desenho passa do limite de { $size } da pré-visualização

# draft
models_drawing_title = Desenho { $format }

# draft
models_duration_hours = { $h }h { $m }m { $s }s

# draft
models_duration_minutes = { $m }m { $s }s

# draft
models_duration_seconds = { $s }s

# draft
models_dxf_drawn_in_part = Desenhado em parte: o desenho contém mais do que é desenhado aqui

# draft
models_faces_missing = { $missing ->
        [one] { $missing } face de { $count } não pôde ser desenhada
       *[other] { $missing } faces de { $count } não puderam ser desenhadas
    }

# draft
models_filament_metres = { $metres } m

# draft
models_frames = { $first }–{ $last }

# draft
models_grams = { $grams } g

# draft
models_install_worker = Instale { $program } para desenhar modelos que não guardam nenhuma imagem

# draft
models_layer_height_mm = { $mm } mm

# draft
models_member_missing = { $member } está ausente

# draft
models_member_too_large = { $member } passa do limite de { $size } da pré-visualização

# draft
models_model_title = Modelo { $format }

# draft
models_no_picture = Nenhuma imagem é guardada neste arquivo

# draft
models_not_bgcode = Não é um arquivo G-code binário

# draft
models_not_blend = Não é um arquivo do Blender

# draft
models_not_dwg = Não é um desenho DWG

# draft
models_not_obj = Não é um modelo Wavefront OBJ

# draft
models_not_rhino = Não é um modelo do Rhino

# draft
models_not_sketchup = Não é um modelo do SketchUp

# draft
models_object_file = Arquivo de objeto

# draft
models_objects_unmeshed = { $count ->
        [one] { $count } objeto não guarda malha e não é desenhado
       *[other] { $count } objetos não guardam malha e não são desenhados
    }

# draft
models_package_members = { $count ->
       *[other] O pacote contém mais de { $count } itens
    }

# draft
models_plugin_description = Mostrar arquivos do Blender, pacotes 3MF, documentos do FreeCAD, modelos do SketchUp e do Rhino, desenhos DWG e impressões G-code pela imagem guardada neles, e desenhar desenhos DXF, trajetos de ferramenta G-code, as malhas que os modelos do Rhino guardam e modelos STL, OBJ, PLY, OFF, glTF, STEP e IGES; tempo de impressão, filamento, tamanho, volume e versão em Propriedades

# draft
models_plugin_title = Modelos e impressões 3D

# draft
models_rhino_damaged = Modelo do Rhino danificado

# draft
models_rhino_format = 3dm versão { $version }

# draft
models_rhino_properties_too_large = As propriedades do modelo são maiores que { $size }

# draft
models_shown_as_picture = Mostrado como imagem: ele tem { $millions } milhões de triângulos. 3D o vira mesmo assim

# draft
models_size = { $unit ->
        [mm] { $x } × { $y } × { $z } mm
        [cm] { $x } × { $y } × { $z } cm
        [m] { $x } × { $y } × { $z } m
        [in] { $x } × { $y } × { $z } in
        [ft] { $x } × { $y } × { $z } ft
       *[other] { $x } × { $y } × { $z } { $unit }
    }

# draft
models_size_2d = { $unit ->
        [in] { $width } × { $height } in
        [ft] { $width } × { $height } ft
        [mi] { $width } × { $height } mi
        [mm] { $width } × { $height } mm
        [cm] { $width } × { $height } cm
        [m] { $width } × { $height } m
        [km] { $width } × { $height } km
        [mil] { $width } × { $height } mil
        [yd] { $width } × { $height } yd
        [dm] { $width } × { $height } dm
       *[other] { $width } × { $height } { $unit }
    }

# draft
models_size_2d_unitless = { $width } × { $height }

# draft
models_size_unitless = { $x } × { $y } × { $z }

# draft
models_too_large = Grande demais para desenhar (mais de { $size })

# draft
models_toolpath_no_size = A imagem não tem tamanho

# draft
models_volume_cm3 = { $volume } cm³

# draft
models_volume_ft3 = { $volume } ft³

# draft
models_volume_in3 = { $volume } in³

# draft
models_volume_m3 = { $volume } m³

# draft
models_volume_mm3 = { $volume } mm³

# draft
models_watertight_no = Não

# draft
models_watertight_yes = Sim

# draft
models_worker_purpose = Modelos 3D sem uma imagem guardada desenhados e medidos

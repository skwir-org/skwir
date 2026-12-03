# Catálogo de português (Portugal) de geo, sobre o de português (Brasil): só o que Portugal diz de outro modo (tools/words/regions, ADR-139), rascunhado por um modelo; cada mensagem é um rascunho até ser revista.

# draft
geo_altitude_flight_takeoff = { $feet } ft · { $metres } m acima da descolagem

# draft
geo_altitude_takeoff = { $metres } m acima da descolagem

# draft
geo_clocks_corrected = { $sign ->
        [plus] relógios das câmaras corrigidos em +{ $seconds } s
       *[minus] relógios das câmaras corrigidos em −{ $seconds } s
    }

# draft
geo_compass_e = E

# draft
geo_contents_tracks = { $count ->
        [one] { $count } trilho
       *[other] { $count } trilhos
    }

# draft
geo_damaged = O ficheiro está danificado ({ $why }); o que veio antes é mostrado

# draft
geo_fact_tracks = Trilhos

# draft
geo_fit_checksum_mismatch = a soma de verificação do ficheiro não corresponde ao seu conteúdo

# draft
geo_fit_ends_in_record = o ficheiro termina a meio de um registo

# draft
geo_fit_no_checksum = o ficheiro termina antes da sua soma de verificação

# draft
geo_fit_not_fit = este não é um ficheiro FIT

# draft
geo_fit_record_past_end = um registo passa do fim dos dados

# draft
geo_fit_trailing = algo que não é um ficheiro FIT segue os dados

# draft
geo_geojson_too_large = Este ficheiro GeoJSON passa do limite de { $size } da pré-visualização

# draft
geo_geotag = Geolocalizar imagens a partir de um trilho

# draft
geo_geotag_description = Colocar as imagens selecionadas ao longo do trilho selecionado (GPX, FIT, qualquer trilho lido): cada imagem tirada enquanto este era gravado recebe a sua posição nesse momento; proposto para revisão. Funciona num worker: o resultado chega como uma proposta ou uma notificação

# draft
geo_geotag_menu = Geolocalizar a partir do trilho

# draft
geo_gone = { $name } já não existe

# draft
geo_holds_no_track = { $name } não contém nenhum trilho

# draft
geo_left_others = { $count ->
        [one] { $count } outro ficheiro deixado de fora
       *[other] { $count } outros ficheiros deixados de fora
    }

# draft
geo_left_outside = { $count ->
        [one] { $count } imagem fora dos horários do trilho
       *[other] { $count } imagens fora dos horários do trilho
    }

# draft
geo_left_raw = { $count ->
        [one] { $count } imagem RAW deixada de fora: os seus ficheiros paralelos ainda não são gravados
       *[other] { $count } imagens RAW deixadas de fora: os seus ficheiros paralelos ainda não são gravados
    }

# draft
geo_litchi_empty = Não é uma missão do Litchi: o ficheiro está vazio

# draft
geo_locate_description = Devolver os lugares desse nome que o Skwir conhece offline, os maiores primeiro, com as suas posições: para scripts e agentes

# draft
geo_mavlink_empty = Não é uma missão MAVLink: o ficheiro está vazio

# draft
geo_mavlink_no_header = Não é uma missão MAVLink: a sua primeira linha não é «QGC WPL 110»

# draft
geo_no_position = Nada neste ficheiro tem uma posição

# draft
geo_not_a_map = Não é um ficheiro de mapa

# draft
geo_plugin_description = Mostrar trilhos e rotas de GPS (GPX, KML, KMZ, GeoJSON, TCX, FIT, IGC, NMEA), planos de voo (Garmin, Flight Simulator, X-Plane, Little Navmap) e missões de drone (QGroundControl, MAVLink, Litchi, DJI) num mapa, com a sua distância, tempo e subida, e as imagens e vídeos de uma pasta na vista Mapa. Nada do que um ficheiro referencia é obtido

# draft
geo_points = Onde estão os ficheiros

# draft
geo_points_description = As imagens e trilhos do que um painel lista que foram colocados no mapa, depois do primeiro `since`

# draft
geo_qgc_structure_scan = Varrimento de estrutura

# draft
geo_release = Esquecer onde estão os ficheiros

# draft
geo_release_description = Deixar de procurar onde estão os ficheiros de um painel: a sua vista Mapa fechada

# draft
geo_scan = Encontrar onde estão os ficheiros

# draft
geo_scan_description = Encontrar as imagens e trilhos do que um painel lista que dizem onde estão, para a vista Mapa

# draft
geo_search_area_description = Mostrar as imagens e vídeos da pasta e das suas subpastas que foram feitos dentro de uma área

# draft
geo_search_subfolders_description = Mostrar as imagens e trilhos da pasta e de todas as suas subpastas

# draft
geo_select_one_track = Selecione um trilho: { $count ->
       *[other] { $count } estão selecionados
    }

# draft
geo_select_track = Selecione um trilho e as imagens para colocar ao longo dele

# draft
geo_track_no_times = { $name } não tem horários: só um trilho gravado consegue posicionar imagens

# draft
geo_wpml_takeoff = Descolagem

# draft
geo_xml_too_deep = os elementos aninham-se mais fundo que { $depth }

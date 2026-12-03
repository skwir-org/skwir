# Catálogo de português (Brasil) de geo, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
geo_already_at = { $name } já estava em { $lat }, { $lon }

# draft
geo_already_no_location = { $name } já não tinha localização

# draft
geo_altitude_flight = { $feet } ft · { $metres } m

# draft
geo_altitude_flight_ground = { $feet } ft · { $metres } m acima do solo

# draft
geo_altitude_flight_takeoff = { $feet } ft · { $metres } m acima da decolagem

# draft
geo_altitude_ground = { $metres } m acima do solo

# draft
geo_altitude_takeoff = { $metres } m acima da decolagem

# draft
geo_changed_since = { $name } mudou desde que o plano foi feito

# draft
geo_clocks_corrected = { $sign ->
        [plus] relógios das câmeras corrigidos em +{ $seconds } s
       *[minus] relógios das câmeras corrigidos em −{ $seconds } s
    }

# draft
geo_compass_e = L

# draft
geo_compass_n = N

# draft
geo_compass_ne = NE

# draft
geo_compass_nw = NO

# draft
geo_compass_s = S

# draft
geo_compass_se = SE

# draft
geo_compass_sw = SO

# draft
geo_compass_w = O

# draft
geo_contents_areas = { $count ->
        [one] { $count } área
       *[other] { $count } áreas
    }

# draft
geo_contents_routes = { $count ->
        [one] { $count } rota
       *[other] { $count } rotas
    }

# draft
geo_contents_tracks = { $count ->
        [one] { $count } trilha
       *[other] { $count } trilhas
    }

# draft
geo_contents_waypoints = { $count ->
        [one] { $count } ponto de rota
       *[other] { $count } pontos de rota
    }

# draft
geo_damaged = O arquivo está danificado ({ $why }); o que veio antes é mostrado

# draft
geo_dropped_places = { $count ->
        [one] mais { $count } lugar não é mostrado no mapa
       *[other] mais { $count } lugares não são mostrados no mapa
    }

# draft
geo_exiftool_cannot_write = O ExifTool não consegue gravar uma localização em { $name }

# draft
geo_exiftool_could_not_write = O ExifTool não conseguiu gravar { $name }: { $why }

# draft
geo_exiftool_missing = Instale o ExifTool para gravar a localização das imagens

# draft
geo_exiftool_unreadable = O ExifTool não conseguiu lê-la

# draft
geo_fact_areas = Áreas

# draft
geo_fact_climb = Subida

# draft
geo_fact_created_by = Criado por

# draft
geo_fact_cruise = Cruzeiro

# draft
geo_fact_departure = Partida

# draft
geo_fact_descent = Descida

# draft
geo_fact_description = Descrição

# draft
geo_fact_destination = Destino

# draft
geo_fact_distance = Distância

# draft
geo_fact_duration = Duração

# draft
geo_fact_ended = Terminou

# draft
geo_fact_flight_height = Altura de voo

# draft
geo_fact_highest_point = Ponto mais alto

# draft
geo_fact_highest_waypoint = Ponto de rota mais alto

# draft
geo_fact_legs = Trechos

# draft
geo_fact_lowest_point = Ponto mais baixo

# draft
geo_fact_moving_speed = Velocidade em movimento

# draft
geo_fact_moving_time = Tempo em movimento

# draft
geo_fact_name = Nome

# draft
geo_fact_points = Pontos

# draft
geo_fact_route_distance = Distância das rotas

# draft
geo_fact_routes = Rotas

# draft
geo_fact_start = Início

# draft
geo_fact_started = Começou

# draft
geo_fact_tracks = Trilhas

# draft
geo_fact_waypoints = Pontos de rota

# draft
geo_fit_byte_order = uma mensagem tem ordem de bytes desconhecida

# draft
geo_fit_checksum_mismatch = a soma de verificação do arquivo não confere com seu conteúdo

# draft
geo_fit_ends_in_record = o arquivo termina no meio de um registro

# draft
geo_fit_no_checksum = o arquivo termina antes de sua soma de verificação

# draft
geo_fit_not_fit = este não é um arquivo FIT

# draft
geo_fit_record_past_end = um registro passa do fim dos dados

# draft
geo_fit_trailing = algo que não é um arquivo FIT segue os dados

# draft
geo_fit_undefined_message = o tipo de uma mensagem nunca foi definido

# draft
geo_fit_unfinished = a gravação não foi concluída

# draft
geo_flight_distance = { $distance } · { $nautical } NM

# draft
geo_fms_fewer_waypoints = { $expected ->
        [one] o plano lista { $expected } ponto de rota e contém { $read }
       *[other] o plano lista { $expected } pontos de rota e contém { $read }
    }

# draft
geo_fms_not_plan = não é um plano de voo do X-Plane

# draft
geo_fms_version = um plano de voo do X-Plane da versão { $version }, que não é lida

# draft
geo_format_garmin_plan = Plano de voo Garmin

# draft
geo_format_litchi_mission = Missão do Litchi

# draft
geo_format_little_navmap_plan = Plano do Little Navmap

# draft
geo_format_mavlink_mission = Missão MAVLink

# draft
geo_format_qgc_plan = Plano do QGroundControl

# draft
geo_format_sim_plan = Plano do Flight Simulator

# draft
geo_format_xplane_plan = Plano do X-Plane

# draft
geo_fpl_not_plan = não é um plano de voo Garmin

# draft
geo_geojson_invalid = GeoJSON inválido: { $error }

# draft
geo_geojson_too_large = Este arquivo GeoJSON passa do limite de { $size } da pré-visualização

# draft
geo_geotag = Geolocalizar imagens a partir de uma trilha

# draft
geo_geotag_description = Colocar as imagens selecionadas ao longo da trilha selecionada (GPX, FIT, qualquer trilha lida): cada imagem tirada enquanto ela era gravada recebe sua posição naquele momento; proposto para revisão. Funciona em um worker: o resultado chega como uma proposta ou uma notificação

# draft
geo_geotag_menu = Geolocalizar a partir da trilha

# draft
geo_gone = { $name } não existe mais

# draft
geo_holds_no_track = { $name } não contém nenhuma trilha

# draft
geo_invalid_points = { $count ->
        [one] { $count } ponto deixado de fora: não é uma posição
       *[other] { $count } pontos deixados de fora: não é uma posição
    }

# draft
geo_kilometres = { $km } km

# draft
geo_kmz_members = { $count ->
       *[other] Este KMZ contém mais de { $count } itens
    }

# draft
geo_kmz_no_kml = Este KMZ não contém nenhum documento KML

# draft
geo_kmz_unreadable = O documento deste KMZ não pode ser lido

# draft
geo_left_others = { $count ->
        [one] { $count } outro arquivo deixado de fora
       *[other] { $count } outros arquivos deixados de fora
    }

# draft
geo_left_out = { $what }

# draft
geo_left_outside = { $count ->
        [one] { $count } imagem fora dos horários da trilha
       *[other] { $count } imagens fora dos horários da trilha
    }

# draft
geo_left_placed = { $count ->
        [one] { $count } imagem já posicionada, mantida como está
       *[other] { $count } imagens já posicionadas, mantidas como estão
    }

# draft
geo_left_raw = { $count ->
        [one] { $count } imagem RAW deixada de fora: seus arquivos paralelos ainda não são gravados
       *[other] { $count } imagens RAW deixadas de fora: seus arquivos paralelos ainda não são gravados
    }

# draft
geo_left_undated = { $count ->
        [one] { $count } imagem sem o horário em que foi tirada
       *[other] { $count } imagens sem o horário em que foram tiradas
    }

# draft
geo_left_unreadable = { $count ->
        [one] { $count } imagem que não pôde ser lida
       *[other] { $count } imagens que não puderam ser lidas
    }

# draft
geo_left_unwritable = { $count ->
        [one] { $count } imagem que o ExifTool não consegue gravar
       *[other] { $count } imagens que o ExifTool não consegue gravar
    }

# draft
geo_litchi_columns = Não é uma missão do Litchi: as colunas do CSV não são as de uma missão

# draft
geo_litchi_empty = Não é uma missão do Litchi: o arquivo está vazio

# draft
geo_litchi_point_of_interest = Ponto de interesse

# draft
geo_lnmpln_not_plan = não é um plano do Little Navmap

# draft
geo_locate = Onde fica um lugar

# draft
geo_locate_description = Devolver os lugares desse nome que o Skwir conhece offline, os maiores primeiro, com suas posições: para scripts e agentes

# draft
geo_location_already_back = a localização de { $name } já estava de volta

# draft
geo_mavlink_empty = Não é uma missão MAVLink: o arquivo está vazio

# draft
geo_mavlink_no_header = Não é uma missão MAVLink: sua primeira linha não é “QGC WPL 110”

# draft
geo_metres = { $metres } m

# draft
geo_mission_exclusion_zone = Zona de exclusão

# draft
geo_mission_geofence = Geocerca

# draft
geo_mission_home = Base

# draft
geo_mission_survey = Levantamento

# draft
geo_no_pane = não existe o painel { $pane }

# draft
geo_no_picture_selected = Nenhuma imagem selecionada

# draft
geo_no_picture_selected_because = Nenhuma imagem selecionada: { $why }

# draft
geo_no_position = Nada neste arquivo tem uma posição

# draft
geo_not_a_map = Não é um arquivo de mapa

# draft
geo_nothing_along = Nenhuma imagem para colocar ao longo de { $track }

# draft
geo_nothing_along_because = Nenhuma imagem para colocar ao longo de { $track }: { $why }

# draft
geo_place_along = { $count ->
        [1] colocar { $name } ao longo de { $track }
       *[other] colocar { $count } imagens ao longo de { $track }
    }

# draft
geo_place_at = colocar { $name } em { $lat }, { $lon }

# draft
geo_place_label = Lugar

# draft
geo_place_near = { $distance } a { $direction } de { $place }

# draft
geo_placed_at = colocou { $name } em { $lat }, { $lon }

# draft
geo_plan_too_large = Este plano passa do limite de { $size } da pré-visualização

# draft
geo_pln_not_plan = não é um plano de simulador de voo

# draft
geo_plugin_description = Mostrar trilhas e rotas de GPS (GPX, KML, KMZ, GeoJSON, TCX, FIT, IGC, NMEA), planos de voo (Garmin, Flight Simulator, X-Plane, Little Navmap) e missões de drone (QGroundControl, MAVLink, Litchi, DJI) em um mapa, com sua distância, tempo e subida, e as imagens e vídeos de uma pasta na visualização Mapa. Nada do que um arquivo referencia é buscado

# draft
geo_plugin_title = Mapas

# draft
geo_points = Onde estão os arquivos

# draft
geo_points_description = As imagens e trilhas do que um painel lista que foram colocadas no mapa, depois do primeiro `since`

# draft
geo_position = { $lat }, { $lon }

# draft
geo_qgc_invalid = Plano do QGroundControl inválido: { $error }

# draft
geo_qgc_structure_scan = Varredura de estrutura

# draft
geo_rally_point = R{ $number }

# draft
geo_read_first = Só os primeiros { $size } foram lidos

# draft
geo_release = Esquecer onde estão os arquivos

# draft
geo_release_description = Parar de encontrar onde estão os arquivos de um painel: sua visualização Mapa fechada

# draft
geo_remove_location = Remover as localizações GPS das imagens

# draft
geo_remove_location_description = Tirar a localização das imagens selecionadas (plano); as sem uma são mantidas como estão

# draft
geo_remove_location_menu = Remover localização GPS

# draft
geo_remove_location_of = remover a localização de { $name }

# draft
geo_remove_locations = { $count ->
        [1] remover a localização de { $name }
       *[other] remover a localização de { $count } imagens
    }

# draft
geo_removed_location_of = removeu a localização de { $name }

# draft
geo_requirement = Gravar e remover a localização das imagens

# draft
geo_restore_location_of = restaurar a localização de { $name }

# draft
geo_restored_location_of = restaurou a localização de { $name }

# draft
geo_scan = Encontrar onde estão os arquivos

# draft
geo_scan_description = Encontrar as imagens e trilhas do que um painel lista que dizem onde estão, para a visualização Mapa

# draft
geo_search_area = Pesquisar nesta área

# draft
geo_search_area_description = Mostrar as imagens e vídeos da pasta e de suas subpastas que foram feitos dentro de uma área

# draft
geo_search_subfolders = Pesquisar lugares nas subpastas

# draft
geo_search_subfolders_description = Mostrar as imagens e trilhas da pasta e de todas as suas subpastas

# draft
geo_select_one_track = Selecione uma trilha: { $count ->
       *[other] { $count } estão selecionadas
    }

# draft
geo_select_pictures = Selecione as imagens cuja localização remover

# draft
geo_select_track = Selecione uma trilha e as imagens para colocar ao longo dela

# draft
geo_speed = { $speed } km/h

# draft
geo_stop_named = { $ident } ({ $name })

# draft
geo_summary_flight = Plano de voo

# draft
geo_summary_flight_route = Plano de voo · { $from } → { $to }

# draft
geo_summary_mission = Missão de drone

# draft
geo_summary_mission_waypoints = Missão de drone · { $count ->
        [one] { $count } ponto de rota
       *[other] { $count } pontos de rota
    }

# draft
geo_text_line_not_text = a linha { $line } não é texto

# draft
geo_text_line_too_long = a linha { $line } é mais longa que { $size }

# draft
geo_thinned = O mapa mostra um ponto em cada { $stride }

# draft
geo_title = { $format } · { $contents }

# draft
geo_track_no_times = { $name } não tem horários: só uma trilha gravada consegue posicionar imagens

# draft
geo_unreadable = { $name } não pôde ser lido: { $error }

# draft
geo_view = Mapa

# draft
geo_wpml_first_waypoint = Primeiro ponto de rota

# draft
geo_wpml_takeoff = Decolagem

# draft
geo_wpml_unreadable = Esta missão não pode ser lida

# draft
geo_xml_end_closes_nothing = uma tag de fim não fecha nada

# draft
geo_xml_error_at = { $error } (no byte { $byte })

# draft
geo_xml_text_too_long = um elemento contém mais de { $size } de texto

# draft
geo_xml_too_deep = os elementos se aninham mais fundo que { $depth }

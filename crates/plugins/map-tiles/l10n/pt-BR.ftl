# Catálogo de português (Brasil) de map-tiles, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
map_tiles_add_server = Adicionar servidor de blocos

# draft
map_tiles_answered = o servidor de blocos respondeu { $status }

# draft
map_tiles_area = { $south }, { $west } até { $north }, { $east }

# draft
map_tiles_avif_notice = Blocos AVIF não são desenhados: o mapa mostra onde o arquivo tem blocos

# draft
map_tiles_check_header_line = { $name }: o valor de um cabeçalho é uma linha

# draft
map_tiles_check_header_name = { $name }: { $header } não é um nome de cabeçalho

# draft
map_tiles_check_header_reserved = { $name }: o Skwir define o cabeçalho { $header } sozinho

# draft
map_tiles_check_https = { $name }: o endereço precisa começar com https://

# draft
map_tiles_check_needs = { $name }: o endereço precisa de { "{z}" }, { "{x}" } e { "{y}" } (ou { "{-y}" }), ou { "{q}" }

# draft
map_tiles_check_no_key = { $name }: { "{key}" } é usado, mas nenhuma chave de API está definida

# draft
map_tiles_check_subdomains = { $name }: o endereço usa { "{s}" }, então o servidor precisa de subdomínios

# draft
map_tiles_check_unknown_part = { $name }: o endereço tem uma parte desconhecida { $part }

# draft
map_tiles_compressed = Os blocos são comprimidos com { $compression }, que o Skwir não lê

# draft
map_tiles_detail_area = Área

# draft
map_tiles_detail_attribution = Atribuição

# draft
map_tiles_detail_count = Número de blocos

# draft
map_tiles_detail_description = Descrição

# draft
map_tiles_detail_format = Formato

# draft
map_tiles_detail_layers = Camadas

# draft
map_tiles_detail_name = Nome

# draft
map_tiles_detail_tiles = Blocos

# draft
map_tiles_detail_version = Versão

# draft
map_tiles_detail_zoom = Zoom

# draft
map_tiles_directory_damaged = Um diretório do arquivo está danificado

# draft
map_tiles_directory_ends = Um diretório do arquivo termina cedo

# draft
map_tiles_directory_number = Um diretório do arquivo contém um número grande demais

# draft
map_tiles_format_avif = Imagens AVIF

# draft
map_tiles_format_jpeg = Imagens JPEG

# draft
map_tiles_format_png = Imagens PNG

# draft
map_tiles_format_unknown = Desconhecido

# draft
map_tiles_format_vector = Formas vetoriais

# draft
map_tiles_format_webp = Imagens WebP

# draft
map_tiles_its_compressed = Seus blocos são comprimidos com { $compression }, que o Skwir não lê

# draft
map_tiles_layers = { $layers }

# draft
map_tiles_mbtiles_no_metadata = Não é um arquivo MBTiles: ele não tem tabela de metadados

# draft
map_tiles_mbtiles_no_tiles = Não é um arquivo MBTiles: ele não tem blocos

# draft
map_tiles_more_choices = os servidores de blocos que você adiciona

# draft
map_tiles_no_key = A chave de API de { $name } não está no chaveiro

# draft
map_tiles_no_server = Nenhum servidor de blocos { $id }

# draft
map_tiles_no_subdomains = { $name } não tem subdomínios para { "{s}" }

# draft
map_tiles_not_archive = Não é um arquivo de blocos

# draft
map_tiles_not_modified = o servidor disse que o bloco não tinha mudado, mas o Skwir nunca o teve

# draft
map_tiles_not_pmtiles = Não é um arquivo PMTiles

# draft
map_tiles_outline = Contorno

# draft
map_tiles_outline_not = não são os dados do contorno

# draft
map_tiles_outline_number = um número nos dados do contorno é longo demais

# draft
map_tiles_outline_short = os dados do contorno terminam cedo

# draft
map_tiles_outline_too_large = um bloco não pode ser tão grande

# draft
map_tiles_part_too_large = Uma parte do arquivo é grande demais

# draft
map_tiles_plugin_description = Desenhar mapas sobre o contorno do terreno, offline, ou sobre o OpenStreetMap ou servidores de blocos que você adiciona depois de escolher um, e pré-visualizar mapas guardados em arquivos (PMTiles, MBTiles). Só este plugin usa a rede

# draft
map_tiles_plugin_title = Planos de fundo do mapa

# draft
map_tiles_pmtiles_short = Não é um arquivo PMTiles: ele termina antes do seu cabeçalho

# draft
map_tiles_pmtiles_version = A versão { $version } do PMTiles não é lida; a versão 3 é

# draft
map_tiles_points_outside = O arquivo aponta para fora de si mesmo

# draft
map_tiles_server_address = Endereço

# draft
map_tiles_server_address_description = Onde fica um bloco: { "{z}" }, { "{x}" } e { "{y}" } (ou { "{-y}" }, contado de baixo), ou { "{q}" } para um quadkey; { "{s}" } para um subdomínio, { "{r}" } para @2x em uma tela densa, { "{key}" } para a chave de API

# draft
map_tiles_server_answered = { $name } respondeu com um bloco de { $width }×{ $height }

# draft
map_tiles_server_attribution = Atribuição

# draft
map_tiles_server_attribution_description = O que a licença do servidor pede para mostrar no mapa sob seus blocos

# draft
map_tiles_server_failed = { $name } não deu nenhum bloco: { $error }

# draft
map_tiles_server_headers = Cabeçalhos

# draft
map_tiles_server_headers_description = Enviados com cada requisição: User-Agent substitui o do Skwir, Referer, Authorization… { "{key}" } é substituído pela chave de API

# draft
map_tiles_server_key = Chave de API

# draft
map_tiles_server_key_description = Guardada no seu chaveiro, nunca nas configurações. Ponha { "{key}" } no endereço ou em um cabeçalho onde ela vai

# draft
map_tiles_server_max_zoom = Zoom mais profundo

# draft
map_tiles_server_max_zoom_description = Vistas mais próximas ampliam os blocos deste zoom

# draft
map_tiles_server_name = Nome

# draft
map_tiles_server_name_description = Como o servidor é chamado na lista

# draft
map_tiles_server_name_example = Topográfico

# draft
map_tiles_server_subdomains = Subdomínios

# draft
map_tiles_server_subdomains_description = O que { "{s}" } representa, um após o outro

# draft
map_tiles_server_test = Testar

# draft
map_tiles_servers = Servidores de blocos

# draft
map_tiles_servers_description = Planos de fundo de outros servidores, para escolher em Plano de fundo do mapa ou de um mapa.

# draft
map_tiles_source = Plano de fundo do mapa

# draft
map_tiles_source_description = Sobre o que os mapas são desenhados.

# draft
map_tiles_source_description_more = O contorno do terreno não precisa de rede. O OpenStreetMap e outros servidores baixam os blocos que você vê, o que lhes diz onde você olha.

# draft
map_tiles_test_server = Testar um servidor de blocos

# draft
map_tiles_test_server_description = Pedir um bloco a um servidor de blocos, agora, e dizer o que ele respondeu

# draft
map_tiles_tile_count = { $count }

# draft
map_tiles_tile_too_large = Um bloco do arquivo é grande demais

# draft
map_tiles_tiles_notice = Seus blocos não são desenhados: o mapa mostra onde o arquivo tem blocos

# draft
map_tiles_title = { $format } · { $name }

# draft
map_tiles_too_deep = Os diretórios do arquivo se aninham fundo demais

# draft
map_tiles_unnamed_server = Um servidor de blocos

# draft
map_tiles_unreadable_notice = { $why }: o mapa mostra onde ele tem blocos

# draft
map_tiles_vector_notice = Blocos vetoriais não são desenhados: o mapa mostra onde o arquivo tem blocos

# draft
map_tiles_zoom_level = { $level }

# draft
map_tiles_zoom_range = { $from } até { $to }

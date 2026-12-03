# Catálogo de português (Brasil) de books, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
books_chapter = Capítulo { $number }

# draft
books_chapter_cut = O capítulo está cortado: ele contém mais do que o modo de leitura lê

# draft
books_detail_author = Autor

# draft
books_detail_chapters = Capítulos

# draft
books_detail_genre = Gênero

# draft
books_detail_isbn = ISBN

# draft
books_detail_language = Idioma

# draft
books_detail_published = Publicado

# draft
books_detail_publisher = Editora

# draft
books_detail_series = Série

# draft
books_detail_subject = Assunto

# draft
books_detail_title = Título

# draft
books_detail_year = Ano

# draft
books_engine = Mecanismo de livros

# draft
books_engine_auto = Automático

# draft
books_engine_builtin = Integrado

# draft
books_engine_description = O Automático lê livros com o mecanismo integrado, que reorganiza o texto deles no tema e desenha páginas de layout fixo como o livro as dispõe.

# draft
books_engine_description_more = O MuPDF dispõe os livros em páginas, com seus próprios estilos: todo livro EPUB, FB2 e MOBI que ele lê bem; o mecanismo integrado lê os demais.

# draft
books_epub_members = { $count ->
       *[other] Este EPUB contém mais de { $count } itens
    }

# draft
books_epub_missing = Recurso do EPUB ausente { $href }

# draft
books_epub_no_package = O contêiner do EPUB não nomeia nenhum pacote

# draft
books_epub_no_pages = O EPUB não tem páginas

# draft
books_epub_protected_chapter = Este EPUB é protegido: um capítulo está criptografado

# draft
books_epub_protected_container = Este EPUB é protegido: seu contêiner está criptografado

# draft
books_epub_protected_contents = Este EPUB é protegido: seu sumário está criptografado

# draft
books_epub_protected_encryption = Este EPUB é protegido: até sua lista de partes criptografadas está criptografada

# draft
books_epub_protected_package = Este EPUB é protegido: seu pacote está criptografado

# draft
books_epub_protected_page = Este EPUB é protegido: uma página está criptografada

# draft
books_epub_protected_picture = Este EPUB é protegido: uma imagem embutida está criptografada

# draft
books_epub_protected_resource = Este EPUB é protegido: um recurso que um capítulo usa está criptografado

# draft
books_epub_protected_stylesheet = Este EPUB é protegido: uma folha de estilos está criptografada

# draft
books_epub_too_large_chapter = Um capítulo passa do limite de { $size } da pré-visualização

# draft
books_epub_too_large_container = O contêiner do EPUB passa do limite de { $size } da pré-visualização

# draft
books_epub_too_large_contents = O sumário do EPUB passa do limite de { $size } da pré-visualização

# draft
books_epub_too_large_encryption = A lista de partes criptografadas do EPUB passa do limite de { $size } da pré-visualização

# draft
books_epub_too_large_package = O pacote do EPUB passa do limite de { $size } da pré-visualização

# draft
books_epub_too_large_page = Uma página passa do limite de { $size } da pré-visualização

# draft
books_epub_too_large_picture = Uma imagem embutida passa do limite de { $size } da pré-visualização

# draft
books_epub_too_large_resource = Um recurso do EPUB passa do limite de { $size } da pré-visualização

# draft
books_epub_too_large_stylesheet = Uma folha de estilos passa do limite de { $size } da pré-visualização

# draft
books_epub_too_many_pages = O EPUB tem páginas demais

# draft
books_fb2_damaged_picture = A imagem { $id } deste FB2 está danificada

# draft
books_fb2_document_missing = O documento FB2 está ausente

# draft
books_fb2_document_too_large = O documento FB2 passa do limite de { $size } da pré-visualização

# draft
books_fb2_missing_chapter = Capítulo do FB2 ausente { $href }

# draft
books_fb2_missing_picture = Imagem do FB2 ausente { $id }

# draft
books_fb2_no_body = Este FB2 não tem corpo

# draft
books_fb2_not_fb2 = Este não é um documento FB2

# draft
books_fb2_notes = Notas

# draft
books_fb2_too_large = Este FB2 é grande demais para ser lido

# draft
books_fb2_too_many_chapters = { $count ->
       *[other] Este livro FB2 tem mais de { $count } capítulos
    }

# draft
books_fb2_zip_empty = Este FB2 compactado não contém nenhum FB2

# draft
books_fb2_zip_members = { $count ->
       *[other] Este FB2 compactado contém mais de { $count } itens
    }

# draft
books_kf8_no_fragments = Este livro KF8 não tem índice de fragmentos

# draft
books_kf8_no_skeletons = Este livro KF8 não tem índice de esqueletos

# draft
books_kf8_text_damaged = O texto KF8 deste livro está danificado

# draft
books_mobi_dictionary_too_large = O dicionário deste livro é grande demais para ser lido

# draft
books_mobi_huffman_damaged = As tabelas de Huffman deste livro estão danificadas

# draft
books_mobi_index_damaged = O índice deste livro está danificado

# draft
books_mobi_kfx = Este é um livro KFX, o formato próprio da Amazon, que não é lido

# draft
books_mobi_missing_chapter = Capítulo ausente { $href }

# draft
books_mobi_missing_picture = Imagem ausente { $key }

# draft
books_mobi_no_huffman = Este livro não nomeia tabelas de Huffman

# draft
books_mobi_not_mobi = Este não é um livro Mobipocket

# draft
books_mobi_protected = Este livro é protegido: seu texto está criptografado (DRM)

# draft
books_mobi_text_damaged = O texto deste livro está danificado

# draft
books_mupdf_missing = Ler livros com o MuPDF precisa de { $program }; instale-o, ou escolha o mecanismo de livros integrado

# draft
books_mupdf_missing_nix = Ler livros com o MuPDF precisa de { $flag } no pacote Nix do Skwir; ative-o, ou escolha o mecanismo de livros integrado

# draft
books_needs_math = Fórmulas que um livro escreve em MathML

# draft
books_needs_mupdf = Livros dispostos em páginas pelo MuPDF

# draft
books_no_chapters = { $format } não tem capítulos legíveis

# draft
books_page_not_drawn = A página não pôde ser desenhada

# draft
books_palm_compression = O texto deste livro é comprimido de um modo não lido ({ $code })

# draft
books_palm_cut_short = Este livro está cortado

# draft
books_palm_first_record_short = O primeiro registro deste livro está cortado

# draft
books_palm_no_record = Este livro não tem o registro { $index }

# draft
books_palm_no_records = Este livro não tem registros

# draft
books_palm_out_of_order = Os registros deste livro estão fora de ordem

# draft
books_palm_record_too_large = Um registro deste livro é grande demais para ser lido

# draft
books_plugin_description = Ler livros EPUB, FB2 e MOBI com seu sumário

# draft
books_plugin_title = Livros

# draft
books_read_as = Lido como { $encoding }

# draft
books_reading_mode = Modo de leitura · as fontes, cores e layout de página do livro não são aplicados

# draft
books_search_found = Correspondência da pesquisa neste capítulo

# draft
books_search_none = Nenhum capítulo correspondente

# draft
books_search_too_long = O texto pesquisado é longo demais

# draft
books_series_number = { $series }, { $number }

# draft
books_title = { $format } · capítulo { $chapter } / { $count }

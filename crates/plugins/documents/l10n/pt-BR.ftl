# Catálogo de português (Brasil) de documents, rascunhado por um modelo a partir de en.ftl (ADR-139, etapa G): toda mensagem é um rascunho até ser revisada.

# draft
documents_detail_application = Aplicativo

# draft
documents_detail_author = Autor

# draft
documents_detail_keywords = Palavras-chave

# draft
documents_detail_pages = Páginas

# draft
documents_detail_subject = Assunto

# draft
documents_detail_title = Título

# draft
documents_detail_words = Palavras

# draft
documents_docx_no_body = Este documento do Word não tem corpo

# draft
documents_docx_no_text = Este não é um documento do Word: ele não tem parte de texto

# draft
documents_engine = Mecanismo de documentos

# draft
documents_engine_auto = Automático

# draft
documents_engine_description = Automático prefere o PDFium e recorre ao Poppler; o MuPDF só é usado quando escolhido.

# draft
documents_first_blocks = { $count ->
        [1] Só o primeiro bloco é mostrado
       *[other] Só os primeiros { $count } blocos são mostrados
    }

# draft
documents_first_blocks_of_part = { $count ->
        [1] Só o primeiro bloco desta parte é mostrado
       *[other] Só os primeiros { $count } blocos desta parte são mostrados
    }

# draft
documents_members = { $count ->
       *[other] O documento tem mais de { $count } membros
    }

# draft
documents_missing_manifest = O manifesto do documento está ausente

# draft
documents_missing_notes = As notas do documento estão ausentes

# draft
documents_missing_numbering = A numeração do documento está ausente

# draft
documents_missing_picture = Uma imagem incorporada está ausente

# draft
documents_missing_properties = As propriedades do documento estão ausentes

# draft
documents_missing_relationships = As relações do documento estão ausentes

# draft
documents_missing_styles = Os estilos do documento estão ausentes

# draft
documents_missing_text = O texto do documento está ausente

# draft
documents_missing_thumbnail = A miniatura está ausente

# draft
documents_no_reader = Nada instalado lê este documento como texto

# draft
documents_not_its_picture = não é uma imagem deste documento

# draft
documents_odt_no_content = Este não é um texto OpenDocument: ele não tem conteúdo

# draft
documents_odt_not_text = Este arquivo OpenDocument não é um documento de texto

# draft
documents_odt_password = Este documento está protegido por uma senha

# draft
documents_part_of = Parte { $part } de { $parts }

# draft
documents_parts_keys = As teclas [ e ] percorrem as partes dele

# draft
documents_pdfium_library = Biblioteca do PDFium

# draft
documents_pdfium_library_description = Caminho para a biblioteca compartilhada do PDFium.

# draft
documents_pdfium_library_description_more = Deixe vazio para procurar nos locais habituais.

# draft
documents_plugin_description = Ler documentos PDF e de escritório: rolagem contínua, pesquisa, seleção de texto, links e sumário; textos do Word e do OpenDocument também como texto que cabe no painel

# draft
documents_plugin_title = Documentos

# draft
documents_read_by_pandoc = Lido pelo Pandoc · layout, cabeçalhos e comentários não são mostrados

# draft
documents_reading_mode = Modo de leitura · layout, cabeçalhos e comentários não são mostrados

# draft
documents_requirement_libreoffice = Documentos de escritório mostrados como páginas

# draft
documents_requirement_mupdf = Leitura de PDF com o MuPDF

# draft
documents_requirement_pandoc = Documentos de texto lidos pelo Pandoc, e arquivos RTF lidos como texto

# draft
documents_requirement_pdfium = Leitura de PDF com o PDFium

# draft
documents_requirement_poppler = Leitura de PDF com o Poppler

# draft
documents_requirement_sandbox = Isolamento do LibreOffice, que precisa dele, e do Pandoc

# draft
documents_start_only = Só o começo é mostrado

# draft
documents_text_documents = Documentos de texto

# draft
documents_text_documents_description = Como documentos do Word, do OpenDocument e RTF são mostrados.

# draft
documents_text_documents_description_more = Leitura mostra o texto, os títulos, as listas, as tabelas, as notas e as imagens deles de uma vez, para caber no painel: o Skwir lê arquivos do Word e do OpenDocument, e o Pandoc, RTF. Páginas os dispõe como o LibreOffice os imprime, o que leva alguns segundos por documento. Pandoc manda o Pandoc lê-los todos. Quando o que uma escolha precisa não está instalado, outra é usada.

# draft
documents_text_documents_pages = Páginas

# draft
documents_text_documents_reading = Leitura

# draft
documents_too_large_manifest = O manifesto do documento excede o limite de { $size } da pré-visualização

# draft
documents_too_large_notes = As notas do documento excedem o limite de { $size } da pré-visualização

# draft
documents_too_large_numbering = A numeração do documento excede o limite de { $size } da pré-visualização

# draft
documents_too_large_picture = Uma imagem incorporada excede o limite de { $size } da pré-visualização

# draft
documents_too_large_properties = As propriedades do documento excedem o limite de { $size } da pré-visualização

# draft
documents_too_large_relationships = As relações do documento excedem o limite de { $size } da pré-visualização

# draft
documents_too_large_styles = Os estilos do documento excedem o limite de { $size } da pré-visualização

# draft
documents_too_large_text = O texto do documento excede o limite de { $size } da pré-visualização

# draft
documents_too_large_thumbnail = A miniatura excede o limite de { $size } da pré-visualização

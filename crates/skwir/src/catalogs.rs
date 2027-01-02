// Made from the crates' l10n folders by `just words` (tools/words/extract.py):
// never edit by hand. Every catalog but English, compiled in (ADR-139, G),
// and how much of each language they say (ADR-139, 13).

#[rustfmt::skip]
pub static CATALOGS: &[skwir_core::words::Shipped] = &[
    skwir_core::words::Shipped {
        domain: "skwir-core",
        language: "fr",
        source: include_str!("../../core/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-core",
        language: "it",
        source: include_str!("../../core/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-core",
        language: "pt-BR",
        source: include_str!("../../core/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-core",
        language: "pt-PT",
        source: include_str!("../../core/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-core",
        language: "ru",
        source: include_str!("../../core/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-core",
        language: "zh-Hans",
        source: include_str!("../../core/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-extend",
        language: "fr",
        source: include_str!("../../extend/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-extend",
        language: "it",
        source: include_str!("../../extend/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-extend",
        language: "pt-BR",
        source: include_str!("../../extend/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-extend",
        language: "pt-PT",
        source: include_str!("../../extend/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-extend",
        language: "ru",
        source: include_str!("../../extend/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-extend",
        language: "zh-Hans",
        source: include_str!("../../extend/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-platform",
        language: "fr",
        source: include_str!("../../platform/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-platform",
        language: "it",
        source: include_str!("../../platform/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-platform",
        language: "pt-BR",
        source: include_str!("../../platform/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-platform",
        language: "pt-PT",
        source: include_str!("../../platform/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-platform",
        language: "ru",
        source: include_str!("../../platform/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-platform",
        language: "zh-Hans",
        source: include_str!("../../platform/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-applications",
        language: "fr",
        source: include_str!("../../plugins/applications/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-applications",
        language: "it",
        source: include_str!("../../plugins/applications/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-applications",
        language: "pt-BR",
        source: include_str!("../../plugins/applications/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-applications",
        language: "pt-PT",
        source: include_str!("../../plugins/applications/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-applications",
        language: "ru",
        source: include_str!("../../plugins/applications/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-applications",
        language: "zh-Hans",
        source: include_str!("../../plugins/applications/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-archives",
        language: "fr",
        source: include_str!("../../plugins/archives/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-archives",
        language: "it",
        source: include_str!("../../plugins/archives/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-archives",
        language: "pt-BR",
        source: include_str!("../../plugins/archives/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-archives",
        language: "pt-PT",
        source: include_str!("../../plugins/archives/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-archives",
        language: "ru",
        source: include_str!("../../plugins/archives/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-archives",
        language: "zh-Hans",
        source: include_str!("../../plugins/archives/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-books",
        language: "fr",
        source: include_str!("../../plugins/books/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-books",
        language: "it",
        source: include_str!("../../plugins/books/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-books",
        language: "pt-BR",
        source: include_str!("../../plugins/books/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-books",
        language: "pt-PT",
        source: include_str!("../../plugins/books/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-books",
        language: "ru",
        source: include_str!("../../plugins/books/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-books",
        language: "zh-Hans",
        source: include_str!("../../plugins/books/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-checksums",
        language: "fr",
        source: include_str!("../../plugins/checksums/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-checksums",
        language: "it",
        source: include_str!("../../plugins/checksums/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-checksums",
        language: "pt-BR",
        source: include_str!("../../plugins/checksums/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-checksums",
        language: "pt-PT",
        source: include_str!("../../plugins/checksums/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-checksums",
        language: "ru",
        source: include_str!("../../plugins/checksums/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-checksums",
        language: "zh-Hans",
        source: include_str!("../../plugins/checksums/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-circuits",
        language: "fr",
        source: include_str!("../../plugins/circuits/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-circuits",
        language: "it",
        source: include_str!("../../plugins/circuits/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-circuits",
        language: "pt-BR",
        source: include_str!("../../plugins/circuits/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-circuits",
        language: "pt-PT",
        source: include_str!("../../plugins/circuits/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-circuits",
        language: "ru",
        source: include_str!("../../plugins/circuits/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-circuits",
        language: "zh-Hans",
        source: include_str!("../../plugins/circuits/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-cleaners",
        language: "fr",
        source: include_str!("../../plugins/cleaners/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-cleaners",
        language: "it",
        source: include_str!("../../plugins/cleaners/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-cleaners",
        language: "pt-BR",
        source: include_str!("../../plugins/cleaners/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-cleaners",
        language: "pt-PT",
        source: include_str!("../../plugins/cleaners/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-cleaners",
        language: "ru",
        source: include_str!("../../plugins/cleaners/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-cleaners",
        language: "zh-Hans",
        source: include_str!("../../plugins/cleaners/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-comics",
        language: "fr",
        source: include_str!("../../plugins/comics/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-comics",
        language: "it",
        source: include_str!("../../plugins/comics/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-comics",
        language: "pt-BR",
        source: include_str!("../../plugins/comics/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-comics",
        language: "pt-PT",
        source: include_str!("../../plugins/comics/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-comics",
        language: "ru",
        source: include_str!("../../plugins/comics/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-comics",
        language: "zh-Hans",
        source: include_str!("../../plugins/comics/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-control",
        language: "fr",
        source: include_str!("../../plugins/control/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-control",
        language: "it",
        source: include_str!("../../plugins/control/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-control",
        language: "pt-BR",
        source: include_str!("../../plugins/control/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-control",
        language: "pt-PT",
        source: include_str!("../../plugins/control/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-control",
        language: "ru",
        source: include_str!("../../plugins/control/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-control",
        language: "zh-Hans",
        source: include_str!("../../plugins/control/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-convert",
        language: "fr",
        source: include_str!("../../plugins/convert/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-convert",
        language: "it",
        source: include_str!("../../plugins/convert/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-convert",
        language: "pt-BR",
        source: include_str!("../../plugins/convert/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-convert",
        language: "pt-PT",
        source: include_str!("../../plugins/convert/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-convert",
        language: "ru",
        source: include_str!("../../plugins/convert/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-convert",
        language: "zh-Hans",
        source: include_str!("../../plugins/convert/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-custom-actions",
        language: "fr",
        source: include_str!("../../plugins/custom-actions/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-custom-actions",
        language: "it",
        source: include_str!("../../plugins/custom-actions/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-custom-actions",
        language: "pt-BR",
        source: include_str!("../../plugins/custom-actions/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-custom-actions",
        language: "pt-PT",
        source: include_str!("../../plugins/custom-actions/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-custom-actions",
        language: "ru",
        source: include_str!("../../plugins/custom-actions/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-custom-actions",
        language: "zh-Hans",
        source: include_str!("../../plugins/custom-actions/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-djvu",
        language: "fr",
        source: include_str!("../../plugins/djvu/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-djvu",
        language: "it",
        source: include_str!("../../plugins/djvu/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-djvu",
        language: "pt-BR",
        source: include_str!("../../plugins/djvu/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-djvu",
        language: "pt-PT",
        source: include_str!("../../plugins/djvu/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-djvu",
        language: "ru",
        source: include_str!("../../plugins/djvu/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-djvu",
        language: "zh-Hans",
        source: include_str!("../../plugins/djvu/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-documents",
        language: "fr",
        source: include_str!("../../plugins/documents/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-documents",
        language: "it",
        source: include_str!("../../plugins/documents/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-documents",
        language: "pt-BR",
        source: include_str!("../../plugins/documents/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-documents",
        language: "pt-PT",
        source: include_str!("../../plugins/documents/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-documents",
        language: "ru",
        source: include_str!("../../plugins/documents/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-documents",
        language: "zh-Hans",
        source: include_str!("../../plugins/documents/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-edit-as-buffer",
        language: "fr",
        source: include_str!("../../plugins/edit-as-buffer/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-edit-as-buffer",
        language: "it",
        source: include_str!("../../plugins/edit-as-buffer/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-edit-as-buffer",
        language: "pt-BR",
        source: include_str!("../../plugins/edit-as-buffer/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-edit-as-buffer",
        language: "pt-PT",
        source: include_str!("../../plugins/edit-as-buffer/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-edit-as-buffer",
        language: "ru",
        source: include_str!("../../plugins/edit-as-buffer/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-edit-as-buffer",
        language: "zh-Hans",
        source: include_str!("../../plugins/edit-as-buffer/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-email",
        language: "fr",
        source: include_str!("../../plugins/email/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-email",
        language: "it",
        source: include_str!("../../plugins/email/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-email",
        language: "pt-BR",
        source: include_str!("../../plugins/email/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-email",
        language: "ru",
        source: include_str!("../../plugins/email/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-email",
        language: "zh-Hans",
        source: include_str!("../../plugins/email/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-encryption",
        language: "fr",
        source: include_str!("../../plugins/encryption/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-encryption",
        language: "it",
        source: include_str!("../../plugins/encryption/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-encryption",
        language: "pt-BR",
        source: include_str!("../../plugins/encryption/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-encryption",
        language: "pt-PT",
        source: include_str!("../../plugins/encryption/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-encryption",
        language: "ru",
        source: include_str!("../../plugins/encryption/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-encryption",
        language: "zh-Hans",
        source: include_str!("../../plugins/encryption/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-folder-icons",
        language: "fr",
        source: include_str!("../../plugins/folder-icons/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-folder-icons",
        language: "it",
        source: include_str!("../../plugins/folder-icons/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-folder-icons",
        language: "pt-BR",
        source: include_str!("../../plugins/folder-icons/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-folder-icons",
        language: "pt-PT",
        source: include_str!("../../plugins/folder-icons/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-folder-icons",
        language: "ru",
        source: include_str!("../../plugins/folder-icons/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-folder-icons",
        language: "zh-Hans",
        source: include_str!("../../plugins/folder-icons/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-fonts",
        language: "fr",
        source: include_str!("../../plugins/fonts/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-fonts",
        language: "it",
        source: include_str!("../../plugins/fonts/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-fonts",
        language: "pt-BR",
        source: include_str!("../../plugins/fonts/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-fonts",
        language: "pt-PT",
        source: include_str!("../../plugins/fonts/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-fonts",
        language: "ru",
        source: include_str!("../../plugins/fonts/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-fonts",
        language: "zh-Hans",
        source: include_str!("../../plugins/fonts/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-fulltext",
        language: "fr",
        source: include_str!("../../plugins/fulltext/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-fulltext",
        language: "it",
        source: include_str!("../../plugins/fulltext/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-fulltext",
        language: "pt-BR",
        source: include_str!("../../plugins/fulltext/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-fulltext",
        language: "pt-PT",
        source: include_str!("../../plugins/fulltext/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-fulltext",
        language: "ru",
        source: include_str!("../../plugins/fulltext/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-fulltext",
        language: "zh-Hans",
        source: include_str!("../../plugins/fulltext/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-games",
        language: "fr",
        source: include_str!("../../plugins/games/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-games",
        language: "it",
        source: include_str!("../../plugins/games/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-games",
        language: "pt-BR",
        source: include_str!("../../plugins/games/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-games",
        language: "pt-PT",
        source: include_str!("../../plugins/games/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-games",
        language: "ru",
        source: include_str!("../../plugins/games/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-games",
        language: "zh-Hans",
        source: include_str!("../../plugins/games/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-geo",
        language: "fr",
        source: include_str!("../../plugins/geo/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-geo",
        language: "it",
        source: include_str!("../../plugins/geo/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-geo",
        language: "pt-BR",
        source: include_str!("../../plugins/geo/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-geo",
        language: "pt-PT",
        source: include_str!("../../plugins/geo/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-geo",
        language: "ru",
        source: include_str!("../../plugins/geo/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-geo",
        language: "zh-Hans",
        source: include_str!("../../plugins/geo/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-git",
        language: "fr",
        source: include_str!("../../plugins/git/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-git",
        language: "it",
        source: include_str!("../../plugins/git/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-git",
        language: "pt-BR",
        source: include_str!("../../plugins/git/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-git",
        language: "pt-PT",
        source: include_str!("../../plugins/git/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-git",
        language: "ru",
        source: include_str!("../../plugins/git/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-git",
        language: "zh-Hans",
        source: include_str!("../../plugins/git/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-hex",
        language: "fr",
        source: include_str!("../../plugins/hex/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-hex",
        language: "it",
        source: include_str!("../../plugins/hex/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-hex",
        language: "pt-BR",
        source: include_str!("../../plugins/hex/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-hex",
        language: "pt-PT",
        source: include_str!("../../plugins/hex/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-hex",
        language: "ru",
        source: include_str!("../../plugins/hex/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-hex",
        language: "zh-Hans",
        source: include_str!("../../plugins/hex/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-index",
        language: "fr",
        source: include_str!("../../plugins/index/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-index",
        language: "it",
        source: include_str!("../../plugins/index/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-index",
        language: "pt-BR",
        source: include_str!("../../plugins/index/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-index",
        language: "pt-PT",
        source: include_str!("../../plugins/index/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-index",
        language: "ru",
        source: include_str!("../../plugins/index/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-index",
        language: "zh-Hans",
        source: include_str!("../../plugins/index/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-jump",
        language: "fr",
        source: include_str!("../../plugins/jump/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-jump",
        language: "it",
        source: include_str!("../../plugins/jump/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-jump",
        language: "pt-BR",
        source: include_str!("../../plugins/jump/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-jump",
        language: "pt-PT",
        source: include_str!("../../plugins/jump/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-jump",
        language: "ru",
        source: include_str!("../../plugins/jump/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-jump",
        language: "zh-Hans",
        source: include_str!("../../plugins/jump/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-map-tiles",
        language: "fr",
        source: include_str!("../../plugins/map-tiles/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-map-tiles",
        language: "it",
        source: include_str!("../../plugins/map-tiles/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-map-tiles",
        language: "pt-BR",
        source: include_str!("../../plugins/map-tiles/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-map-tiles",
        language: "pt-PT",
        source: include_str!("../../plugins/map-tiles/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-map-tiles",
        language: "ru",
        source: include_str!("../../plugins/map-tiles/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-map-tiles",
        language: "zh-Hans",
        source: include_str!("../../plugins/map-tiles/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-markdown",
        language: "fr",
        source: include_str!("../../plugins/markdown/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-markdown",
        language: "it",
        source: include_str!("../../plugins/markdown/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-markdown",
        language: "pt-BR",
        source: include_str!("../../plugins/markdown/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-markdown",
        language: "pt-PT",
        source: include_str!("../../plugins/markdown/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-markdown",
        language: "ru",
        source: include_str!("../../plugins/markdown/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-markdown",
        language: "zh-Hans",
        source: include_str!("../../plugins/markdown/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-media",
        language: "fr",
        source: include_str!("../../plugins/media/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-media",
        language: "it",
        source: include_str!("../../plugins/media/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-media",
        language: "pt-BR",
        source: include_str!("../../plugins/media/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-media",
        language: "pt-PT",
        source: include_str!("../../plugins/media/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-media",
        language: "ru",
        source: include_str!("../../plugins/media/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-media",
        language: "zh-Hans",
        source: include_str!("../../plugins/media/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-models",
        language: "fr",
        source: include_str!("../../plugins/models/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-models",
        language: "it",
        source: include_str!("../../plugins/models/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-models",
        language: "pt-BR",
        source: include_str!("../../plugins/models/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-models",
        language: "pt-PT",
        source: include_str!("../../plugins/models/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-models",
        language: "ru",
        source: include_str!("../../plugins/models/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-models",
        language: "zh-Hans",
        source: include_str!("../../plugins/models/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-mpris",
        language: "fr",
        source: include_str!("../../plugins/mpris/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-mpris",
        language: "it",
        source: include_str!("../../plugins/mpris/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-mpris",
        language: "pt-BR",
        source: include_str!("../../plugins/mpris/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-mpris",
        language: "pt-PT",
        source: include_str!("../../plugins/mpris/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-mpris",
        language: "ru",
        source: include_str!("../../plugins/mpris/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-mpris",
        language: "zh-Hans",
        source: include_str!("../../plugins/mpris/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-name-tags",
        language: "fr",
        source: include_str!("../../plugins/name-tags/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-name-tags",
        language: "it",
        source: include_str!("../../plugins/name-tags/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-name-tags",
        language: "pt-BR",
        source: include_str!("../../plugins/name-tags/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-name-tags",
        language: "pt-PT",
        source: include_str!("../../plugins/name-tags/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-name-tags",
        language: "ru",
        source: include_str!("../../plugins/name-tags/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-name-tags",
        language: "zh-Hans",
        source: include_str!("../../plugins/name-tags/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-notes-sync",
        language: "fr",
        source: include_str!("../../plugins/notes-sync/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-notes-sync",
        language: "it",
        source: include_str!("../../plugins/notes-sync/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-notes-sync",
        language: "pt-BR",
        source: include_str!("../../plugins/notes-sync/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-notes-sync",
        language: "pt-PT",
        source: include_str!("../../plugins/notes-sync/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-notes-sync",
        language: "ru",
        source: include_str!("../../plugins/notes-sync/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-notes-sync",
        language: "zh-Hans",
        source: include_str!("../../plugins/notes-sync/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-open-with",
        language: "fr",
        source: include_str!("../../plugins/open-with/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-open-with",
        language: "it",
        source: include_str!("../../plugins/open-with/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-open-with",
        language: "pt-BR",
        source: include_str!("../../plugins/open-with/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-open-with",
        language: "pt-PT",
        source: include_str!("../../plugins/open-with/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-open-with",
        language: "ru",
        source: include_str!("../../plugins/open-with/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-open-with",
        language: "zh-Hans",
        source: include_str!("../../plugins/open-with/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-ops-basic",
        language: "fr",
        source: include_str!("../../plugins/ops-basic/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-ops-basic",
        language: "it",
        source: include_str!("../../plugins/ops-basic/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-ops-basic",
        language: "pt-BR",
        source: include_str!("../../plugins/ops-basic/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-ops-basic",
        language: "pt-PT",
        source: include_str!("../../plugins/ops-basic/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-ops-basic",
        language: "ru",
        source: include_str!("../../plugins/ops-basic/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-ops-basic",
        language: "zh-Hans",
        source: include_str!("../../plugins/ops-basic/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-places",
        language: "fr",
        source: include_str!("../../plugins/places/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-places",
        language: "it",
        source: include_str!("../../plugins/places/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-places",
        language: "pt-BR",
        source: include_str!("../../plugins/places/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-places",
        language: "pt-PT",
        source: include_str!("../../plugins/places/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-places",
        language: "ru",
        source: include_str!("../../plugins/places/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-places",
        language: "zh-Hans",
        source: include_str!("../../plugins/places/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-playlists",
        language: "fr",
        source: include_str!("../../plugins/playlists/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-playlists",
        language: "it",
        source: include_str!("../../plugins/playlists/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-playlists",
        language: "pt-BR",
        source: include_str!("../../plugins/playlists/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-playlists",
        language: "pt-PT",
        source: include_str!("../../plugins/playlists/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-playlists",
        language: "ru",
        source: include_str!("../../plugins/playlists/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-playlists",
        language: "zh-Hans",
        source: include_str!("../../plugins/playlists/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-print",
        language: "fr",
        source: include_str!("../../plugins/print/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-print",
        language: "it",
        source: include_str!("../../plugins/print/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-print",
        language: "pt-BR",
        source: include_str!("../../plugins/print/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-print",
        language: "pt-PT",
        source: include_str!("../../plugins/print/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-print",
        language: "ru",
        source: include_str!("../../plugins/print/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-print",
        language: "zh-Hans",
        source: include_str!("../../plugins/print/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-query",
        language: "fr",
        source: include_str!("../../plugins/query/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-query",
        language: "it",
        source: include_str!("../../plugins/query/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-query",
        language: "pt-BR",
        source: include_str!("../../plugins/query/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-query",
        language: "pt-PT",
        source: include_str!("../../plugins/query/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-query",
        language: "ru",
        source: include_str!("../../plugins/query/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-query",
        language: "zh-Hans",
        source: include_str!("../../plugins/query/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-reading-progress",
        language: "fr",
        source: include_str!("../../plugins/reading-progress/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-reading-progress",
        language: "it",
        source: include_str!("../../plugins/reading-progress/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-reading-progress",
        language: "pt-BR",
        source: include_str!("../../plugins/reading-progress/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-reading-progress",
        language: "pt-PT",
        source: include_str!("../../plugins/reading-progress/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-reading-progress",
        language: "ru",
        source: include_str!("../../plugins/reading-progress/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-reading-progress",
        language: "zh-Hans",
        source: include_str!("../../plugins/reading-progress/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-remote",
        language: "fr",
        source: include_str!("../../plugins/remote/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-remote",
        language: "it",
        source: include_str!("../../plugins/remote/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-remote",
        language: "pt-BR",
        source: include_str!("../../plugins/remote/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-remote",
        language: "pt-PT",
        source: include_str!("../../plugins/remote/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-remote",
        language: "ru",
        source: include_str!("../../plugins/remote/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-remote",
        language: "zh-Hans",
        source: include_str!("../../plugins/remote/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-rename-bulk",
        language: "fr",
        source: include_str!("../../plugins/rename-bulk/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-rename-bulk",
        language: "it",
        source: include_str!("../../plugins/rename-bulk/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-rename-bulk",
        language: "pt-BR",
        source: include_str!("../../plugins/rename-bulk/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-rename-bulk",
        language: "pt-PT",
        source: include_str!("../../plugins/rename-bulk/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-rename-bulk",
        language: "ru",
        source: include_str!("../../plugins/rename-bulk/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-rename-bulk",
        language: "zh-Hans",
        source: include_str!("../../plugins/rename-bulk/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-semantic",
        language: "fr",
        source: include_str!("../../plugins/semantic/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-semantic",
        language: "it",
        source: include_str!("../../plugins/semantic/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-semantic",
        language: "pt-BR",
        source: include_str!("../../plugins/semantic/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-semantic",
        language: "pt-PT",
        source: include_str!("../../plugins/semantic/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-semantic",
        language: "ru",
        source: include_str!("../../plugins/semantic/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-semantic",
        language: "zh-Hans",
        source: include_str!("../../plugins/semantic/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shelf",
        language: "fr",
        source: include_str!("../../plugins/shelf/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shelf",
        language: "it",
        source: include_str!("../../plugins/shelf/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shelf",
        language: "pt-BR",
        source: include_str!("../../plugins/shelf/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shelf",
        language: "pt-PT",
        source: include_str!("../../plugins/shelf/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shelf",
        language: "ru",
        source: include_str!("../../plugins/shelf/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shelf",
        language: "zh-Hans",
        source: include_str!("../../plugins/shelf/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shell",
        language: "fr",
        source: include_str!("../../plugins/shell/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shell",
        language: "it",
        source: include_str!("../../plugins/shell/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shell",
        language: "pt-BR",
        source: include_str!("../../plugins/shell/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shell",
        language: "pt-PT",
        source: include_str!("../../plugins/shell/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shell",
        language: "ru",
        source: include_str!("../../plugins/shell/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shell",
        language: "zh-Hans",
        source: include_str!("../../plugins/shell/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shrink",
        language: "fr",
        source: include_str!("../../plugins/shrink/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shrink",
        language: "it",
        source: include_str!("../../plugins/shrink/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shrink",
        language: "pt-BR",
        source: include_str!("../../plugins/shrink/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shrink",
        language: "pt-PT",
        source: include_str!("../../plugins/shrink/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shrink",
        language: "ru",
        source: include_str!("../../plugins/shrink/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-shrink",
        language: "zh-Hans",
        source: include_str!("../../plugins/shrink/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-skwird",
        language: "fr",
        source: include_str!("../../plugins/skwird/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-skwird",
        language: "it",
        source: include_str!("../../plugins/skwird/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-skwird",
        language: "pt-BR",
        source: include_str!("../../plugins/skwird/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-skwird",
        language: "pt-PT",
        source: include_str!("../../plugins/skwird/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-skwird",
        language: "ru",
        source: include_str!("../../plugins/skwird/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-skwird",
        language: "zh-Hans",
        source: include_str!("../../plugins/skwird/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-structured-data",
        language: "fr",
        source: include_str!("../../plugins/structured-data/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-structured-data",
        language: "it",
        source: include_str!("../../plugins/structured-data/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-structured-data",
        language: "pt-BR",
        source: include_str!("../../plugins/structured-data/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-structured-data",
        language: "ru",
        source: include_str!("../../plugins/structured-data/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-structured-data",
        language: "zh-Hans",
        source: include_str!("../../plugins/structured-data/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tables",
        language: "fr",
        source: include_str!("../../plugins/tables/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tables",
        language: "it",
        source: include_str!("../../plugins/tables/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tables",
        language: "pt-BR",
        source: include_str!("../../plugins/tables/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tables",
        language: "pt-PT",
        source: include_str!("../../plugins/tables/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tables",
        language: "ru",
        source: include_str!("../../plugins/tables/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tables",
        language: "zh-Hans",
        source: include_str!("../../plugins/tables/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tags",
        language: "fr",
        source: include_str!("../../plugins/tags/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tags",
        language: "it",
        source: include_str!("../../plugins/tags/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tags",
        language: "pt-BR",
        source: include_str!("../../plugins/tags/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tags",
        language: "pt-PT",
        source: include_str!("../../plugins/tags/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tags",
        language: "ru",
        source: include_str!("../../plugins/tags/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tags",
        language: "zh-Hans",
        source: include_str!("../../plugins/tags/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tagspaces",
        language: "fr",
        source: include_str!("../../plugins/tagspaces/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tagspaces",
        language: "it",
        source: include_str!("../../plugins/tagspaces/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tagspaces",
        language: "pt-BR",
        source: include_str!("../../plugins/tagspaces/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tagspaces",
        language: "pt-PT",
        source: include_str!("../../plugins/tagspaces/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tagspaces",
        language: "ru",
        source: include_str!("../../plugins/tagspaces/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-tagspaces",
        language: "zh-Hans",
        source: include_str!("../../plugins/tagspaces/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-terminal",
        language: "fr",
        source: include_str!("../../plugins/terminal/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-terminal",
        language: "it",
        source: include_str!("../../plugins/terminal/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-terminal",
        language: "pt-BR",
        source: include_str!("../../plugins/terminal/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-terminal",
        language: "pt-PT",
        source: include_str!("../../plugins/terminal/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-terminal",
        language: "ru",
        source: include_str!("../../plugins/terminal/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-terminal",
        language: "zh-Hans",
        source: include_str!("../../plugins/terminal/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-thumbnails",
        language: "fr",
        source: include_str!("../../plugins/thumbnails/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-thumbnails",
        language: "it",
        source: include_str!("../../plugins/thumbnails/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-thumbnails",
        language: "pt-BR",
        source: include_str!("../../plugins/thumbnails/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-thumbnails",
        language: "pt-PT",
        source: include_str!("../../plugins/thumbnails/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-thumbnails",
        language: "ru",
        source: include_str!("../../plugins/thumbnails/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-thumbnails",
        language: "zh-Hans",
        source: include_str!("../../plugins/thumbnails/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-timeline",
        language: "fr",
        source: include_str!("../../plugins/timeline/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-timeline",
        language: "it",
        source: include_str!("../../plugins/timeline/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-timeline",
        language: "pt-BR",
        source: include_str!("../../plugins/timeline/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-timeline",
        language: "pt-PT",
        source: include_str!("../../plugins/timeline/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-timeline",
        language: "ru",
        source: include_str!("../../plugins/timeline/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-timeline",
        language: "zh-Hans",
        source: include_str!("../../plugins/timeline/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-trash",
        language: "fr",
        source: include_str!("../../plugins/trash/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-trash",
        language: "it",
        source: include_str!("../../plugins/trash/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-trash",
        language: "pt-BR",
        source: include_str!("../../plugins/trash/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-trash",
        language: "pt-PT",
        source: include_str!("../../plugins/trash/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-trash",
        language: "ru",
        source: include_str!("../../plugins/trash/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-trash",
        language: "zh-Hans",
        source: include_str!("../../plugins/trash/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-updates",
        language: "fr",
        source: include_str!("../../plugins/updates/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-updates",
        language: "it",
        source: include_str!("../../plugins/updates/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-updates",
        language: "pt-BR",
        source: include_str!("../../plugins/updates/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-updates",
        language: "pt-PT",
        source: include_str!("../../plugins/updates/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-updates",
        language: "ru",
        source: include_str!("../../plugins/updates/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-updates",
        language: "zh-Hans",
        source: include_str!("../../plugins/updates/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-usage",
        language: "fr",
        source: include_str!("../../plugins/usage/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-usage",
        language: "it",
        source: include_str!("../../plugins/usage/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-usage",
        language: "pt-BR",
        source: include_str!("../../plugins/usage/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-usage",
        language: "pt-PT",
        source: include_str!("../../plugins/usage/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-usage",
        language: "ru",
        source: include_str!("../../plugins/usage/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-usage",
        language: "zh-Hans",
        source: include_str!("../../plugins/usage/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-vim",
        language: "fr",
        source: include_str!("../../plugins/vim/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-vim",
        language: "it",
        source: include_str!("../../plugins/vim/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-vim",
        language: "pt-BR",
        source: include_str!("../../plugins/vim/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-vim",
        language: "pt-PT",
        source: include_str!("../../plugins/vim/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-vim",
        language: "ru",
        source: include_str!("../../plugins/vim/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-vim",
        language: "zh-Hans",
        source: include_str!("../../plugins/vim/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-xmp",
        language: "fr",
        source: include_str!("../../plugins/xmp/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-xmp",
        language: "it",
        source: include_str!("../../plugins/xmp/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-xmp",
        language: "pt-BR",
        source: include_str!("../../plugins/xmp/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-xmp",
        language: "pt-PT",
        source: include_str!("../../plugins/xmp/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-xmp",
        language: "ru",
        source: include_str!("../../plugins/xmp/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-plugin-xmp",
        language: "zh-Hans",
        source: include_str!("../../plugins/xmp/l10n/zh-Hans.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-ui",
        language: "fr",
        source: include_str!("../../ui/l10n/fr.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-ui",
        language: "it",
        source: include_str!("../../ui/l10n/it.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-ui",
        language: "pt-BR",
        source: include_str!("../../ui/l10n/pt-BR.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-ui",
        language: "pt-PT",
        source: include_str!("../../ui/l10n/pt-PT.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-ui",
        language: "ru",
        source: include_str!("../../ui/l10n/ru.ftl"),
    },
    skwir_core::words::Shipped {
        domain: "skwir-ui",
        language: "zh-Hans",
        source: include_str!("../../ui/l10n/zh-Hans.ftl"),
    },
];

/// Of all the messages, how many each language's catalogs translate and
/// how many of those are reviewed, whether Skwir offers it, as a draft
/// or reviewed (`tools/words/offered`), and its name in itself.
#[rustfmt::skip]
pub static SHARES: &[skwir_core::words::Share] = &[
    skwir_core::words::Share {
        language: "fr",
        messages: 8_732,
        translated: 8_732,
        reviewed: 0,
        offered: skwir_core::words::Offer::Draft,
        name: "Français",
    },
    skwir_core::words::Share {
        language: "it",
        messages: 8_732,
        translated: 8_732,
        reviewed: 0,
        offered: skwir_core::words::Offer::Draft,
        name: "Italiano",
    },
    skwir_core::words::Share {
        language: "pt-BR",
        messages: 8_732,
        translated: 8_732,
        reviewed: 0,
        offered: skwir_core::words::Offer::Draft,
        name: "Português (Brasil)",
    },
    skwir_core::words::Share {
        language: "pt-PT",
        messages: 8_732,
        translated: 8_732,
        reviewed: 1,
        offered: skwir_core::words::Offer::Draft,
        name: "Português (Portugal)",
    },
    skwir_core::words::Share {
        language: "ru",
        messages: 8_732,
        translated: 8_732,
        reviewed: 184,
        offered: skwir_core::words::Offer::Draft,
        name: "Русский",
    },
    skwir_core::words::Share {
        language: "zh-Hans",
        messages: 8_732,
        translated: 8_732,
        reviewed: 0,
        offered: skwir_core::words::Offer::Draft,
        name: "简体中文",
    },
];

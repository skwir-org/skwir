//! macOS's own types, Uniform Type Identifiers (ADR-037): the type the
//! system declares for an extension, its MIME name, what people call it,
//! its extensions, and what it conforms to, read as skwir's kinds.
//! Compiled, never run (ADR-035: 5b runs it).

use objc2::rc::{Retained, autoreleasepool};
use objc2_foundation::NSString;
use objc2_uniform_type_identifiers::UTType;

use super::{Kind, Mime};

pub const ASKED: bool = true;

/// What a type conforming to each of these is, of skwir's kinds: the
/// system's own groups (`UTCoreTypes`). What it leaves out (word
/// processor files, Markdown as a document) the database's kinds add.
/// A document kept as a package (an `.rtfd`, a Pages document) is
/// composite content, as a PDF is.
const KINDS: [(&str, Kind); 14] = [
    ("public.image", Kind::Image),
    ("public.movie", Kind::Video),
    ("public.audio", Kind::Audio),
    ("public.spreadsheet", Kind::Spreadsheet),
    ("public.presentation", Kind::Presentation),
    ("public.archive", Kind::Archive),
    ("public.font", Kind::Font),
    ("public.executable", Kind::Program),
    ("com.apple.application", Kind::Program),
    ("public.text", Kind::Text),
    ("com.adobe.pdf", Kind::Document),
    ("org.idpf.epub-container", Kind::Document),
    ("public.rtf", Kind::Document),
    ("public.composite-content", Kind::Document),
];

/// The type macOS declares for files named `*.extension`, by its MIME
/// name: `None` for one it only makes up (a dynamic type, `dyn.…`) or
/// that has no MIME name.
pub fn by_extension(extension: &str) -> Option<Mime> {
    // Every call on a worker drains what the system autoreleased there.
    autoreleasepool(|_| {
        let declared = UTType::typeWithFilenameExtension(&NSString::from_str(extension))
            .filter(|t| !t.isDynamic())?;
        mime_of(&declared)
    })
}

/// Whether a folder named `*.extension` is a package (ADR-158): macOS
/// declares a type for the extension among packages, conforming to
/// `com.apple.package` (an application, an `.rtfd`, a photo library).
/// The extension comes lowercased (`skwir_core::package`); the system
/// matches it in any case.
pub fn is_package_extension(extension: &str) -> bool {
    autoreleasepool(|_| package_declared(extension).is_some())
}

/// The type of a package named `*.extension` (ADR-158), as macOS declares
/// it among packages: by its MIME name, or by its identifier where it has
/// none (`x-uti/com.apple.application-bundle`).
pub fn package_type(extension: &str) -> Option<Mime> {
    autoreleasepool(|_| {
        let declared = package_declared(extension)?;
        Some(named(&declared))
    })
}

/// The type declared for `*.extension` among packages, never one made up.
/// Asked among packages: asked alone, an extension is typed among data,
/// as a file's.
fn package_declared(extension: &str) -> Option<Retained<UTType>> {
    let package = UTType::typeWithIdentifier(&NSString::from_str("com.apple.package"))?;
    UTType::typeWithFilenameExtension_conformingToType(&NSString::from_str(extension), &package)
        .filter(|declared| !declared.isDynamic() && declared.conformsToType(&package))
}

fn mime_of(declared: &UTType) -> Option<Mime> {
    let mime = declared.preferredMIMEType()?.to_string();
    let mime = mime.trim();
    mime.contains('/').then(|| Mime(mime.to_ascii_lowercase()))
}

/// The name skwir knows `declared` by: its MIME name, else its identifier
/// after [`super::UTI`].
fn named(declared: &UTType) -> Mime {
    mime_of(declared).unwrap_or_else(|| Mime(format!("{}{}", super::UTI, declared.identifier())))
}

/// The type `m` names: declared with that MIME name, by this name or
/// another, or with that identifier ([`super::UTI`]). Call inside an
/// `autoreleasepool`.
pub(crate) fn declared(m: &Mime) -> Option<Retained<UTType>> {
    match m.as_str().strip_prefix(super::UTI) {
        Some(identifier) => UTType::typeWithIdentifier(&NSString::from_str(identifier)),
        None => UTType::typeWithMIMEType(&NSString::from_str(m.as_str())),
    }
    .filter(|t| !t.isDynamic())
}

/// What the system calls files of type `m`, in the user's language.
pub fn description(m: &Mime) -> Option<String> {
    autoreleasepool(|_| Some(declared(m)?.localizedDescription()?.to_string()))
}

/// The MIME name the system prefers for the type `m` is declared with;
/// `None` where it has none (`m` stays as it is named). Never an
/// identifier: `application/octet-stream` is declared as `public.data`,
/// which has no MIME name, and named `x-uti/public.data` here it would
/// leave every type's lineage without what any stream of bytes is.
pub fn canonical(m: &Mime) -> Option<Mime> {
    autoreleasepool(|_| {
        let declared = declared(m)?;
        mime_of(&declared)
    })
}

/// The extensions of the type `m`, the preferred one first.
pub fn extensions(m: &Mime) -> Vec<String> {
    autoreleasepool(|_| {
        let Some(declared) = declared(m) else {
            return Vec::new();
        };
        let mut all: Vec<String> = declared
            .preferredFilenameExtension()
            .map(|e| e.to_string().to_lowercase())
            .into_iter()
            .collect();
        let tags = declared.tags();
        if let Some(listed) = tags.objectForKey(&NSString::from_str("public.filename-extension")) {
            for extension in &listed {
                let extension = extension.to_string().to_lowercase();
                if !extension.is_empty() && !all.contains(&extension) {
                    all.push(extension);
                }
            }
        }
        all
    })
}

/// The kinds of `m`: those the database gives it and those its declared
/// type conforms to.
pub fn kinds(m: &Mime, database: u16) -> u16 {
    database
        | autoreleasepool(|_| {
            let Some(declared) = declared(m) else {
                return 0;
            };
            KINDS
                .iter()
                .filter(|(id, _)| {
                    UTType::typeWithIdentifier(&NSString::from_str(id))
                        .is_some_and(|group| declared.conformsToType(&group))
                })
                .fold(0, |bits, (_, kind)| bits | kind.bit())
        })
}

#[cfg(test)]
mod tests {
    /// An application and a document of several files are packages by
    /// their extension, in any case; a text file's is none, nor one no
    /// type is declared for (ADR-158). Run where macOS is: the full
    /// checks' macOS job.
    #[test]
    fn a_package_is_known_by_its_extension() {
        for extension in ["app", "rtfd"] {
            assert!(super::is_package_extension(extension), "{extension}");
        }
        for extension in ["txt", "skwir-made-up", ""] {
            assert!(!super::is_package_extension(extension), "{extension}");
        }
    }

    /// A package is typed as the system declares it among packages: an
    /// application by its identifier, as it has no MIME name, said and
    /// sorted into a kind by the system; an `.rtfd` a document (ADR-158).
    /// Run where macOS is, in English: the full checks' macOS job.
    #[test]
    fn a_package_is_typed_as_the_system_declares_it() {
        let app = super::package_type("app").expect("an application's type");
        assert_eq!(app.as_str(), "x-uti/com.apple.application-bundle");
        // In the system's words, as it writes them ("application").
        assert!(
            super::description(&app).is_some_and(|said| said.eq_ignore_ascii_case("application")),
            "{:?}",
            super::description(&app)
        );
        assert_ne!(super::kinds(&app, 0) & super::Kind::Program.bit(), 0);
        // No MIME name to prefer: it stays as it is named.
        assert_eq!(super::canonical(&app), None);
        // What any stream of bytes is keeps its MIME name.
        let data = super::super::Mime("application/octet-stream".into());
        assert!(super::canonical(&data).is_none_or(|m| m == data));
        let rtfd = super::package_type("rtfd").expect("an RTFD's type");
        assert_ne!(
            super::kinds(&rtfd, 0) & super::Kind::Document.bit(),
            0,
            "{rtfd}"
        );
        assert_eq!(super::package_type("txt"), None);
    }
}
